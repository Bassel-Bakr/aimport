# Working on AimPort

AimPort converts scenarios between the aim trainers KovaaKs (`.sce`) and Aimbeast (`.scen`), and reports everything that a
conversion loses. This file is for everybody who changes the code, people and AI tools alike.

## Where things are

| Folder | What is in it |
|---|---|
| `constants/` | the numbers of the program, as JSON (docs/constants.md) |
| `core/constants/` | reads them once when a program starts |
| `core/logic/` | runs the rules of the simulation that are in JSON files (docs/logic.md) |
| `core/geometry/`, `core/contracts/` | places and shapes, and what all parts agree on: the neutral scenario, scenes, runs, drafts, the report and what a trainer has to do |
| `core/support/` | tables, settings and other helpers |
| `core/physics/`, `core/simulation/` | how players and bots move, and playing a scenario with both |
| `core/trainers/` | the reader and writer of each game, which don't know each other |
| `core/convert/` | the list of the trainers, and the conversion |
| `core/tests/` | tests over all of it, and recorded numbers |
| `core/sources/` | stops the build if a number in `constants/` comes from neither game (docs/constants.md) |
| `platform/archive/` | reading the archive of an installed game from anything that gives pieces of a file, for the program and the browser version |
| `platform/desktop/` | what only a computer with the games has: the folders of Steam, installing files, and giving the archive to its reader |
| `platform/window/` | the window of the app on a computer, with Tauri |
| `apps/desk/` | what the app does with a scenario, on a computer and in a browser |
| `apps/desktop/` | the programs: the app in its window for players, and commands with a small server for debugging |
| `apps/page/` | the page of the app, with Angular and Tailwind CSS, built with Bun 1.5 |
| `apps/web/` | the converter as WebAssembly, for the version that runs in a browser |
| `docs/` | how both games work, the rules of the conversion, and the design of the app |
| `scripts/` | builds of the program and the page for others, and small research tools |

Start with `docs/known-gaps.md` for what is missing, `docs/porting-followup.md` for the rules (C-001 and on),
`docs/simulation.md` for what a run has to do, `docs/performance.md` for what that costs,
`docs/app.md`, `docs/web.md` and `docs/builder.md` for the app.

## Rules

- **Matching the game is the hard rule.** It comes before speed, before tests and before what the code did until now. Read the code of the game first, then
  do what it does, in the simulations and wherever the converter plays or counts something itself. Nothing is guessed, and nothing is
  calculated that the game never does. The docs say for each rule whether it was confirmed, read or only inferred. Keep that up to date.
- **Docs first.** The docs are the source of truth. Write down a feature and its limits there, then write the code.
- **Report every loss.** Whatever a conversion leaves out or only approximates belongs into its report.
- **The games do not know each other.** A reader never names the game that a scenario goes to, and a writer never names the
  one that it comes from. Everything goes through the neutral scenario in `core/contracts/src/scenario`. A test checks
  this.
- **Features stay apart.** A trainer has a folder for each feature, such as `dash`, with the same name in every trainer. Below the
  features are `file` (the format of the game) and `common` (what several features share), and above them `read`, `write`,
  `play` and `editing`, which put whole scenarios together. A feature only uses what is below it, never another feature.
  `core/tests/features.rs` checks this.
- **Each crate only uses those above it** in the table: a trainer knows the physics and the simulation, but these don't know
  any trainer.
- **No numbers in the code.** What somebody chose or measured is in `constants/`, so that a change needs no compiling (docs/constants.md).
- **Read the game before you use a number, also one that the program already has.** A number only stands for what it was read for. For another use, read what the game does at that place, and give what you find a name and a source of its own. If
  the game has nothing, stop and ask before you build it. `core/tests/constants.rs` checks this.
