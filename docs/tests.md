# Tests with scenarios

# Our own small scenarios

`core/tests/cases` has one small scenario for each behaviour, all made by us. They need no installed game and take seconds:

    cargo test --profile quick -p aimport-tests --test cases

Each file is one case, played alone with its own map and seed. The folder is its group, and the name of the file says what it is about. With `AIMPORT_ONLY`, only the cases play that have this in their name, such as `jumps/`.

**Adding a case** needs no Rust. The result is worked out before it is played, never read off a run:

1. Read in the code of the game what has to happen, and write the file with that in `expects` and the place in `where`. If that is not possible, the case is `unchecked`, and `why` says what is missing. Our own docs only help to find the place.
2. Write down each setting that the result depends on. One that a file leaves out has the first value of the game, such as a spread of the shots. A name that the game does not read changes nothing, such as `WallDetectionLeftRange` beside `Left Wall Detection Range`.
3. Play it once with `AIMPORT_RECORD=1`, which writes the file `.txt` beside it. If something else comes out, work it out again. If that stands, the case is `suspicious`, and neither the claim nor the simulation changes on the side.
4. Everything in it is ours: no map, name or text of somebody else's scenario.

| Part of a case | What it is |
|---|---|
| `tests` | one sentence about what the game does there, written before the run |
| `state` | how sure the result is, see below |
| `game` | `KovaaKs` or `Aimbeast` |
| `files` | the settings of each file or section, and only those that the case needs. `1.0` is a decimal number of Aimbeast, `1` a whole one |
| `map` | the things in the map: what each is, where (`at`), how large (`size`), how it is turned (`turn`, in degrees: roll, pitch and yaw in KovaaKs, and pitch, yaw and roll in Aimbeast) and its settings |
| `seconds`, `seed` | how long it is played, and the number from which chance comes |
| `player` | what the player does, each from `at` to `until` in seconds |
| `expects` | what has to come out, see below |
| `conversion` | what has to come out of its conversion to the other game |

**How sure a result is.** The three are never mixed up:

| State | Meaning |
|---|---|
| `from the game` | worked out from the code of the game before the run. `where` names the place |
| `unchecked` | nobody has compared it with the game, and `why` may say what is missing for that. The recorded run is what our simulation gave, only to notice a change |
| `suspicious` | our simulation does something else than `tests` and `expects` say, and `why` says what. The test fails as soon as it does not any more |

**Two results.** `expects` has what somebody can say in advance, such as `{"lives": [2, 32], "bot": 0}`: the pictures at which a life of the first bot begins, of which there are 60 a second. Beside the case is a file `.txt` with the whole run, which only the runner writes. If
it changes, the test names the case, the first moment that differs, and both lines. A recorded run is never called right, also not beside a case from the game.

| In `expects` | What it says |
|---|---|
| `lives`, `there` | the pictures in which the lives of a bot begin, and how many bots are there at a moment |
| `place`, `way`, `walks` | where a bot is, how far it goes, and how far the player goes. `null` leaves an axis out, and `within` is how much it may differ |
| `peak` | how high the middle of a bot gets in the whole run |
| `spots`, `kinds` | where all bots are, whichever of them is where, and which kinds of bots the lives of one are |
| `health` | how much health a bot has left at a moment |
| `points`, `deaths`, `fired`, `shots` | the points and deaths of the player at a moment, and all bullets of the player and of the bots |
| `ends`, `over`, `goes_on`, `fails` | the picture in which the run is over, the first and the last one in which it can be if the game asks another clock, whether it lasts until the last picture, and whether the game refuses the file |

**Conversions.** `rules` has the numbers of the rules in [porting-followup.md](porting-followup.md) that the case tests, `writes` the settings that the new files must have, and `apart` how far the bots of both runs may be from each other in centimetres, with `because` as the reason. `eyes` is how far the eyes of the player may be from those of the source at the end. `reach` plays both several times, each `runs` with other random numbers, and compares how far the bots get from the eyes of the player. The source sets the limits: on average, the conversion comes no nearer than the nearest run of the source, gets no farther than the farthest one, and has a mean distance that the source has too. `off` names those that are not so yet, with `because` as the reason, and the test fails once one of them is right. Pictures have tenths of a centimetre, so 0.11 is as good as the same place. With `open`, there is no way into the other game yet. The
test then fails once the rest comes true. The state of such a case is about `expects` and `writes`. `because` says so if `apart` was only measured.

- Each rule of a conversion has a case. Those from before that have none are in `WITHOUT_CASE` in `core/tests/rules.rs`, which only gets shorter and takes no new rule.
- A mistake that somebody finds in a conversion gets a case before its fix, and that case has to fail without the fix.

**What has no case yet**, because a case cannot build or claim it:

- a player who is led by a recording
- doors that go away with a kill
- a view that a teleporter leaves alone
- a run that begins again
- a ball that finds no way to its target
- the places of balls in flight
- the pads, teleporters and blocks in the map of a conversion

# All installed scenarios

`targets_look_alike` in `core/tests/corpus.rs` converts every installed scenario of KovaaKs, plays it and its conversion twice, and compares what somebody who stands still sees of the
targets. Playing takes almost all of the time, so the test remembers what it has played.

    cargo test --profile quick -p aimport-tests --test corpus targets_look_alike -- --ignored --nocapture

`quick` is a build like `release` that keeps what has not changed since the last one, so it is ready sooner. Its programs are slower, so nobody gets them.

## What is remembered

The files are in `target/memory`. Deleting them, or setting `AIMPORT_FRESH=1`, plays everything again.

| What | Played or converted again if one of these is different |
|---|---|
| a played run | the file, each file that it has asked for, the wish, the constants of its game, the code on which a run depends |
| a run that the converter plays itself | the same |
| a whole comparison | the file, each file that it has asked for, all constants of a conversion, all code of a conversion |

- The code on which a run depends is found by following the paths in the code from `play` of a trainer on (`core/tests/memory/code.rs`). What only writes files does not count. Comments never do.
- A run of KovaaKs depends on what the game reads from the file, but not on how. If the code of the reader has changed, the test reads the file and looks whether the same comes out.
- A file is read once for its conversion. `core/tests/memory/listener.rs` stands between the converter and the game, and gives what was read to whoever needs it next.
- The version of the compiler and `Cargo.lock` count as code.

## What keeps it honest

- Each time, a few remembered runs and comparisons are played again, others each time. If one is different, the test ends with `BLOCKED`, because then something is missing in the table above. A mistake that concerns most
  runs is noticed at once, one that concerns only a few may take many tests.
- So the list of the code has to be complete. It was compared with a recording of all code that 1,392 runs of 508 scenarios of both games really used: nothing was missing.
- The test `the_converter_reads_nothing_else_of_a_scene` fails if the converter uses a part of a run that is not remembered.
- Before a release, the test runs once with `AIMPORT_FRESH=1`.

## How long it takes

Measured with 2,070 scenarios on 16 threads, on 30 December 2026.

| After a change of | Time |
|---|---|
| nothing, or only the app, the page or the docs | half a second |
| the converter or a writer | about 7 seconds |
| the simulation or a constant that a run reads | about 4 minutes |

While working on some scenarios, `AIMPORT_ONLY` takes only those with a text in their name or their file.
