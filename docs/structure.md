# The new structure of the code

**Status: a plan from 2026-12-24. Nothing has been moved yet.** The owner decided on the layout, on contracts, on feature
folders with their props inside, on tests beside their modules, and on migration scripts. What is only a proposal says so.

## Why

- The code grew to about 38,000 lines, with 29,000 more for tests, in six days. Finding everything about one topic, such as
  dashes, means looking into many files and into five docs.
- Files refer to each other in loops (see "Loops today"), so nothing can be changed or tested on its own.
- Several people or agents should be able to work at the same time without getting into each other's way.

The goal is a modular monolith: one program that is built and shipped as a whole, made of crates with firm borders. The
trainers are split by feature.

## Layout

```
core/
├─ geometry/           points, turns, shapes, meshes
├─ contracts/          what the other crates agree on: scenario, report, problems, the Trainer interface
├─ physics/            how a body walks, jumps, falls, is pushed, and meets walls
├─ simulation/         bots, the player, zones, whole scenes
├─ trainers/
│  ├─ kovaaks/         one crate, with a folder for each feature
│  └─ aimbeast/        one crate, with a folder for each feature
├─ convert/            from one trainer to another
└─ tests/              everything that crosses crates or features
platform/
└─ desktop/            Steam folders, installing files
apps/
├─ desktop/            the program and its server (today `cli`)
├─ web/                the browser version (today `web`)
└─ page/               the page (today `cli/page`)
```

Each crate may only use those above it in this table. The compiler refuses loops between crates.

| Crate | Uses |
|---|---|
| `geometry` | nothing of ours |
| `contracts` | `geometry` |
| `physics` | `geometry`, `contracts` |
| `simulation` | all above |
| `trainers/*` | all above, but never another trainer |
| `convert` | all above |
| `platform/desktop` | `contracts` |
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

What goes in, as a first list (proposal):

| What | Today |
|---|---|
| the scenario: time, score, player, bots, weapons, map | the types of `model.rs`, `model/profiles.rs`, `model/map.rs` and `model/aiming.rs` |
| the report and its entries | `report.rs` |
| what can be wrong in a file | `problem.rs` |
| the `Trainer` interface, `Search`, `NewScenario`, `Part`, `FileName`, `FindFile` | `Game` and more in `games/mod.rs` |
| how long a search may take, `Effort` | `convert.rs` |
| what a player of a scenario sees: the types of a scene and of what to show | `scene.rs` |
| what somebody changes in a copy: `Draft`, `Order` and their parts | `draft.rs` |

Two things to mind:

- **The scenario is not small.** `model` has about 3,200 lines with its tests, because it also has logic. Only the types go into
  `contracts`.
- **In Rust, the methods of a type have to be in its crate.** So logic that leaves `contracts` becomes a function, or a trait of
  the crate that it moves to.

### The interface and its defaults

Today, `Game` covers whole files: check, describe, read, play, edit, search and write. It becomes `Trainer`. Each feature
gets its own part of the interface with a default.

**The default of a feature is "not converted", and the report says so.** It never does nothing in silence, because every loss
has to be in the report. So a new trainer is honest from its first day, and gets better feature by feature.

## Feature folders

```
trainers/kovaaks/dash/
  mod.rs
  read.rs          from the file into the scenario
  write.rs         from the scenario into the file
  play.rs          how it behaves in this game: the settings for the simulation
  tests.rs         tests of this module, which can reach what is private
  props/
    *.md           one file for each setting, named as in the game
```

- A feature has the same name in every trainer, so whoever knows the name knows all places.
- A feature does not use another feature. What several of them share goes into a file below them. The compiler does not check
  this within a crate, so a test does.

A first draft of the features (proposal). It goes by the names of today's files, so look into each one before it moves:

