# Tests of all installed scenarios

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