- **No new decisions of bots in the code.** They are rules in `constants/` too, and older ones move there when they are changed (docs/logic.md).
- **New tests of behaviour are in the folder `tests` of a crate** and only use what is public, so that they also run with older code. Those that cross crates are in `core/tests`. Older ones stay in `tests.rs` beside their module.
- **Each rule of a conversion has a scenario of its own** in `core/tests/cases`, and each mistake gets one before its fix (docs/tests.md).
- **Doc comments** on every module, type, function, field and variant, tests included. Inside of functions, only
  `// SAFETY:` and short reasons for the maths. For anything else, split the function instead.
- **Comments never excuse a workaround.** Fix the cause, then delete the comment. If the cause is upstream, keep one line
  with the URL of the issue. No narration, no stale notes and no code that is commented out. Where possible, a type, an
  assert or a test takes the place of a comment.
- **Lints are fixed, not silenced.** Exceptions are in `scripts/checks/exceptions.tsv`, which only the owner changes.
- **Code that runs in each frame does not allocate**, and no `Vec` grows there through `push`. Its files deny
  `disallowed_methods` and `disallowed_macros` at the top, and `clippy.toml` lists what these are.
- **Cleanups** start with a list of findings, and wait for an OK. The output stays the same to the byte and gets no slower,
  both compared before and after. Each commit has one concern. If the right fix is big, say so instead of taking a shortcut.
  Tell the progress after each step.
- **No rule for tools**, here or in `.claude`, that is outdated, written down twice, or checked by a lint or a test.
- **The least code that somebody understands quickly.** First delete or change what is there, then use what the repository, the standard library or the platform has, and only then write something new. No changes on the side.
- **Never add** what nobody asked for, an abstraction before its third use, an option for later, handling of what cannot happen, a function that only calls another one, or a dependency without the OK of the owner.
- **Clear before short.** Names instead of calculations inside of a call, mistakes that the compiler finds, and never squeezed code to stay below a limit.
- **Smells and refactorings** have the names of refactoring.guru. Its design patterns only where one removes more code than it adds.
- **Experiments** are in `lab/`, which the app never uses. There is no folder for "shared" things.
- **Decisions** are short entries in `docs/decisions`. Read them before you change a design, and add one for each real decision.
- **The decompiled code is only for reading.** No line of it goes into code, tests, docs, commits or issues. Write facts in your own words with the version of the game, and read those notes first. If it and the game itself disagree, the game is right.
- **No files of the games, no scenarios by others and no keys** in this repository, not even in tests. Recorded numbers are
  fine.
- **Each setting of a game has a prop**, a Markdown file in the folder `props` of its feature (docs/app.md).
- `docs/about.md`, `docs/features.md` and the texts of the props are also the help of the app. Write them for
  players, and update them when a conversion gets better.
- **Every release has notes.** Before the program or the page is published, raise the version in `Cargo.toml` by
  [SemVer](https://semver.org) and write a section for it in `CHANGELOG.md`, for players: what is new, better or fixed, and which scenarios are worth converting
  again. The page shows it, and does not build without it.

## Checks before a commit

`./check` has to pass. `docs/checks.md` says what it looks at and which limits there are. `./check --fast` leaves out the tests.

- **While editing:** `cargo check`.
- **When a step is done:** `cargo test --profile quick -p <changed crate>`, such as `aimport-simulation`, and `cargo test --profile quick -p aimport-tests --test cases`. The first build with `-p` can take a minute or more.
- **Before the pull request:** `./check --change`.

Some tests need the installed games or take minutes, and only run with `-- --include-ignored`. While working, set
`AIMPORT_ONLY` so that they only use the scenarios that a change can affect (`core/tests/corpus.rs`). Run all of them once
before a commit that changes conversions. The comparison of all scenarios remembers what it has played (docs/tests.md).

- Commit messages look like `fix(#42): keep the pauses of bots`, with the number of the issue.

## Builds

| Command | Result |
|---|---|
| `cargo build --release` | the program |
| `python scripts/package.py` | `AimPort-<version>.exe` for others, in `dist` |
| `python scripts/web.py --serve 4748` | the browser version in `dist/web`, shown on this computer |
