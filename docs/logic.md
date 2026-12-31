# Rules of the simulation as data

What a bot decides, when, and in which order is not in the code. It is in JSON files in the folder `constants`, beside the numbers
(docs/constants.md). The crate `core/logic` reads such a file once when a program starts, checks it, and then runs it in each frame.
So a rule can be changed without compiling.

New logic starts there. Logic that is still in the code moves there when it is changed.

| File | What it decides |
|---|---|
| `aimbeast/flight.json` | how a bot of Aimbeast flies up and down by its own times (`Fly System` = `V2 (LMP)`) |
| `aimbeast/walk.json` | where a bot of Aimbeast goes by its movement profiles, its walls and its distance |
| `aimbeast/bursts.json` | when and where to a bot of Aimbeast leaps and blinks |
| `aimbeast/tries.json` | when a bot of Aimbeast stops, crouches and jumps several times in the air by its looping timers |
| `kovaaks/pilot.json` | which keys a bot of KovaaKs presses: by its dodge profiles, its distances, its path, and what hits and walls do to that |
| `kovaaks/wishes.json` | when a bot of KovaaKs tries its abilities |
| `kovaaks/abilities.json` | when a bot of KovaaKs can use an ability, when that ends, and what hits do to it |
| `kovaaks/targets.json` | whom a bot of KovaaKs takes as its target, and when it looks for somebody (docs/porting-followup.md, C-108) |
| `kovaaks/aim.json` | how a bot of KovaaKs moves its aim, how far it misses, and when it pulls the trigger (C-108) |
| `kovaaks/arms.json` | what a weapon of KovaaKs does: its trigger, charges, ammunition and reloading (C-109) |
| `kovaaks/change.json` | when a bot of KovaaKs takes another weapon (C-109) |
| `kovaaks/help.json` | when the aim assist and the trigger bot of a weapon of KovaaKs help the player, and when they take a break (C-112) |

## A file

| Part | What it is |
|---|---|
| `inputs` | names of what the program sets before each run, such as the distance to a floor |
| `values` | numbers with names. Two things that could differ have two of them, also if they are equal today |
| `state` | what the rules remember, with what it is at the start. Only that can be changed by rules, and the program can read it |
| `tells` | names of what the rules can tell the program |
| `early` | how many seconds before its time a rule may run, so that rounding never delays it by a frame. It can be missing |
| `is_late` | whether a rule only runs once its time has passed, and not yet at that moment. The timers of both games are like that. The files of KovaaKs have it (0x143051140). It can be missing |
| `is_single` | whether each number and each result on the way to a value is rounded to 32 bits, as in a game that only has such numbers. The order of the steps is that in which they are written. Only the times of timers have 64 bits, which count from the end of a frame with a time of 32 bits (0x1430496d0). The files of Aimbeast have it, and those of KovaaKs whose rules reckon. It can be missing |
| `is_scaled` | whether a random number between two others is rounded in the order of `RandomFloatInRange` (0x1431a8faa), as in the files of Aimbeast. Without it, the order is that of KovaaKs (0x1410359f0). It only matters with `is_single`, and can be missing |
| `rules` | lists of steps with names. The program runs some of them, such as `frame`, and the others are run by steps |

`now` is the time in seconds, and always there.

## Steps

