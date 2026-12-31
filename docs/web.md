# The app in a browser

The same page as the app (docs/app.md), but without a program on the computer: the converter runs inside the browser as
WebAssembly, and GitHub Pages only hands out files. It is meant to take the place of the program later. Until then both
are built from the same sources, and the program stays as it is.

## What is different

| | Program | Browser |
|---|---|---|
| Scenarios | all that are installed | those that somebody opens, with "Open files" or by dropping them on the page |
| Result | "Install" writes into the folders of the games | "Download" gives the files |
| Files that a scenario names | from the folders of the games | from the files that were opened |
| Real shapes of the bots, props and models of KovaaKs | from the installed game | from the folder of the game, if somebody chooses it |
| Cores | nearly all | one. Of 15 conversions, most took less than 2 seconds and the longest 7 |
| Bots between walls that lean | both games play the scenario to find their jumps and their gravity (docs/porting-followup.md, C-042) | not done, because that would take minutes with one core. Such bots turn before they touch a wall, and stay lower than in KovaaKs |

Everything else is the same: watching both versions, playing them, the report, editing a copy, and the files of a
conversion. Files never leave the
computer, because nothing is sent anywhere.

## Opening files

- A scenario is a `.sce` file of KovaaKs or a `.scen` file of Aimbeast. Several files can be opened at once.
- A scenario of KovaaKs has everything inside, except for recorded movement. That is in a `.bin` with the same name, which has to
  be opened too. Few scenarios have one, and the report says if it is missing. A scenario of Aimbeast names other files: bots, movement profiles, characters,
  weapons and maps. They must be opened too, together with it or later. Aimbeast does not start a
  scenario without them, so nobody can play it before all of them are there, and the page names those that are still missing.
- Files of both games can be open at the same time. A file with the same name as one that is open takes its place.
- The list is empty again after the page is reloaded.

## The folder of KovaaKs

Some shapes are content of the game, so they are not in the page: the bodies of targets, brushes and props, and the models of characters with their bones and animations (docs/app.md, "Models of characters"). The program reads them from the installed game. The page can do the same after somebody has shown it the game.

- **Choosing.** "Choose the archive" in the tab "Playing" takes the file `FPSAimTrainer-WindowsNoEditor.pak` in `FPSAimTrainer/FPSAimTrainer/Content/Paks`, below `steamapps/common` of Steam. It has everything that comes from the game, so the page offers it first. "Choose the whole folder" takes the folder `FPSAimTrainer`, or any other one that has the archive somewhere
  inside. The file or the folder can also be dropped on the page.
- **What is read.** Only this archive, and of its 6.9 GB only the index and the files of the shapes that a scenario needs. The browser gives the page pieces of the file, so it never is in memory as a whole.
- **What stays on the computer.** Everything. The page has no server that could take a file, and writes nothing into the folder.
- **"Upload".** Before a page may read a whole folder, Chrome and Edge ask whether all of its files should be uploaded. The page says that nothing leaves the computer all the same. They also look at each file of the folder first, and KovaaKs writes one or two for each run: a folder with many runs can have 90,000 of them. Neither happens with the archive alone, or if the
  folder is dropped.
- **How long.** Until the page is closed or loaded again. The page asks nothing until then. After an update of the game, it has to be chosen again.
- **Without it.** Everything can be played. The shapes are those that AimPort builds:
  - Domes and half balls of a map are regular here, and their corners are 0.5 to 0.75% of the radius beside those of the game for the most part, and 2% at most.
  - The balls that most targets are made of are 2% larger than in the game on average. So 2.3% of the shots that hit here would miss in the game, all of them close to the edge.
  - Bots with the visible model as their target (`MeshHitDetection`) can only be hit in their simple shape. That is another place on the screen, so the page says it for each scenario where it happens, under "Not played yet" and with the button beside it.
  - Some props and brushes stop bots, players and shots at a slightly other place.
- **Browsers.** Chrome, Edge, Firefox and Safari on a computer. The archive can be chosen in all of them, and a whole folder in all versions since August 2025.

