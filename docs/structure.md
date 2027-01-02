# The new structure of the code

**Status: done on 2026-12-24.** This is how the code is built and why. "What became of the plan" at the end lists what turned out
differently.

## Why

- The code had grown to about 38,000 lines, with 29,000 more for tests, in six days. Finding everything about one topic, such as
  dashes, meant looking into many files and into five docs.
- Files referred to each other in loops, 15 of them in one trainer alone, so nothing could be changed or tested on its own.
- Several people or agents should be able to work at the same time without getting into each other's way.

The goal is a modular monolith: one program that is built and shipped as a whole, made of crates with firm borders. The
trainers are split by feature.

## Layout

```
core/
├─ geometry/           points, turns, shapes, meshes
├─ contracts/          what the other crates agree on: scenario, report, problems, the Trainer interface
├─ support/            helpers of several crates: tables, settings, work in parallel
├─ physics/            how a body walks, jumps, falls, is pushed, and meets walls
├─ simulation/         bots, the player, zones, whole scenes
├─ trainers/
│  ├─ kovaaks/         one crate, with a folder for each feature
│  └─ aimbeast/        one crate, with a folder for each feature
├─ convert/            from one trainer to another
└─ tests/              everything that crosses crates or features
platform/
├─ archive/            the archive of an installed game, from anything that gives pieces of a file
└─ desktop/            Steam folders, installing files
apps/
├─ desk/               what the program and the browser version share
├─ desktop/            the program and its server
├─ web/                the browser version
└─ page/               the page
```

Each crate may only use those above it in this table. The compiler refuses loops between crates.

| Crate | Uses |
|---|---|
| `geometry` | nothing of ours |
| `contracts` | `geometry` |
| `support` | `geometry`, `contracts` |
| `physics` | `geometry`, `contracts`, `support` |
| `simulation` | all above |
| `trainers/*` | all above, but never another trainer |
| `convert` | all above |
| `platform/archive` | all above but `convert` |
| `platform/desktop` | `contracts`, `platform/archive` |
| `apps/*` | everything |

- **A trainer is one crate, and a feature is a folder in it.** A crate for each feature of a trainer would make dozens of tiny
  ones that all share one file format.
- **The simulation does not know the trainers.** It has general rules with settings, such as "turns around below 95% of its
  highest speed". A trainer chooses the settings for its game. So the searches of a trainer can play the simulation without a
  loop, and a third trainer only needs new rules for what neither game has.
- **Physics is general too.** It knows how a body with some speed, friction and gravity moves, but not for which game.

## Contracts

**What belongs there:** everything that two or more crates have to agree on. That is mostly types, and a few interfaces.

**What does not:** logic, helpers, and types that only one crate uses.

Every crate depends on it, so a change there rebuilds everything and can break everybody's work. It gets a small commit of its
own, before work in parallel starts.

It has the neutral scenario (`scenario`), the report, what can be wrong in a file, the `Trainer` interface with `Search`,
`NewScenario`, `Part`, `FileName` and `FindFile`, the types of a scene and of a run, and what somebody changes in a copy
(`draft`).

- **Only the types of the scenario are there.** Small functions that only read one type stay with it. Finding obstacles in a map
  and the like is in `physics`.
- **In Rust, the methods of a type have to be in its crate.** So logic outside of `contracts` is a function, or a trait of the
  crate that it is in.

### The interface and its defaults

`Trainer` covers whole files: check, describe, read, play, edit, search and write.

**What a trainer does not convert is "not converted" in the report.** It never does nothing in silence, because every loss has to
be in the report. A reader notes every value of the scenario with `Report::expect`, and `Report::finish` reports each one that the
writer left out. So a new trainer is honest from its first day, and gets better feature by feature. A test converts to a trainer
that writes nothing, and finds every setting in the report.
If a bot becomes something else, such as a launch pad or a block, `Report::add_bot` also says that its movement and its weapon are gone.