| Step | What it does |
|---|---|
| `"speed = speed + pull * frame"` | changes a part of the state |
| `"go turn"` | runs another rule, then goes on |
| `{ "if": "…", "then": [ … ], "else": [ … ] }` | runs one of two lists. `else` can be missing |
| `{ "wait": "0.05", "then": "turn" }` | runs a rule later. Each rule can wait once, so a new time replaces the old one |
| `{ "delay": "0.05", "then": "turn" }` | the same for the `Delay` of a Blueprint: each frame takes its length from the time that is left, in numbers with 24 bits, and the rule runs once nothing is left. That can be a frame later than the time says. If the rule waits for a delay already, nothing changes, as in the engine (0x142a14cf0 in Aimbeast) |
| `{ "delay_anew": "0.05", "then": "turn" }` | the same for the `RetriggerableDelay` of a Blueprint, which begins anew if the rule waits already |
| `{ "timer": "…", "then": "turn" }` | the same as the timers of the Unreal Engine: if the time is 0 or less, the rule does not wait at all, and an old time ends too |
| `{ "every": "0.1", "then": "turn" }` | runs a rule after each such time again, and keeps to that beat. If a frame is longer, the rule runs several times. A time of 0 or less ends that |
| `"stop turn"` | a rule does not wait any more |
| `{ "left": "turn", "in": "rest" }` | writes into a part of the state how long a rule still waits for its timer, like `K2_GetTimerRemainingTimeHandle` (see below) |
| `"wake turn look"` | runs those of these rules whose time has come: first the one that has waited for the earliest moment, and for equal moments in this order. The program can do that too |
| `"tell turned"` | tells the program something, which it handles after the run |

## Timers that several files share

In KovaaKs, the timers of all these rules are in the same heap (C-107). So a memory can write down which rules begin and stop to wait, in a list that it shares with others (`core/logic/src/ledger.rs`). The program puts them into its heap in that order,
and then runs each rule by its number when it is its turn. Without such a list, the program runs the rule that has waited for the earliest moment. A memory can also take a waiting rule over from another one, whose timer keeps its place in the heap then.

## The clock of the timers of Aimbeast

A memory can know how long the frames of its game are. All timers of Aimbeast's bots do (`Memory::keep_time`), those of KovaaKs do not. Then `wait`, `timer` and `every` do what `K2_SetTimerDelegate` does **[read in the machine code]**:

- **The clock only moves as the timers of a frame run** (0x143078f43 to 0x143078f58), just before the first one of them comes. So whatever begins to wait in a frame counts from the end of that frame, also if that happens while something moves
  (0x14307188a to 0x1430718e6, 0x143079612). The program tells each memory when a frame begins and when the clock moves (`Memory::begin_frame`, `Memory::move_clock`), so nobody has to pass the right moment for that.
- **It adds up frames of 32 bits, and a time has 32 bits too.** A rule runs in the first frame whose end is beyond its time, not at it (0x143079108). A frame of 1/60 s is a bit longer in 32 bits, so 0.2 s are 12 frames and 3 s are 180. At 128 frames per second, whose length has
  no rounding, 0.5 s are 65.
- **What is left** (0x1430715e0) is the end of the timer minus that clock, in 64 bits and then rounded to 32. One whose function runs just now has 0 left, and it counts as active until all is done that came of it (0x142a180e0). One that was set in this
  frame has its whole time. Without a timer, it is -1. Before the timers of a frame run, the clock is still that of the frame before.

**Limit.** If a rule repeats three times or more in one frame, the game multiplies its time in 32 bits before it adds that to the end (0x143079393 to 0x1430793a3). Here, the time is added that often, which can differ in the ninth digit.

Without that clock, a rule waits for its time as it is.

## Values

Numbers, names, `true`, `false`, `+ - * /`, `< <= > >= == !=`, `and`, `or`, `not` and brackets, as usual. True is 1 and false is 0, and everything but 0 counts as true.
The right side of `and` and `or` is only worked out if it matters, so a `chance` there uses up no random number otherwise.

| Function | Its value |
|---|---|
| `min(a, b)`, `max(a, b)`, `abs(a)`, `sqrt(a)`, `floor(a)` | as usual |
| `sign(a)` | -1, 0 or 1 |
| `single(a)` | the nearest number of 32 bits, as the games have after each step |
| `clamp(a, low, high)` | `a`, but not below `low` and else not above `high` |
| `toward(a, b, step)` | `a`, moved towards `b` by at most `step`, each step on the way there in 32 bits. With a step below 0, it goes away from `b` by that much. All of that is as in Aimbeast (0x141294620), but without the last bit, which that game goes at once |
| `either(test, a, b)` | `a` if the test is true, otherwise `b`. Only that one is worked out |
| `random(low, high)` | a random number between both, whichever is larger. If they are equal, it uses up none |
| `chance(p)` | whether something with this chance happens. One of 0 uses up no random number |
| `weighted(p)` | the same, but it also happens if the random number is `p` itself, as in the `RandomBoolWithWeight` of Aimbeast (0x142d40860) |
| `chance(p)` | whether a random number is below this chance. One of 0 uses up no random number |

