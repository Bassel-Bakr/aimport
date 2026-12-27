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

## A file

| Part | What it is |
|---|---|
| `inputs` | names of what the program sets before each run, such as the distance to a floor |
| `values` | numbers with names. Two things that could differ have two of them, also if they are equal today |
| `state` | what the rules remember, with what it is at the start. Only that can be changed by rules, and the program can read it |
| `tells` | names of what the rules can tell the program |
| `early` | how many seconds before its time a rule may run, so that rounding never delays it by a frame. It can be missing |
| `rules` | lists of steps with names. The program runs some of them, such as `frame`, and the others are run by steps |

`now` is the time in seconds, and always there.

## Steps

| Step | What it does |
|---|---|
| `"speed = speed + pull * frame"` | changes a part of the state |
| `"go turn"` | runs another rule, then goes on |
| `{ "if": "…", "then": [ … ], "else": [ … ] }` | runs one of two lists. `else` can be missing |
| `{ "wait": "0.05", "then": "turn" }` | runs a rule later. Each rule can wait once, so a new time replaces the old one |
| `"stop turn"` | a rule does not wait any more |
| `"wake turn look"` | runs those of these rules whose time has come: first the one that has waited for the earliest moment, and for equal moments in this order. Nothing else does that, so the order in a frame is in the file as well |
| `"tell turned"` | tells the program something, which it handles after the run |

## Values

Numbers, names, `true`, `false`, `+ - * /`, `< <= > >= == !=`, `and`, `or`, `not` and brackets, as usual. True is 1 and false is 0, and everything but 0 counts as true.
The right side of `and` and `or` is only worked out if it matters, so a `chance` there uses up no random number otherwise.

| Function | Its value |
|---|---|
| `min(a, b)`, `max(a, b)`, `abs(a)`, `sqrt(a)`, `floor(a)` | as usual |
| `sign(a)` | -1, 0 or 1 |
| `clamp(a, low, high)` | `a`, but not below `low` and else not above `high` |
| `toward(a, b, step)` | `a`, moved towards `b` by at most `step` |
| `either(test, a, b)` | `a` if the test is true, otherwise `b`. Only that one is worked out |
| `random(low, high)` | a random number between both. If they are equal, it uses up none |
| `chance(p)` | whether something with this chance happens. One of 0 uses up no random number |

## Mistakes

A wrong file stops the program at the start and says in which rule the mistake is: a name that nobody knows, a value that a rule tries to
change, a word that is no step, or rules that run each other in a circle without waiting. The program also stops if a name is missing that it sets or reads.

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
- It is slower than code. What that costs is measured whenever logic moves there (`docs/app.md`).
