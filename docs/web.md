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
| Cores | nearly all | one. Of 15 conversions, most took less than 2 seconds and the longest 7 |

Everything else is the same: watching both versions, playing them, the report, editing a copy, and the files of a
conversion. Files never leave the
computer, because nothing is sent anywhere.

## Opening files

- A scenario is a `.sce` file of KovaaKs or a `.scen` file of Aimbeast. Several files can be opened at once.
- A scenario of KovaaKs has everything inside, except for recorded movement. That is in a `.bin` with the same name, which has to
  be opened too. Few scenarios have one, and the report says if it is missing. A scenario of Aimbeast names other files: bots, movement profiles, characters,
  weapons and maps. They must be opened too, together with it or later. The report names what is missing.
- Files of both games can be open at the same time. A file with the same name as one that is open takes its place.
- The list is empty again after the page is reloaded.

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

The button "Help" opens five pages in both kinds of the app: `docs/about.md`, `docs/features.md`, the settings from their props
(docs/app.md), `CHANGELOG.md` and `docs/credits.md`.
`apps/page/help.ts` turns them into code when the page is built, so each text exists only once.
The build stops if the first version in `CHANGELOG.md` is not the one in `Cargo.toml`, so no version comes without notes.

## Limits

- Opened files stay in the memory of the page until it is closed.
- Files that come with Aimbeast are not in the page. A scenario that names one needs it opened as well.