Each random number is one of 32,768 from 0 to 1, and can be both 0 and 1, because both games divide `rand` by 32,767. So `<` and `<=` are not the same
next to one. Where a game counts the chance itself too, write `random(0, 1) <= p`, or `random(0, 1) > p` for the opposite.

## Mistakes

A wrong file stops the program at the start and says in which rule the mistake is: a name that nobody knows, a value that a rule tries to
change, a word that is no step, or rules that run each other in a circle without waiting. The program also stops if a name is missing that it sets or reads.

## Compiled rules

The releases have the same rules as code, because that is faster. The Cargo feature `compiled-rules` turns that on. `scripts/package.py` and `scripts/web.py`
use it for the program and for the browser version. It is off everywhere else, so rules can still be tried without compiling.

- **The JSON files stay the only source.** `core/logic/build.rs` reads all files with rules in `constants` with the same parser and the same checks, and writes them as
  Rust into the folder of Cargo. Nobody edits that code, and it is not in the repository. A mistake in a file stops the build.
- **What is known becomes fixed.** The numbers in `values` and `early` are in the code itself, and a name is a fixed place in the memory. Everything else is the same: the memory, the timers,
  the list that several files share, and those who run the rules. So the program must never set one of the `values`, and stops if it tries that, also without the feature.
- **The same digits.** Both ways calculate in the same order, with the same functions (`core/logic/src/maths.rs`), and draw the same random numbers. Values that are no numbers can have another sign, which
  nobody can see.
- **Never other rules without a word.** When such a program reads a file with rules, it compares a number made from all of its rules, values and names with the one from the build. If anything is different, the program
  stops at the start and names the file, like for any other mistake in it. So whoever changes a rule has to build such a program again. `AimPort.exe` carries its own files and never looks for others
  (docs/constants.md), so a JSON file beside it has no effect at all.
- **Releases are checked.** Only a program with the feature has the sentence that it would say then. Both scripts look for it in what they have built, and stop without it. By hand:

      grep -c "these rules are not those that were compiled with the program" dist/AimPort-<version>.exe

Two tests in `core/logic/src/compiled/tests.rs` only exist with the feature. One makes sure that each file is compiled. The other one runs each rule of each file in both ways, with thousands of random memories
and also many rules one after another, and compares the whole memory, the timers, what is told, what is written down for others, and which random numbers are used, digit by digit:

    cargo test --release --workspace --features compiled-rules

## Tests

There are two kinds, so that rules can be tried without compiling:

- **How the program applies such files** is tested in the code, with small rules in the test itself (`core/logic/src/tests.rs`).
- **The rules and numbers themselves** are tested with JSON files in `core/tests/recorded`. Such a file has the settings of each case, what happens
  meanwhile, the seed of the random numbers, and what is expected. The test reads it once when it starts. Whoever changes a rule, a number or a case
  only changes these files.

| File | What it tests |
|---|---|
| `aimbeast/walks.json` | `aimbeast/walk.json`, with 48 walks of the game's own code |
| `aimbeast/bursts.json` | `aimbeast/bursts.json`, with 40 bots of the game's own code that leap and blink |
| `aimbeast/rests.json` | the rests of bots that keep a distance, with 16 bots of the game's own code (`docs/porting-followup.md`, C-038) |

## Limits

- Lists of things, such as the solids of a map, are the work of the code. A rule only gets what the code finds in them.
- A run does not allocate anything. The state of a bot is made when it appears.
- It is slower than code, which is why releases compile it. What it costs is measured whenever logic moves there (`docs/app.md`).