How it is built: the button is an `input` with `webkitdirectory`. The newer `showDirectoryPicker` refuses all folders in `C:\Program Files (x86)`, which is where Steam is by default. The worker with the converter keeps the file and lets the converter read pieces of it at once (`FileReaderSync`), through the only function that the converter gets from the page. The reader
itself is in `platform/archive`, which the program uses too. If the folder is chosen while the converter has already played something without it, the worker starts the converter anew and opens the files again.

## Downloading

- A conversion with one file is downloaded as this file. The page says into which folder it belongs.
- A conversion with several files is a ZIP file with the folders of the game inside, seen from the `steamapps` folder of
  Steam. Unpacked there, every file is in its place. If the game is in another library of Steam, it is the `steamapps`
  folder of that one.
- "Save" of an edited copy works the same way, with the conversion in the same ZIP file if that is wanted.
- The page keeps no backups. Whoever replaces an older conversion in the folders of a game should keep a copy of it.

## How it is built

`python scripts/web.py` builds everything into `dist/web`, and `python scripts/web.py --serve 4748` also shows it at that
port of this computer. It needs what the program needs (docs/app.md), and the target `wasm32-unknown-unknown` of Rust.

- `apps/desk/src/lib.rs` has what both kinds of the app do with a scenario. `apps/desktop/src/app` adds the server and the folders of
  Steam, and `apps/web` adds opened files and downloads.
- `apps/web` becomes `aimport.wasm`. The page first gives it `constants.json`, which has its numbers (docs/constants.md). The page writes a question into its memory: a line with the same path that the server of
  the program understands, and the content after it. The answer is a line of JSON, and after it the file to download, if
  there is one.
- The page asks through `state/link.ts` in the program and through `state/link.web.ts` in the browser. The build with the
  configuration `web` exchanges the two. In the browser a worker holds the converter, so the page stays usable while it
  is busy. If the converter fails, the worker starts it anew and opens the files again.
- A run that somebody plays waits for the page between two turns. The program has a thread for that. A browser has none,
  so the run is a future that is polled once for each turn.

## Publishing

`.github/workflows/pages.yml` builds the page on GitHub and publishes it with GitHub Pages. It only runs when somebody
starts it by hand under "Actions". Before the first time, "GitHub Actions" must be chosen under Settings, Pages, Source.

- A wiki on GitHub cannot run it, because wikis have no scripts.
- With the free plan of GitHub, Pages needs a public repository. The page itself is public in any case.

## Help

The button "About" opens five pages in both kinds of the app: `docs/about.md`, `docs/features.md`, the settings from their props
(docs/app.md), `CHANGELOG.md` and `docs/credits.md`.
`apps/page/help.ts` turns them into code when the page is built, so each text exists only once.
The build stops if the first version in `CHANGELOG.md` is not the one in `Cargo.toml`, so no version comes without notes.

## The same run

A scenario with the same seed plays the same in the program and in the browser, if both have the shapes of the installed game or neither does.

- Both take the functions for angles, powers and the length of ways from the same place (`core/geometry/src/maths.rs`). Rust would take those of Windows for the program and its own ones for WebAssembly. Both are right, but round some results in another way: `sin` and `cos` 1.6% of them, `atan2` 18%, `hypot` 17%, `powf` and `exp` 10%, `exp_m1` 37%, mostly by the last digit.
- Measured on 28 December 2026 with 26 installed scenarios of KovaaKs, 20 s each, where every bot dies after 3 s, with and without the installed game: with the functions of Rust, bots parted at some time in 3 of them, by up to 34 m, because bots that turn by chance make such a difference larger. With the same functions in both, all 26 runs were the same to the last digit.

## Limits

- Opened files stay in the memory of the page until it is closed.
- Files that come with Aimbeast are not in the page. A scenario that names one needs it opened as well.
- The folder of KovaaKs also has the own scenarios of a player (`Saved/SaveGames/Scenarios`), with the recorded movement (`.bin`) beside them. The page does not list them. Those of the workshop are in another folder, `steamapps/workshop/content/824270`.