| Feature | KovaaKs today | Aimbeast today |
|---|---|---|
| `file` (shared by all) | `format`, `map/json`, `map/value`, `write/sections`, `write/slots`, `write/templates` | `format`, `schema`, `files`, `parts`, `presets` |
| `map` | `map` and most of its folder, `write/map_data` | `map`, `map/blocks`, `map/items`, `map/meshes`, `map/read`, `map/scenery`, `map/blocked`, `slopes` |
| `zone` | `write/zones` | `map/zones`, `map/read/zones` |
| `spawn` | `groups` | `map/spawns`, `bots/waves`, `bots/lives` |
| `path` | `paths`, `write/paths` | `tracks`, `hops` |
| `body` | `write/bodies` | `characters`, `bots/growth` |
| `movement` | `profiles`, `steering`, `write/movement`, `write/profiles` | `movement`, `drag`, and in its folder `speeds`, `timers`, `stops`, `waiting`, `restarts`, `floors` |
| `wall` | – | `movement/walls`, `bots/tuning` |
| `distance` | – | `movement/distances` |
| `crouch` | `crouching`, `write/crouching` | `movement/crouching` |
| `jump` | `rise` | `movement/jumps`, `bots/leaps` |
| `dash` | `dashes`, `sprints`, `cooldowns`, `write/dashes`, `write/abilities` | `bots/blinks` |
| `flight` | `flights`, `glides`, `boosts`, `drifts`, `write/boosts` | `movement/boosts` |
| `reaction` | `reactions`, `write/freezes` | `movement/reactions`, `movement/events`, `bots/hits`, `bots/knockback`, `bots/pushes`, `bots/slowing` |
| `weapon` | `aiming`, `gunfire`, `fuses`, `write/weapons`, `write/misses` | `bots/gunfire`, `characters/aiming` |
| `score` | `rules` | – |
| `editing` | `editing` | `editing` |
| not sorted yet | `backfire`, `kinds`, `tilts` | `systems`, `movement/coupled`, `movement/fading`, `movement/lost`, `movement/lives` |

`recorded` of both trainers has tests that compare with recorded numbers. They go with their features.

## Props

Each setting of a game has one Markdown file in the folder of its feature. A short header has the facts, and the text below
explains. For example, `trainers/kovaaks/session/props/Timelimit.md`:

```markdown
---
label: Time Limit
scenario: time_limit
unit: s
depends on: Timescale
status: confirmed, read or inferred
rules:
---
Seconds until the run ends. They pass at the speed of "Time Scale".
```

| Field | What it says |
|---|---|
| `label` | what the editor of the game calls it, or `–` |
| `scenario` | its place in the neutral scenario, or `none` if there is no place for it |
| `unit` | its unit in the file |
| `depends on` | other settings of the same game that change what it does |
| `status` | how we know: confirmed in the game, read in its code, or inferred |
| `rules` | the rules in `porting-followup.md`, such as C-039 |

- **A file never names the other game.** Both name the same place in the scenario, so the pairs can be worked out.
- **A setting that several features use** has one file, in the feature where it belongs. The others only refer to its name.
- **The lists are generated:** the page of settings, the table of features and the list of gaps come from these files. The old
  hand-written copies go away, or the docs only grow.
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

On 2026-12-24, 332 tests are inside 73 code files, 411 are in 11 files of their own in `src`, and 46 are in 7 files in
`core/tests`.

- **The second simulation stays for now.** `core/tests/replay` plays conversions with code of its own. It is the best check that
  the move breaks nothing. Afterwards, decide whether the tests can use `simulation` instead, which would remove several
  thousand lines. Then nothing independent would find mistakes in the simulation any more.
- **`rstest` is not needed.** Only 30 to 80 of the 802 tests share their steps, so it would save 1 to 3% of the test code.

## Loops today

Found by a script that reads all `use` lines, without tests:

- **Between the big parts:** `games` and `convert` (only because of `Effort`), `games` and `draft` (because of `NewScenario`),
  `scene` and `session` (they use each other's parts).
- **In `games/kovaaks`, 15 files:** `backfire`, `boosts`, `crouching`, `dashes`, `drifts`, `flights`, `fuses`, `gunfire`, `map`, `paths`,
  `profiles`, `reactions`, `read`, `sprints`, `tilts`. Also four in `write` (`abilities`, `boosts`, `dashes`, `freezes`), three in `write`
  (`map_data`, `paths`, `zones`), and `map/bodies` with `map/json`.
- **In `games/aimbeast/movement`, 11 files:** `coupled`, `crouching`, `fading`, `jumps`, `lost`, `reactions`, `read`, `speeds`, `stops`,
  `timers`, `waiting`.
- **In `games/aimbeast`, 9 files:** `bots`, `bots/hits`, `bots/knockback`, `bots/slowing`, `characters`, `map`, `movement`, `slopes`, `write`.
  Also `map/blocks` with `map/meshes`, and `map/blocked` with `map/read`.

## Where the other files go

| Crate | Files of `core/src` today |
|---|---|
| `geometry` | `model/space.rs`, `model/mesh.rs` |
| `physics` | `walking.rs`, `walls.rs`, `pushing.rs`, `distances.rs`, `heights`, `zones/jet.rs`, `model/map/capsules.rs`, and what `model/map.rs` has to find obstacles |
| `simulation` | `zones.rs`, `zones/actor.rs`, `zones/crowd.rs`, `zones/growth.rs`, `zones/hero.rs`, `scene.rs`, `session.rs`, `session/fire.rs`, `judge.rs` |
| `convert` | `convert.rs` |

Not decided yet:

- `settings.rs` (the account of settings that nobody read), `tables.rs` and `parallel.rs` are helpers that several crates use.
  They do not belong into `contracts`. A small crate `core/support` is the proposal.
- `desk.rs` is what the program and the browser version share. The proposal is a crate of its own in `apps`.
- Playlists are not converted today. They get a place in `contracts` once they are.

## How to get there

Scripts do what is mechanical, and people or agents do what needs a decision.

| A script can | Needs a decision |
|---|---|
| move files into the crates | what belongs into `contracts` |
| write all paths in the code anew | the loops within the trainers |
| move tests into files of their own | splitting files with several topics, such as `profiles.rs` with over 1,600 lines |
| draft the props from `settings.md`, with 254 settings | how settings depend on each other |

**Steps.** The project works after each one, and the work can stop there.

1. Decide on the list for `contracts`, on paper.
2. Move `Effort` and `NewScenario`, and give `scene` and `session` one direction, by hand. Then no loop is left between the big parts.
3. Run the scripts for the crates and for the tests.
4. Make five props as a trial, for speed, acceleration, friction, jumps and turns at walls, because these depend on each other. The
   owner looks at them, as files and on the page. Then a script drafts the rest.
5. Sort the trainers into feature folders, one feature at a time. KovaaKs and Aimbeast can go on at the same time.
6. Generate the lists from the props, and remove the old copies.
7. Decide about the second simulation, and remove scripts and rules that nobody needs any more.

**Rules for the scripts.**

- They run on a copy first, as often as necessary, while `master` stays usable. They run once on `master`, and are removed then.
- They refuse to start if there are uncommitted changes.
- Moving files is a commit of its own, without other changes, so that Git keeps their history.

**Checks before a step gets into `master`.**

- `cargo fmt`, `cargo clippy --all --workspace` and all tests, also the ignored ones. This took four and a half minutes on
  2026-12-24.
- Every installed scenario converts byte for byte as before, with the same report. Nothing in this plan changes a conversion.
- The program, the browser version and the page build.

## Several agents at once

- **One agent, one folder.** An agent owns a feature folder of one trainer, with its code, tests and props, and works in a
  worktree of its own.
- **`contracts` goes first and alone.** Work in parallel starts after it is in `master`.
- **No shared lists by hand.** The lists of settings, features and gaps are generated. Each change gets a small note in a file of
  its own, and a release collects them into `CHANGELOG.md` (proposal).
- **Test the own crate while working,** and everything once before the merge.
- **A few at once, not ten.** The complete tests use most of a computer.