## Feature folders

```
trainers/kovaaks/dash/
  mod.rs
  read.rs          from the file into the scenario
  write.rs         from the scenario into the file
  drifts.rs        further files are named after their topic
  tests.rs         tests of this module, which can reach what is private
  props/
    *.md           one file for each setting, named as in the game
```

- A feature has the same name in every trainer, so whoever knows the name knows all places.
- A feature that a trainer has settings for but no code of its own only has `props`, such as `adaptive`, which nothing converts yet.
- A feature does not use another feature. What several of them share goes into a file below them. The compiler does not check
  this within a crate, so a test does.

The parts of a trainer are layers, and `core/tests/features.rs` checks them:

| Layer | What is in it | May use |
|---|---|---|
| `file` | the format of the game: records, sections, tables, presets | nothing of the trainer |
| `common` | what several features share, one topic for each file | `file` |
| the features | `adaptive`, `body`, `crouch`, `dash`, `distance`, `flight`, `jump`, `map`, `movement`, `path`, `reaction`, `score`, `session`, `spawn`, `wall`, `weapon` and `zone` | `file`, `common` and themselves |
| `read`, `write`, `play`, `editing` | what puts whole scenarios together | everything |

## Props

Each setting of a game has one Markdown file in the folder of its feature. A short header has the facts, and the text below
explains. For example, `core/trainers/kovaaks/src/session/props/Timelimit.md`:

```markdown
---
label: Time Limit
scenario: time_limit
unit: s
depends on: Timescale
status: read
rules:
section: Scenario
---
Seconds until the run ends. They pass at the speed of "Time Scale".
```

`docs/app.md` explains the fields.

- **A file never names the other game.** Both name the same place in the scenario, so the pairs can be worked out.
- **A setting that several features use** has one file, in the feature where it belongs. The others only refer to its name.
- **The page of settings is generated** from these files.
- **The table of features and the list of gaps stay written by hand.** The table compares both games in its texts, which a prop
  never does, and most of its rows about maps are no settings. The gaps have counts over all installed scenarios.
- **Tests check** that every setting that the code reads or writes has a file, that every name in `depends on` exists, and that
  every place in `scenario` exists.

The conversion itself stays in Rust. Formulas and searches as data would be harder to read and to test.

These files replace the idea of marking rules in doc comments or with attributes.

## Tests

| What | Where |
|---|---|
| one module | `tests.rs` beside it |
| several features or crates, such as conversions from one game to the other | `core/tests` |
| whole scenarios of the installed games | `core/tests`, only with `--include-ignored` |

- **The second simulation stays.** `core/tests/replay` plays conversions with code of its own. Nothing else would find mistakes in
  `simulation`, because the searches and the app use the same code.
- **`rstest` is not needed.** Only 30 to 80 of the 802 tests share their steps, so it would save 1 to 3% of the test code.

## Several agents at once

- **One agent, one folder.** An agent owns a feature folder of one trainer, with its code, tests and props, and works in a
  worktree of its own.
- **`contracts` goes first and alone.** Work in parallel starts after it is in `master`.
- **Test the own crate while working.** `AGENTS.md`, under "Checks before a commit", says which command to use when.
- **A few at once, not ten.** The complete tests use most of a computer.

## What became of the plan

- **`contracts` lost its loops first,** by hand. Scripts then moved the files into crates and features, and wrote all paths anew.
  Three agents did the rest at the same time: one for each trainer, and one for the props.
- **Nothing in it changed a conversion.** After each part, all installed scenarios were converted again, and each of the 13,941 new files and
  every report was the same as before, byte for byte.
- **The interface has no part of its own for each feature,** because the report already covers what is missing.
- **There are more props than planned:** 716 instead of 254, because the page did not know many settings that a conversion uses.
- **`support` and `apps/desk`,** which were only proposals, are crates now.
- **Playlists** are not converted yet. They get a place in `contracts` once they are.
