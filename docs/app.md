# The app

The app lists the installed scenarios of both games, plays a scenario and its conversion together in 3D, shows the
report, and installs the conversion. Everything runs on this computer, and nothing needs the internet.

The same page is shown in three ways:

| | For | How |
|---|---|---|
| The window | players | `AimPort.exe` shows the page in a window of its own, with Tauri |
| The browser version | players without the program | GitHub Pages, without a program behind it (docs/web.md) |
| The server | debugging | `aimport app` serves the page to a browser on this computer, with its developer tools |

## Starting it

A double click on `AimPort.exe` opens the window. Closing it stops the program. If the app cannot start, for example because
there are no scenarios, the window says why.

`aimport app` starts the server instead, and opens the page in the browser. The console names the version and the address of the
page, and closing it stops the server.

- **Games.** The app asks the registry of Windows where Steam is, and reads the other libraries of Steam from
  `steamapps/libraryfolders.vdf`. For each game it takes the library in which Steam has installed it
  (`appmanifest_<number>.acf`), or else the first one with a folder of the game. So the games can be on different drives.
  `--steam` names a library or the folder of Steam instead.
- **Port.** Only the server has one. The page is on port 4747. If that one is taken, for example because the app runs already, it gets a free
  one. A port that is chosen with `--port` is never exchanged for another.
- **A game that is missing.** Its scenarios are missing in the list. Conversions for it can be watched and played in the
  page, but not installed.

## Models of characters

In some scenarios of KovaaKs, shots hit the visible model of a character and not its simple shape (C-110). And what props and some brushes stop exactly is only known from what the game has prepared of their meshes (C-113). Both is in the files of the game. These are not part of AimPort and not in its repository, so the program reads them from the
game on the same computer.

- **When.** The first time that a scenario with such a character, brush or prop is played. The result stays in memory until the program ends. Nothing is written, neither to the folder of the game nor elsewhere, and nothing is sent.
- **From where.** The archive `FPSAimTrainer-WindowsNoEditor.pak` in the library of Steam that has the game. Only the index and the few files that are needed are read, not the whole archive. Archives that somebody has added to the game do not count.
- **What.** The sizes, bones and capsules of the models, the animations that move the bones, and where weapons are in the hands. The table is in C-110, and all of it takes less than 0.1 s. Of brushes and props, their boxes, convex bodies and triangles. That table is in C-113.
- **Balls that are no balls.** In KovaaKs, the ball that nearly all targets are made of is a body with 254 flat sides, which is 2% smaller than a real ball on average (C-114). With the installed game, shots hit exactly that body. Without it, they hit a real ball, so 2.3% of the shots that hit here would miss in the game, all of them close to the edge.
  The page does not say this for each scenario. It only does for the models `Stylized Shape`, `Ghost`, `Mummy` and `Witch`.
- **Without it.** If the game is not installed, a file is missing, or an update has changed how the files are built, everything else is played as before. The page says that hits on the model are missing or that props are only close, and why (`Scene.unplayed`).
- **Never.** The archive has no secret today. If a later one is encrypted, the program gives up and does not look for a key.
- **The browser version** goes without until somebody chooses the folder of the game there (docs/web.md, "The folder of KovaaKs"). It then uses the same reader. The converter does not need any of this.

## What it does

1. **List.** All scenario files in the folders of both games and of their workshops, with a search by name. A small globe at the
   icon of the game marks those from a workshop. The button next to the search reads the folders again, for scenarios that somebody has added,
   made or deleted since the app was started. A game that was installed since then needs a new start. Each line has two buttons: "Edit" opens a copy at once, and "Play" shows the
   scenario and gets a run of the original ready, which starts with a click into the picture.
2. **Watch.** A click on one converts it in memory and plays both versions for the same time. The upper picture is the
   original, the lower one is the conversion. Both have the same camera, measured from the eyes of the player, so the
   same spot of the screen shows the same place even if the converter moved the whole map. The player touches no key, but
   the scenario may move the player: launch pads, teleporters, steep slopes and the shots of bots do, as in Anti-Centering.
   Then the pictures move along, and the distances next to them count from where the player is at that moment.
3. **Camera.** It starts at the eyes of the player and looks where they look. For KovaaKs, both are what the run has after its first frame (`Scene::seat`): a spawn point or a recording can turn the view, and `ThirdPersonCamera` puts the camera behind or above the player. In "Infernal Maze", that is 80 m above the map, and the picture looks straight down. A green ball as wide as the player's body shows where that is. If only the original has such a camera, the conversion begins at its player's eyes, turned in the same way. The mouse turns it, the keys W A S D move it, Q and E move it down
   and up, and Shift makes it faster. Buttons bring it back to the eyes of the player, above the map, or behind a bot.
   The view from above stays where it is, and a green ball shows a player who moves.
4. **Time.** Pause, a slider for the time, and speeds from a quarter to double.
5. **Hits.** Nobody shoots by itself. A bot that waits for the first hit would never move, so it gets one without damage
   a second after it appears, in both versions. A choice lets every bot die some time after it appears, which shows
   where the next ones appear. Bots that wait for the first hit then move at once.
6. **Seed.** All chance comes from the number in the field "Seed", and both versions always get the same one. The same
   number plays the same way again. "New seed" chooses another one.
7. **Play it yourself.** Each picture has a button for that (see below).
8. **Report.** What the conversion lost, with the same reasons that `aimport convert` prints (see below).
9. **Choices.** Checkboxes above the report, one for each reason why this conversion cannot be the same (C-123), and none if there is no such reason. Each says the reason, what it does and what happens without it. The way that is recommended is marked
   and chosen at first. They do not depend on each other. They count for watching, playing, installing and copies, and go back to what is recommended with another scenario.
10. **Edit a copy.** Changes the settings and the map of a copy (docs/builder.md).
11. **Convert or not.** The switch "Convert to …" at the top is on at first, and the page remembers it. Without it, the
   app is only about the scenario itself: one large picture, the numbers and runs of its own game, and no report, choices
   or "Install". Nothing is converted then, so a scenario is there sooner, and it also opens if its conversion
   would fail. Copies are saved without a conversion.
12. **Score.** How many points a run can give at most, and what sets that limit (see below).
13. **Install.** Writes the conversion into the folders of the other game, named `Kov2Beast …` or `Beast2Kov …`. Nothing
   is replaced without a second click, and files that are replaced are kept in a backup folder, which the page names.

## How it looks

The page has the look of shadcn/ui: neutral colours, thin borders, segmented controls and switches. It is dark at first.
A button in the bar at the top switches between dark and light, and the page remembers the choice. The pictures stay dark.

- **Places.** The list, the pictures and the report are next to each other, so that nobody has to scroll from one to the
  other. The list, or the settings of a copy, is on the left. The two pictures are in the middle, one above the other,
  because they are as wide as a screen of a game then. The time and the camera are below them. On the right is a panel
  with "Report", "Numbers", "Playing", "Score" and "Similar". Without a conversion, there is one picture with all the room and no "Report".
  Both sides can be made wider or narrower at their edge, and closed until only a bar of icons is left (docs/builder.md, "The panels").
- **Messages.** One line above the pictures says how things go, and what went wrong.
- **Loading.** A large spinner lies over each picture that is not ready yet. If only the conversion changes, as with a choice or the switch for
  converting, the picture of the original stays free and goes on.
- **Narrow windows.** Below 1280 pixels, the panel with the report is below the pictures and scrolls with them. The pictures
  leave room for its first lines, so that everybody sees that it is there, and its tabs stay at the top. After a run, the
  page scrolls to its results. Below 768 pixels, a switch shows either the list or the pictures with the report, and "About"
  and "Edit a copy" are icons.
- **Headings.** The headings of the panels and the tabs on the right have an icon, so that somebody finds them at a glance.
- **Sizes.** Texts have at least 13 pixels, and those that somebody reads for long at least 14. Lines of the help have at
  most about 75 letters.
- **Games.** Each game has its own icon next to its name: an orange target with a dart for KovaaKs, and a dark
  gray "A" with a red triangle for Aimbeast. The bars of a game have its colour. Both colours are the same in the dark and
  in the light, and the gray is the darkest one that is easy to see in both. The icons are drawn for this page after
  those of the games, in `styles.css`, because the repository has no files of the games.
- **Results.** "Same", "Close", "Searched" and "Left out" have the same icon and colour in the report and in the help. The
  word is always there too, or appears over the icon.
- **Buttons.** A button has an icon and its name. Only the usual ones, such as undo, close and new seed, are icons alone.
  Their name appears over them when the mouse or the keyboard is there, and screen readers read it. A second click that
  throws away changes or replaces files says so in words on the button.
- **Meshes.** The picture of a KovaaKs scenario shows a mesh that stops nothing as it is, and in its colours if they are flat,
  not the simpler bodies that stand for it in the simulation and in a conversion.
- **Nothing chosen yet.** In place of the pictures, the page says what to do first. In the browser version, the button
  "Open files" is there as well.

### The report

The report is written for players. What a setting is called in the files comes last.

- **Good to know.** Some things work in another way in the new game, and somebody who goes on building the scenario has to know how. Each of them has a note, above everything else and
  only if the scenario has it. At first, a note shows its title and one sentence. A click opens the rest, of which it has only the parts that apply:
  - **In the original:** what the scenario does there, with its own numbers and names.
  - **After the conversion:** what the new game does instead, by which objects, events and settings, and with the values that were chosen.
  - **What to expect:** where it plays differently, how close it is if AimPort has measured that, and when somebody notices it.
  - **If you change it:** what belongs together, what may be changed, and what breaks it.

  A note has a short name that never changes (`Note::key`), such as `wall-pushes`, so that a conversion can be told later to leave that out. Things that only work together share one.
  A note is no loss. It is in no group and no count, and the losses beside it have their own entries. The writer of a game adds the notes (`Report::note`), and each of them says which chapter
  it belongs to: the map, the player and the weapons, the bots, the spawning, or the score and the end of the run. It names settings and events as the editor of the new game shows them, or as its
  files do if the editor has no name for them, and it never names the game that the scenario comes from. The console prints all parts, before everything else. If something is there for several bots, its note has the
  numbers of each of them.

  | Name | When a scenario has it | Where it is written |
  |---|---|---|
  | `wall-pushes` | Walls that lean throw a bot up or down. In Aimbeast, it turns around when it touches them and jumps stronger (C-042). | `wall/rebounds.rs` |
  | `view-at-start` | Bots only appear where the player looks, and the new map only has the points for that (C-027). | `spawn/notes.rs` |
  | `whole-points` | All points have another factor, because Aimbeast rounds them or has a fixed rate for the distance. | `score/notes.rs` |
  | `bots-once` | Each bot appears once, and nobody comes back (C-125). | `spawn/seats.rs` |
  | `one-list` | Several places have a list of bots each, which are one list in Aimbeast (C-080). | `spawn/notes.rs` |
- Everything else is in one of four groups, with their counts on top. A click on a count shows or hides its group. "Left out"
  and "Close" are shown at first.
- "No effect" has what is not converted but changes nothing about how the scenario plays, such as its description or a
  setting that another one switches off. The page knows these by their reasons, from a list in `core/report.ts`. A reason
  that is not in this list counts as "Left out", so a new one never hides a loss.
- Each entry has the kind and the name of what it is about, and then the reasons as sentences. Of more than four, the
  first three are shown. The settings of the files are under "Settings in the files".
- What a conversion always leaves out, such as looks and sounds, has an entry of its own that names just that. So does a score without
  points. "The whole scenario" is only the name of an entry about everything, such as the time limit that each scenario gets.
- Entries of the same kind with the same reasons are one entry with all their names, for example five helper bots.
- The name of a setting is a link with dots below it, in the report and in the help. While the mouse or the keyboard is
  there, a tip shows its name in the editor of the game and what it does. A click opens it on the page "Settings" of the
  help. Names without a prop have no link, and neither do
  numbered ones, such as `MovementProfileWeight01`.

"Numbers" shows how fast the bots are, how far away and how high, as bars on one scale for both versions. "Playing" has
the settings of the mouse, the last runs and the keys. It opens by itself after a run.

### The help

"About" covers the page. It has the texts of `docs/about.md`, `docs/features.md`, the props, `CHANGELOG.md` and `docs/credits.md`, with
a list of their sections on the left. "Back" above it, "About" and the Esc key go back to the scenario.

- The tables of the features show one direction at a time, so they have one result for each feature instead of two.
  Features that do not exist in the game of the original are not shown then.
- A search, and a button for each result with its count, choose what is shown.
- In a narrow window, each row becomes a block with everything below each other. In a wide one, texts and tables use the
  whole width.

- "What's new" has all versions with their day, the newest one first. It begins with how close conversions are to
  their originals (C-092), if that was measured. The changes are grouped by what is new, better or fixed, and by which
  scenarios are worth converting again. After an update, "About" and "What's new" have a blue
  dot until somebody opens that page. The browser remembers the version for that, and a new visitor sees no dot.
- "Settings" has all props, by the parts of the editors. Within a part they are sorted by their names in the game, and
  those without one come last. Settings with the same name and text are one row. The search finds a setting by its name in
  the files, by its name in the game and by what it does. `/game-settings#KovaaKs/ScorePerKill` opens it at one
  setting, so a link can be shared. Each name in the list is such a link, and the icon before it copies that: in the program the one of the website, and always without the question mark at the
  end of a name. The Back button of the browser returns to where somebody clicked.
- **Addresses.** The pages are at `/about`, `/features`, `/game-settings`, `/changelog` and `/credits`, so each can be shared. Opening or closing them only changes the
  address and never loads the page again, so a copy that somebody edits stays as it is, and the Back button returns to it. GitHub Pages gets a copy of the page for each.
- "Credits" names the people who helped, with what they did and a public link, how to help, and the software in AimPort. Its links
  open in a new tab, so that the scenario stays open. "All licenses" at its end shows `LICENSES.txt`, which only builds for others
  have.

The icon of GitHub at the top of the page, beside "About", leads to the repository.

**Reporting a mistake.** The bug beside it opens the form for mistakes on GitHub in the browser, with the version of AimPort, the direction of the conversion that is shown, and the last error. Names of folders are taken out of the error, because they can have the name of a person. AimPort sends nothing itself, and cannot attach the file: the form asks for it, and says that everybody can read it.

## How it is built

The page is an Angular project in `apps/page`. `cargo build` builds it with Bun (`apps/desktop/build.rs`) and puts the result into
the program, so the program needs neither Bun nor the internet. Building it needs Bun 1.5 and Node, and the internet
once for the packages.

- The look is made of classes on ordinary elements, such as `btn btn-outline`, `card` or `switch`. They are Tailwind
  classes in `src/styles.css`. There is no library of components, because buttons, switches and folds of the browser
  itself need no code and work with the keyboard and with screen readers.
- `help.ts` turns the texts of the help into HTML before each build, and the tables of `docs/features.md` into a list of
  rows. The build stops if a row has a result that the page does not know, or a cell too many. It also makes the page
  "Settings" from the props, and stops if one has no text or a part of the editor that the page does not know.
- A directive (`parts/names.ts`) finds the names of settings in a text and makes the links. A tip is one element for the
  whole page, so names need no component of their own.
- An icon is a class too: `icon icon-[lucide--pencil]`. The build finds these names in the source and puts only those
  icons from Lucide into the styles, so a name must be written out in full.
- A colour has a light and a dark value in one place, with `light-dark()` of CSS. The switch only changes the
  `color-scheme` of the page.
- Something is a component only if it has logic of its own: the list, the button that opens files, the pictures, the
  controls, the three pages of the panel on the right, the help, the editor, and its groups, lists and settings, which
  repeat.

| Command in `apps/page` | What it does |
|---|---|
| `bun run build` | builds the page, which also checks the templates |
| `bun check` | checks the types |
| `bun lint` | looks for mistakes, with the rules in `bunfig.toml` |
| `bun fmt` | puts the code into the common form |
| `bun test` | tests what can be tested without a browser |

- `src/app/core` has what does not depend on Angular: the 3D view, the run of a player, the data of the server.
  `src/app/state` has what the page knows, and `src/app/parts` has the components.
- The server only allows scripts and styles that come from itself, so components have no styles of their own. Pictures
  may also be inside the styles, because the icons are.

## Props

Each setting of a game has one Markdown file, a prop, in the folder of the feature that it belongs to, such as
`core/trainers/kovaaks/src/movement/props/MaxSpeed.md`:

```markdown
---
label: Run Speed
scenario: character.movement.speed
unit: cm/s
depends on: StrafeSpeedMult, BackSpeedMult
status: read
rules: C-008, C-055
section: Character
---
How fast the character runs.
```

| Field | What it says |
|---|---|
| `label` | what the editor of the game calls it, or `–` |
| `scenario` | its place in the neutral scenario (`core/contracts/src/scenario.rs`), or `none`. `character` and `bot` begin a path that is the same for each character or bot. It also decides which settings have an animation (docs/builder.md, "What a setting does") |
| `unit` | its unit in the file, or `–` for a switch, a name or a plain number |
| `depends on` | other settings of the same game that change what it does |
| `status` | `confirmed` in the running game, `read` in its code or files, or `inferred` |
| `rules` | the rules in `docs/porting-followup.md` that are about it |
| `section` | where the editor of the game has it |
| `name` | its name in the files of the game, only if no file can be called that, such as `Invincible?` |

- The text below is for players.
- `#` in a name stands for a number. `MovementProfileWeight#` is about `MovementProfileWeight01` and all others.
- Settings that only differ in a direction, such as `Left Wall Detection Range`, may share one prop. The test has the list
  of them.
- A file never names the other game.
- A new setting that a conversion reads or writes needs a prop. A setting that is only left out does not, because the
  report has the reason. `core/tests/props.rs` checks both, and that all fields are right.

## How it plays

Both versions are read from their files: the conversion from the files that would be installed, and not from what the
converter meant to write. Then the same player goes through the map frame by frame, with the rules of
each game where they differ. Times are real seconds, so a scenario with a slower game also looks slower.

**How long a frame is.** Both games reckon everything once in each of their frames, so some of what they do depends on the frame rate of the computer. Ours has one length of a frame for the player, the
bots, the balls and all timers and delays, as a game has: 1/240 s (`play.beat` in `constants/simulation.json` for Aimbeast, and in `constants/kovaaks.json` for KovaaKs). A picture comes 60 times a second,
after 4 of these frames, and shows everything that has happened in them. The frames of a real computer are uneven, and some rules show that: a fast bot on a path turns around at another place now and then, because KovaaKs only looks each 0.1 s whether it is there (C-051). So in a run of KovaaKs that somebody watches or plays, each frame ends at a random moment that is nearer to its even end than to those of its neighbours, but
for the last one of each picture. The rate stays the same, and the chance comes from the seed (`run_unevenly` in `core/simulation/src/arena.rs`). Whatever measures or compares something has even frames (`Wish::is_uneven`), such as the converter, so that a conversion does not depend on chance. **Limit.** How uneven frames really are depends on the computer, and nobody has measured it here. Runs of Aimbeast still have even frames. A turn of somebody who plays holds for all frames until its end. Where the game does something else at other rates, this page says so. The
search of the converter still has its own models, most of them with frames of 1/60 s, and the one for the times of flights (`flight_times.frame` in `constants/aimbeast.json`) with 1/960 s. Somebody who only watches can ask for another number of frames in each picture (`Wish::frames`), such as 1 for 60 frames per second or 16 for 960, and
both games then reckon everything with that length. The converter uses that to compare them at several frame rates.

What is different:

| | KovaaKs | Aimbeast |
|---|---|---|
| Walls | turn a bot around after they have stopped it (C-039) | turn it around when they are close, with a range for each of the four directions (see below) |
| Floor and ceiling | stop a flying bot, or turn it around if it flies along a slope (C-073) | turn it around when they are close, and stop it 2 cm before them if it does not turn in time. Only its target flies, so nothing else holds that back (C-076) |
| A speed up or down from a launch pad | a flying bot without times of its own brakes | it keeps the speed (C-037, C-052) |
| A distance to the player | outside of it, a bot moves back to it, and its own times go on meanwhile (C-038) | a bot that was outside once moves from one end of it to the other from then on, whatever its times are. It may pause before each turn (C-038) |
| Other bots | push it (C-010, C-045) | do not |
| Recorded movement | goes through all steps in their order. Walls and a distance have no effect meanwhile (C-089) | goes on at a random place after some steps. Walls still count, and once it was outside of its distance, it moves from one end of it to the other instead of its own steps ahead and back |
| A player whom a recording moves (C-094) | goes through all steps in their order | goes on at a random place after 6 steps, and turns away from walls. In both, the own keys for moving do nothing |
| A jetpack | is on while the jump key is held. Keys in turns hold jump, then crouch for as long, each with a pause after it (C-011) | has its own times and chances to start and to stop, and its force grows evenly until it is there in full. It also starts when the floor is closer than its clearance, and stops when the ceiling is (C-010) |

Bots can change their size, and hits count for the size that you see:

- **Growing (Aimbeast).** A bot with `EnableSizeShifting?` goes evenly from its first size to the second one, to the third
  one and back, around its middle. Then it keeps that size, starts anew (`LOOP`) or goes the same way back (`REVERSE`).
  Targets that fly at the player in KovaaKs become such bots (C-044).
- **Crouching.** The body gets lower and keeps its width. On the ground its feet stay where they are, and in the air it
  shrinks around its middle (C-022). It does so at once, because the time that it takes in KovaaKs is not known.

**What a file says for a run (Aimbeast) [read].** The game takes its files as they are, and so does a run here (`Purpose::Play` in `core/trainers/aimbeast/src/file/files.rs`). One place decides each of these:

- **A record that a file lacks** has the first value of the class of the file, because the game makes a new object of that class and then only fills in what the file has (`RamaSave_LoadStaticDataFromFile`). Most of these values are 0, off or empty, but not all: `Fly System` is
  `V1`, and the jetpack has a force of 4000. They are in `constants/aimbeast/firsts/`, and all that is not in there is 0, off or empty. Without a file that it needs, the game does not start the scenario, and nobody can play it here either ("Files that are missing" below).
- **Numbers stay as they are**, also below 0 and with a larger minimum than maximum. So two weights below 0 of a walk or a flight share like two above it, a time of 0 or less begins no timer, a gravity below 0 lets a bot fall up, a distance below 0 leads a leap or a blink backwards, and a range
  of 0 or less turns the look for a floor or a ceiling around (`Get Wall Detection Vectors New` 3116 and 3665). A player with a health below 0 dies of each hit that leaves him at 0 or less. An event can ask for less than no bots, and the next larger number then brings as many new ones into
  the pool as the difference (`Update Bots Number` 858 to 980).
- **Versions** are compared in 32 bits, without any margin.
- **Names** that the game does not know do what the game does then. Nothing moves the target of a flight with a curve of an unknown name or `STEP` (8144 to 8204). A blink is even unless its name is one of the three that the game compares letter by letter (84043). A bot with an unknown
  `MovementProfilesType` gets nothing but its body from its file (`Load Bot Config` 48 to 191), so it stands still without gravity and dies of its first hit. Protection of spawn points with an unknown shape is a ball (`Get Spawns In Disable Range` 0 to 96), but a bot that appears only closes its own point then, unless that lasts for its life (`DisableSpawn` 57 to 170).
- **Some numbers are cut here because the game or its engine cuts them**: the frictions and the braking (0x1429f2e6f, 0x1429f22a3 to 0x1429f22bb), the steepest slope (0x142a0a530), the size of the body that moves (0x142b6a0f0) and the brake of a jetpack, which only
  works above 0 (`Jetpack Braking` 0). A multiple of a size below 0 mirrors the shape, which is as large as with the same one above 0.

**A conversion** takes the same first values for what an existing file lacks, but no numbers below 0, and a small margin for versions. So do the runs on which a conversion depends (`Purpose::Trial`). Until 31 December 2026, it took the values of a new file instead (`constants/aimbeast/presets/`). So a bot without `ForwardWeight` and `BackWeight`
walked to the player in KovaaKs, and an event without `EventIsRandomized_1?` got random numbers. A new file only stands for one that is missing or damaged.

**Files that are missing (Aimbeast) [read].** The game reads all files of a scenario before it starts it (`Load Scenario Data From Custom` and `Load Scenario Data From Folder` in `Aimbeast_Functions_Lib`). If it gets nothing from one that it needs, it says "Invalid scenario files!" and nothing starts (`Main_GI` 87062, 90378 and 91869).
None of these is only a warning. So nobody can play such a scenario here either (`core/trainers/aimbeast/src/play/needs.rs`), and the page says which files they are. Watching it is no game, so its pictures still show it with new files.

- **What is needed**, in the order in which the game looks: the map, the character of the player with its weapon, and with `EnablePossession?` the recording that moves the player. With `Enable Events?`, the weapon of each `SWITCH WEAPON` among the events that count (`Events Amount`) and what they do (`EventTriggeredAmount`), if its name is written exactly
  like that. Then all bots in the list, also those that never appear because of their weight or their number: each one's file, its weapon with `CanShoot?`, and with `EnableBotMovement?` as many of its movement profiles as `MovementProfilesCount` says, rounded, also if it never swaps them. They are recordings if `MovementProfilesType` is `TDS` in any case, and `.lmp` files
  with every other text. The game has ten names for them, so an eleventh one is always missing.
- **What is not needed**: the weapon of a bot that does not shoot, the profiles of one that does not move and those beyond its count, the recording of a player without `EnablePossession?`, and everything that only a missing file would name. If the weapon of a character or a bot is missing, the game does not look at its recording or its profiles any more, so these are not named either.
- **What counts as missing**: no file, also because of an empty name, or one from which the game cannot make an object of the right class (0x1408787c0). For that, it only reads the beginning: the versions, whether there is anything after them, and the name of the class in any case. All other damage lets it start with what it could read. So if AimPort cannot read a file that the
  game would still open, the run is not refused, and the file counts as a new one from the editor as before.
- **In a browser**, only opened files are there, so the page names those that a scenario still needs. It tries again each time that files are opened. A bot or a character that was missing can name more of them then.
- **Names with a folder in them**, such as `more/Bot`. The game writes the name between the folder of its kind and the extension as it is (`Load Scenario Data From Custom` 8724, for example), and its engine opens that path (0x1408756d0, 0x141322530, 0x141323060). So it takes `Trainer/Bots/more/Bot.bot`, and so does a run that somebody plays. Both slashes count,
  and `.` and `..` do what they do in every path. In a browser, where opened files have no folders, `Bot.bot` counts as that file.
- **Scenarios of the workshop** only get files that are right beside them, also with such names (all ten places in `Load Scenario Data From Folder`, which `Load Scenario Data From Custom` 412 to 499 and `Main_GI` 90242 call). So a run of one that names a file of the game's own folders is refused, unless it has a copy of that file. Its copies and its conversions are scenarios of the player, which get their files from the
  folders of the game. A browser does not know where an opened file comes from.
- **Conversions** and the runs on which they depend stay as they are: a missing file is a new one, and the report names it. The page shows both next to each other, as before.
- **Limits.** A name that leads out of the folder of its kind, such as `../Maps/Room`, can lead the game to a file for which AimPort does not look, because a scenario of somebody else must not make it read files elsewhere. It counts as a new one then, and the run is not refused. The page beside a conversion takes files as before, so it shows a new file for a name with a folder in it, and for a scenario of the
  workshop also files from the folders of the game. None of the 418 scenarios of the workshop that were looked at needs any of these. Files with a version of the format below 6 are refused by the game, but not here. No known file has one.

**Limits [not followed].** The weights of the directions of a leap or a blink only count above 0. In the game (`GetDirectionFromMap`), only those of exactly 0 are left out, and those below it count for the sum and for the ranges. A size in a file below 0 counts as 0. The `TimeScale` of a bot below 0 counts as 0, and a scenario without a `TimeScale` is refused, because the limits of the game for that were not found. A bot with an unknown `BotType` is played as before, not like in the game.
A bot with an unknown `MovementProfilesType` falls in the game from its second life on (`Respawn Bot At Location & Initiate` 2005), and keeps what another kind has set before it. Neither happens here. The class of a scenario has ten events of its own for a file without the list `Events`, which are not played.

**The letters of `Fly System` (Aimbeast) [read].** The game compares this name in two ways. Small letters do not matter for `FLY UP/DOWN` (73905), for how a bot looks for a floor and a ceiling (48356, 52103, 53296, and
`Get Wall Detection Vectors New` 2248), at the begin of a life (102184) and for the jetpack (104404, 104634, 104793). They do where a flight chooses its next direction (`UpdateNextMovementUD` 101098, `ForceNextFlyMovement` 74334), and in
`Add Movement Dodge Cooldowns` (523) and `Update Movement Speed` (27). All files that docs/aimbeast-sgo-format.md counts have it in capitals:

- **`v1`** flies the ways of its events, but a floor or a ceiling does not turn it around.
- **`v2 (lmp)`** does not fly in a scenario whose bots all have it. Only its first own direction begins the time line that moves it (50398 and 52072), and it never takes one. The exception is a bot that was another one before, with the flight `V2 (LMP)`: a pause between
  two directions that has begun after its death goes on into the next life (50863), and its end takes the direction and begins the time line (23650 to 24061, 51988 to 52072). An event `FLY UP/DOWN` still gives it a direction: `ON DIRECTION CHANGED (U/D)` hears of that from the second
  time in a life on (24117 to 24214), and it delays the other axes. With `ForceFullMovement?`, only the first one counts until a floor or a ceiling is close (102834, 24061), because its way never ends. `FlyNormalizeMovementSpeed` does nothing. A conversion says that the event moves nothing.
- **Any other name**, such as `DISABLED`, `JETPACK` or one that nobody knows, does nothing for `FLY UP/DOWN` (73905 to 74005): the target gets no way, and `ON DIRECTION CHANGED (U/D)` hears of nothing.

**Flights by own times (Aimbeast).** A bot with `Fly System` = `V2 (LMP)` flies up and down by its own times. The rules for that are in
`constants/aimbeast/flight.json` (docs/logic.md), step by step as in the game **[run in the interpreter]**. `flights.tsv` has 21 flights of the
game's own code with the random numbers of ours, and a test compares them. In short:

- **Choice.** When its time is over, the bot takes down with the chance of its weight, then up, then down again. The next time, it asks for up
  first. If nothing comes of that twice, it rests, or takes one of both with `FlyForcedUD?` or close to a surface. With
  `FlyAvoidRepeatingDodgeDirections`, it takes the other direction or rests. The time is random between the two ends for its direction.
- **Surfaces.** In each frame, the game looks up from the top of the body and down from its lowest point, as far as the ranges say. When something is
  closer, the bot chooses again at once, and a direction towards that becomes the other one. The new time only begins when nothing is close any more.
  Until then, the bot can choose again in every frame. So how it leaves a surface depends on the frame rate.
  `FlyIgnoreWallDetection` keeps the direction and the time.
- **What flies.** Only the target of the bot, which is what everybody sees and hits. The body that bumps into walls stays at its height and moves
  below or above it. So on its way to the side, nothing solid holds the target back, and it can get into a slope, a step or a round ceiling.
- **Limit.** A surface within a range also stops the middle of the body 2 cm before the place where the body would touch it, whatever its direction and its speed
  are. One that is further away than the range at one look and passed at the next one does not. If the body is in a surface already, because a slope came
  to it, the limit moves it out by 2 cm in each frame (C-076). Until 2026-12-27, the pictures only did that 60 times a second.
- **A height of -1** **[read]**. The game notes -1 for the height at which a floor or a ceiling stops the bot if it has seen none (53268, 54398). So one that would stop the middle of the body at a height of exactly -1 does not stop it (`Resolve Next Fly Location` 130 and 164),
  but still turns the bot around (53188, 54318).
- **Speed.** With `FlySpeedScaledAccelerationDeceleration`, the speed changes by the accelerations and decelerations in cm/s². Without it, a share from -1 to 1
  of the full speed changes by 2/1000 of them in a second. Random speeds are drawn at a change of the direction, and with `ON TIMER` also when the bot
  goes on in the same one. With any other text than `ON SWAP` and `ON TIMER`, in these letters, only a flight that an event asks for draws them (`Update Current Fly Up / Down Speed` 7688 and 7705, 1031) **[read]**.
- **Pauses.** With `FlyPauseSwap`, the bot rests for a random time before each change, except for one after a rest.

**Walks by movement profiles (Aimbeast).** Where a bot goes to its sides, and ahead and back, is in `constants/aimbeast/walk.json` (docs/logic.md), step by
step as in the game **[run in the interpreter]**. `walks.json` has 48 walks of the game's own code with the random numbers of ours, 1,168 changes of
direction in all, and a test compares them. In short:

- **Choice.** Both pairs of directions have their own times and choose like a flight does. Left and right are drawn by their own two weights, ahead and back by
  the sum of all four. After an end of its time, a bot can pause before it goes on (`LR Swap Pause …`, `FB Swap Pause …`).
- **Walls.** In each frame, the bot looks for a wall in the four directions, each as far as its range says. It does not turn to a side that is closed. If it goes
  to one, it takes the other one 0.05 s later, or at once if the share is exactly 1. Below the share `Wall Detection Horizontal Force Swap Threshold` of the range, it does so again every 0.1 s.
- **Distance.** A bot that keeps its distance to the player only looks for walls on its sides. Outside of its distance, it goes ahead or back until it is
  at the other end.
- **Changes of the profile** come at the times of the game, not at those that a conversion gets. With `FinishDodgeBeforeSwap?`, the bot first ends the time of its
  direction, and with `ChooseOppositeDirectionOnSwap…` it then takes the opposite one.
- **In each frame**, these rules see the body where it is at that moment. At 60 frames per second, bots of the game that keep a distance stay at the far end more often (docs/porting-followup.md, C-038).
- **Limits.** The game rounds each time up to its next frame, which depends on the frame rate. A bot keeps its counters for the choice over its lives, like in the game. Recorded movement has rules of its own
  (C-089), and the search of the converter still uses its own simpler rule for walls (C-039).

**How bots of Aimbeast follow their directions** **[read]** (`AB_M_BOT`, `core/simulation/src/zones/gait.rs`):

- A bot walks to a place 125 cm beside it, which it chooses first after 0.15 s and then after three of its frames, each as long as `TimeScale` makes it
  (0x142a37da1). A timer only ends once the clock is beyond its end (0x143079108), so with even frames and a `TimeScale` of 1, it is every fourth frame of the game
  at 60, 120, 144, 240, 360 and 960 frames per second, and not the third one. Until then, it goes on to the old place. In a
  pause, that place is where the bot was, so it brakes and goes back to it. In the air, it only takes a new direction with `ForceMaxAirAcceleration?`.
- **A new place counts two or three frames later** **[read]**. The controller copies the place at the begin of a frame (`AB_Bot_Controller` 264). Its behavior tree asks for a way there after the movement
  (`MoveToWithTime` 194), and the path follower gives its input from the next frame on, also after the movement, so only the movement after that goes there. Both belong to a later group than the movement
  (0x142b519b5, 0x142b7539d). The path follower comes first of the two (0x1433d1d60, 0x14337c1e0): the tree begins with an interval of 0.0001 s (0x143379eb0) and
  stays in the list of those with an interval, although it has none later, and that list comes after all others (0x1430736c0, 0x14307c2f0). `MoveToLocation` gives no input itself (0x143371fc0).
- **The frame in which a bot appears** **[read]** (`Actor::arise`, `Carried::steps`). Bots appear by timers. Two groups of steps still come after these, and whatever the timers switch on is among them (0x142d60503, 0x142d60613,
  0x142d60644, 0x1430762bb, 0x14306a100). So this still happens in the same frame:
  - The behavior tree takes its first step and asks for a way (`Possess`, 0x14337a7a0). The controller has copied the place in the begin of the frame, so it is the one to which the same bot wanted to go when it died, or 0, 0, 0
    for a bot that has never lived. The 2nd and the 3rd movement of a life lead there.
  - The bot itself takes a step (`SetActorTickEnabled` 5489 and 5509, 0x142a4a280): it looks around once more, and its delays already lose that frame.
  - Nothing steps twice in a frame (0x143073d6b). A death switches off the steps of the bot at once, but the tree only does that with its next step (0x14337b740, 0x14337c1e0). So a bot that comes back in the frame of its death gets
    neither of both, and one that a timer has killed in the frame before does not get the step of its tree.
- **Where a new bot looks** **[read]**. It appears with the turn of its spawn point, and looks for walls like that. From the next frame on, its controller turns it at the begin of each one, to what counts
  most of all that it looks at (0x14337df40): what its tree has named (2, 0x143371610), or else a point 5 m behind the end of its way (1, 0x1433bfa70, 0x1433d3030). With neither, it stays as it is.
  Those 5 m are along the way in space, which goes from its feet up to the height of its middle, where the place is (0x1433d03da to 0x1433d04a3, 0x14433fc28 and 0x142b3e170 for the feet), so they are less on the level.
  - It also stays as it is if no angle would change by more than 0.001° (0x14337e33b to 0x14337e364). Its angle up is compared too, although the controller never turns the bot up: with the angle from its eyes, 64 cm above its middle, to the middle of the player (0x142e96710), or
    with 0 for a point. So a bot that leans or that does not have the player at the height of its eyes always turns.
  The first look already goes from its size in this life (5477 and 5498 before 6358), and to where the player is then.
  - Only the second step of the tree names something (`SetTargetFocus`). In the very first life of a bot, it has already asked for a way to 0, 0, 0 then, so the bot looks there for one frame, 5 m beyond that.
  - That is the player (1232), or for a bot with `LockRotationOnSpawn?` the place where its marker ahead is at that moment (744 to 816). Without a player, the tree names nothing new (716). It names it in every other step, because the service leaves with the end of the sequence and
    comes back with the next begin of that.
  - Neither a death nor a new life makes the controller forget it (0x143374160, 0x143373b20). So a bot that has lived before is first turned to what its last life has left: the player, or the old place ahead, also if only one of both lives was locked.
  - A bot with `LockRotationOnSpawn?` looks at walls like that too, and is only turned back to its spawn point at the end of its own step (`ReceiveTick` 2458 to 2460), before its delays and timers.
- **The tree only asks in every other frame** **[read]**. Its only task ends at once, and a frame of the tree does one step (0x143375790): the task, or the end of the sequence, after which it begins
  anew (0x143376050, 0x143379eb0). It begins with the task in the first frame of a life, because `Possess` starts it again (0x143379c00).
- The input leads from the feet of the bot to the place, without the part up (0x1433b4120, 0x142a05b90 with `bUseAccelerationForPaths` in the template). A falling bot does not notice that it is there
  (0x1433d3cb0, 0x1429f4660).
- Once a bot is within 4 cm of its place on the level, it gets no input any more **[read]** (0x1433c1a00, 0x1433d064f). In a pause, that place is where it was when it last chose, so the faster the frames, the
  less it brakes by going back, and the more by its friction alone: below 0.6 m/s at 60 frames per second, below 2.4 m/s at 240, as here, and below 9.6 m/s at 960.
- **The order of a frame** (0x142d5faf0, `ReceiveTick` 59577, 0x143078ec0, `core/simulation/src/zones/actor.rs`): the time lines that already run (crouch, size, flight up and down,
  force of the jetpack), the movement of the body with the last push of the jetpack, what it touches, the look up, down, left, right, back and ahead (`ReceiveTick` 2454), the jetpack (2455),
  the highest speed of a fall (2456), the way to its place, blinks and other delays, and last all timers, the one that ended first before the others. A time line that begins on the way still runs in the same frame.
- **From where a bot looks** **[read]** (`Get Wall Detection Vectors New` 8487 to 8582, `Check Ceiling Clearance` 7866, 8124, `core/simulation/src/zones/marks.rs`). Each look begins at the
  edge of the part of the body that is there, so it follows every change of the size at once. The look up and the room for a jump begin at the top of the head, if the bot shows one. In files before
  version 1.9, a look is a multiple of the size of that part instead of the range from the settings, so it gets longer with the body too. What is between the middle of the target and that edge is no wall, no floor
  and no ceiling, also for `V1` (2875 and 3424), for a jump and for a jetpack, and a look that begins inside of a block leaves it freely.
  The bot looks up and down anew in each frame (`ReceiveTick` 59604, `CheckWallDistance` 76265 to 76417, 52204 and 53397), also if it only flies up and down. So a plate is the floor of a target as soon as the whole target is above it.
- **The room for jumps and jetpacks** **[read]** (`Check Ceiling Clearance` 94 to 466, `Check Floor Clearance` 75 to 403). The bot looks for it anew each time that it wants to jump, and with a jetpack in each frame, so a ceiling counts from its edge on. A bot
  that leans looks up and down along its body. The player's body counts as well.
- **Boxes** **[read]** (7396, 7411). `BoxWidth` leads ahead and back, and `BoxLength` to the sides. Their looks begin there, and the capsule with which a box moves is as wide as its `BoxWidth`. Shots
  and explosions meet the box with both sides, turned like the bot (`core/simulation/src/session/shapes.rs`), and the page shows it like that (see "How the page shows bots").
- **Numbers of 32 bits** **[read]**. The game reckons with these alone, and rounds after each step, so the simulation does that too, in the order of the Blueprints. It changes what a bot or the player does here:
  - *Rules.* All files of rules of Aimbeast say `is_single` ([logic.md](logic.md)). A wall at 60 of 300 is not below a share of 0.2 (68703). The chance of a direction ahead or back is its part of both sums together, `(ahead + back) + (left + right)` (7034 and 7107, 71372). A step of a flight
    that is too small for its height gets lost, which ends its acceleration (`Resolve Next Fly Location` 418 to 470). After a pause too close to a floor, a flight looks again after three times a frame (4443), which are four frames at most rates (0x1408416d0).
  - *What follows something* (`FInterpTo`, 0x141294680, and `FInterpTo_Constant`, 0x141294620): the brake of a fast fall, that of a jetpack, the size of a bot and the speed of a flight. The game goes the last bit of the way at once, below a square of 1e-8 (0x143bbe774), and here the fall and the size do that too (`core/physics/src/easing.rs`).
  - *The time of a blink* is a sum of frames, and it ends with the one that gets there (0x142a1cbd2 to 0x142a1cbf3). So one of 1 s takes 61 frames at 60 per second. The place on its way has 32 bits as well (0x142a1cce8 to 0x142a1cd2e).
  - *Health.* 100 health and 0.2 for each hit are 501 hits, and 150 and 1.2 are 126 (`AB_M_BOT` 59499, `AB_C_Trainer` 64573). A step of the health comes whenever it is not the whole one, and leads to nothing below 0 or above that (62293 to 62438).
  - *The way to the player* (67489 to 67609), *the highest speed of the player* (`AB_C_Trainer` 52698), *the way back of the recoil* (28307) and *what goes by* `STEP` (0x142d32697).
  - **Limits.** A jetpack and a flight go the last bit of their way like the rest of it. Not rounded like that are places and speeds of bodies outside of their movement, how the recoil adds up (the game has 32 bits at each step there, 27374 to 28661, 40082 to 41123 and 77950 to 78517 in `AB_C_Trainer`, but in other units, in which the view turns by 2.5 degrees for each 1), how random numbers are drawn between two others, and the second half of a blink with `EASE IN OUT`, which can differ in its last digit (0x142a1cc52). A container is where it wants to be once
    it is within 0.00001 of its whole way (0x142d4532a), but here it goes the rest too.
- **The first directions of a life** never delay each other, also with `EnableMovement/FlyDodgeCooldown`, and neither does a direction that its first look around leads to at once (`InitLMP` 73614). The bot only counts as alive after both **[read]** (5495, 5544, 7963).
  The same look finds a floor and a ceiling (52103, 53296). So a bot that flies by `V2 (LMP)` already goes up or down as it appears if one of them is too close (48294, 102038), but that does not begin its time, which its first step does. A new
  movement profile looks around in the same way at once, up and down too (3063, 73614).
- **A pause between two directions** counts as one until everything is done that came of its end **[read]** (0x142a180e0, 0x14306d5e0). So an axis that joins at that moment does not choose again.
- **Events of a new direction** come first for the sides, with all that they do, and then for ahead and back **[read]** (7889 to 7905).
- **What goes on over the lives of the same bot** **[read]** (`Disable Bot` 5605, `Respawn Bot At Location & Initiate` 5472 to 5549, `core/simulation/src/zones/carried.rs`):
  - With `SwapMovementProfiles?`, a later life of the same kind of bot swaps its profile also if it has only one (5516). It takes that anew each time, after `SwapProfileTime` or the time of its
    first profile. The first life does not, because only that looks how many there are (6189).
  - The count of its jumps in the air (`Jumps`, 3466) is only 0 again once a row of them is complete.
  - A target that flies by `V1` turns around by its last way, also if that was in another life (`NextFlyDistance`, 3114). Until an event has let it fly in this life, a floor or a ceiling that is too close
    only begins a way that moves nothing (`EnableFly?`, 5785, 3124 and 3132).
  - A shot that pushes a dead bot leads its next life too. Whichever of the two came last counts, because both only set the same speed (0x1429fd730). What pushed the bot before it died and has not moved it yet is lost
    (`Disable Bot` 516, 0x1429f5960), and so is all of this if the dead bot goes away once more.
  - **A death ends all delays and all timers of the bot** **[read]** (636). `ClearLatentActions` is a function of the game itself (0x140b710a0): it takes the delays of the bot out of their list (0x142d5a7e0), and then clears each timer whose function belongs to the
    bot (0x143071250, 0x143071500). These are all that `AB_M_BOT` sets: its place, directions, pauses, flight, stops, crouches, jumps, jetpack, blinks, leaps, events, weapon, health and swap of profiles. The timers of the spawner, of spawn points, of
    containers and of `T_HUD` belong to others and go on. Time lines are parts of the bot with a step of their own, and are stopped one by one (647 to 1031). The way to its place and the behavior tree belong to the controller, which leaves the bot (1468).
    So each life begins all of it anew (`InitializeBot` 72674, `InitLMP` 73548), and a bot without a movement of its own that follows one with a movement does not move.
  - **The death comes in the middle of what has led to it.** As soon as an event asks for the end of the bot, the game ends all of that, and then goes on where the event came from: a bot whose `ON JUMP` has killed it at the last of several jumps still jumps then (86571 to 86215), which pushes its next life, and the
    0.2 s after a touch only begin after it (28830). If it dies while it moves, such as by `ON LANDED` or `ON COLLISION`, it takes no step of its own in that frame any more (505).
  - Every run and picture of Aimbeast has the spawner of the game (`AI_Spawner_Manager`), so all of this holds for all of them. Only tests of the simulation play bots without it. There, nothing uses a dead bot again, and of what is left of it only its directions, stops, jumps and jetpack go on.
  - **What begins after that goes on while the bot is dead**, and into the next life if that does not begin it anew. All of it runs by the same rules and in the same heap as in a living bot, but nothing of its own step does: it does not look around. That is only what comes later in the same chain of calls, or from an event for the death:
    a timer of an event that has itself ended the life (95747); the time until the next jump, if `ON JUMP` has done it (85944 to 25084), and the 1 s after the last of several jumps (86571 to 86398); all directions and the timers for stops, crouches and jumps, if a new
    direction in the moment of a swap of profiles has done it (96980, 73548); the new directions after a blink, if `ON BLINK` has done it (13381); a `FREEZE` (27348) or a `SWITCH DIRECTION` (99895) by `ON DESTROY`; and what delays do that were over in the frame of
    the death, but come after it in the list. If the first blink or leap was such a delay, the timers for these begin, and the dead bot goes on blinking and leaping (19103, 86829, 87131). A leap pushes its next life (15117), and the time until the next one goes on into that, but a new
    life ends a blink (103875). After each of these it chooses the place to which it would walk again and again (13721, 65598), and an event for a new direction ahead or back still comes by that. A swap of profiles that goes on after the death takes the next profile each time and begins its directions, stops, crouches and jumps (97047). The dead bot does not hear any more that it has jumped, landed, blinked, leapt, touched something or turned to a side
    (`Unbind All Events Bindings`). Such a direction takes another one at its end, also while the bot is dead, and leads a bot without a movement of its own in its next life (2655, 2999). Only how it chooses then is what
    its new file says (7962 to 8021).
  - **The delays of a walk go on into the next life** **[read]**. These are the 0.05 s before and after it turns away from a wall (6681 to 6957 and 68103 to 69881), and those after a `SWITCH DIRECTION` (47127, 47348, 47493 and 48189).
    A new life only opens what they lock (`Reset Bot Variables` 1092 and 1176) and takes no delay away. So its first turn of the same kind locks that again, but its own `Delay` does nothing while the old one waits (0x142a14cf0), and the end of the old one opens it.
    The old one goes on losing frame after frame, so it ends as if there was no new life (`Legs::keep`, `Memory::pass`). Nothing but the 0.05 s is different then: a new life with an event by `ON DESTROY` can turn again a few frames earlier.
  - **The time of a direction that began after the death goes on too** **[read]**. The first choice of the new life takes its place, but a pause of the same axis that goes on lets no choice come (54738, 55989, 57652 and 59012). Then the old time goes on beside the pause, and the bot chooses once more at its end.
- **Equal ends.** All timers of the world are in one heap, and what is set in a frame before its timers run comes into that in the order in which it was set (0x143071620, 0x143078ec0). So with
  the same end, the place in the heap decides. A timer that is set while the timers run comes into the heap after them, and one that comes again and again goes back into it at once (0x1430793ad, 0x1430794a9 to 0x1430796c3).
  `core/simulation/src/stage/alarms.rs` has that heap for a whole run: the recording that leads the player, the counting of moves, containers, events, the spawner, the look at the clock, spawn points, the weapon of the player, and of each
  bot its weapon, its health, its events and all timers of its own movement, in the order of `InitializeBot` (72674) for a new one: events, jetpack, place, ahead and back, sides, stop, crouch, jump, several jumps. A timer that comes several
  times in one frame does so in a row, before the next one (0x143079265). Its directions, their pauses, its flight and its place come in the order in which it has really set them in that frame (`core/simulation/src/zones/actor/order.rs`): with
  `EnableMovement/FlyDodgeCooldown`, a new direction to the side sets its own timer first (55289) and then that for ahead and back (55314), and after a blink, the place comes last (13721). **Limit:** all others come after these, in the order above.
- **Delays of a bot.** Those that are over in the same frame all leave the list of the bot first, and then do what they have waited for in the order of their places there. The place that became free last is the next one to be filled
  (0x142d60a50, `core/simulation/src/zones/agenda.rs`). The next life of a bot goes on with the same list, so a delay that still waits keeps its place before all that this life begins **[read]**. The engine only throws the list away if nothing waits in it as the world
  ends its delays, before the timers of the frame (0x142d57a77 to 0x142d57a86). Then the places are filled from the first one on again. All of them are in that list: the pause between two shots of a burst (341), a new magazine (4052), the events of a spawn, which come after a delay of 0 s (89248), the flight, `LifeTime`
  (62699), blinks and leaps, the lists of recorded movement, the walk, the time in which an event does not answer to a touch again (28830), the time after a hit (48044), and the one until the player is as fast as before (96705). So a bot whose
  `LifeTime` ends in the frame of a shot still shoots if that delay has the place before.
  - **Each one gets its place as it begins** **[read]** (0x142a14cf0, 0x142d4b740), so all delays of the program are numbered in the order in which they begin (`core/logic/src/beats.rs`). A new life begins its first ones in the order of
    `InitializeBot` (72750 to 73101). A turn away from a wall first chooses the new direction, with all that this leads to on the other axes and by events, and only then begins the time after which it can turn again (6667, then 6681).
  - **Every new bot begins the delays of its first blink and of its first leap** **[read]** (72840 to 72941 and 73000 to 73101), also with `EnableBlink?` and `EnableLeap?` off. Only at their end it looks whether these are on (86628 to 86695 and 86930 to 86997). So both take
    their places in the list for `BlinkInterval` and `LeapInterval`, and free them after that.
  - **The way of a blink is in the same list** **[read]** (`MoveComponentTo` 85257, 0x142a19e50, 0x142a1cbc0). It moves the bot as the frame passes for all delays, and what comes at its end waits for its place among those that are over: `ON BLINK` and the direction after it (13370).
- **Bursts over a death [read]** (`AB_M_BOT` 80 to 341, 29592 to 29668). A bot counts the shots of a burst over all its lives, and a new life only lets it pull the trigger again (`Reset Shooting` 103926), so it does not begin that count anew.
  A bot that dies after 2 of 5 shots only shoots the other 3 in the first burst of its next life. If the pause between two shots is over in the frame in which something else has just ended its life, the burst goes on while the bot is dead, without
  shots (326), and its pauses go on into the next life. That one shoots then whenever such a pause is over, whatever weapon it has.
- **Delays that a death has ended** stay in their list until the next actor ends its delays (0x142d572c0). Nobody does that any more after the timers of a frame have begun. So if a timer ends a life, such as that of an automatic weapon, and another one lets the same bot
  appear again in the same frame, a delay does not begin in the new life that the old one was still waiting for: `Delay` finds the old one and does nothing (0x142a14d55), and then that is taken away **[read]**. Such a life has no end by `LifeTime`, or its target does not begin to fly.
- **Health and lifetime.** The steps of `HealthRegen` (62466) are timers, and have their place among those of the spawner and the events. `LifeTime` (62689) is a delay, so it ends a life before all
  timers of the same frame.
- A `Delay` of a Blueprint takes the length of each frame from what is left of it, in numbers with 24 bits (0x1408416d0), so it is often one frame longer than it should be: 0.05 s are 13 frames at 240 per
  second and 49 at 960. Ours counts the same way (`delay` in docs/logic.md). It has the time of the world, whatever `TimeScale` the bot has (0x142a4d170), and one that begins in `ReceiveTick` already
  loses the frame in which it begins.
- What pushes a bot up only takes it off the ground when it moves again, so in the same frame it can still take a new direction as if it stood. Until then, its speed stays as it is: each
  `LaunchCharacter` counts from that and takes the place of the one before it (0x142b413a0, 0x1429fd730), and what limits a fall or a flight does not change a push that waits. The movement first
  jumps, if something wanted that, then goes along with what carries the bot, and then takes the last push instead of its whole speed (0x142b33b90, 0x1429ffac8, 0x1429fc800). So a jump in the same
  frame as a push is used up for nothing. Two jumps in one frame are one, and one in the frame after another does not count.
- With `EnableMovement/FlyDodgeCooldown`, a new direction of one kind delays the others that would come soon, or brings them forward. That happens at once, first for the other
  level axis and then for up and down, and each direction that comes earlier by it does the same again (`Add Movement Dodge Cooldowns` 7959). Such a chain ends **[read]** (340 to 508
  and 930 to 1098) once more is left of the time on the other level axis than the delay that is drawn, once nothing runs there, as with a time of 0, and at a pause between two directions. Without `EnableJoinDirectionsBelowCooldown`, a new direction only makes the time of the others longer, so there is no chain. A bot
  without a movement of its own never sets a new time (65415, 72568), so there it matters what is left of the old one. If none of that can happen any more on both level axes, the chain never ends, and the game closes with a full stack **[inferred]**.
  - A direction up or down that an event gives the flight (`FLY UP/DOWN` with `V2 (LMP)`) does this last, too: first all events answer to it with all that comes of them, and only then does it delay the level axes **[read]** (`Force Fly Up/Down V2` 102834, 24214 and 24190).
    If several events answer to the same thing, such as a hit, the next one of them only comes after all of that. **Limit.** An event that still waits for a direction up or down, and that a new one lets come first, comes once here and twice in the game.
  - **Only ours.** The chain goes on as in the game, however long it is. At its 2nd, 4th, 8th direction and so on, `Legs::can_end` (`core/simulation/src/zones/legs.rs`) looks whether it can still end: it plays the rules of the game (`cool_sides`, `cool_ends`) on a copy of each level axis with the shortest delay, and with the lowest and the highest number for
    each draw. If neither axis can end the chain, no direction of that moment leads to another one any more. In the game, such a run would be over.
- After a blink with `OverrideMovementDirToBlinkDir?`, a bot goes on in the direction of the blink at once, also with a recorded movement, and nothing is left of a pause between two
  directions (13370, 106082). With a cooldown that joins directions, the one to the side can begin a new pause ahead and back at once. The direction of the blink ahead or back does not wait for that, but it does not end that either: once that pause is over,
  the bot takes the direction that it has noted for then **[read]** (13549 to 13698, 104224, 106058).
- A bot with a recorded movement turns away from walls, too (`AdjustMovementTDS` 79399). In each frame, only the first of these counts: a wall to the left, to the right, back, and ahead, or the ends of its
  distance instead of the last two. It then goes the opposite way until its next step, also if the step does not lead to that side at all. Each of its lists has one delay that nothing ends, so a new movement
  profile draws another place at once, but the step there ends when the last one would have ended. With `FinishDodgeBeforeSwap?`, it goes on at the same place in the new recording. The step after that is in the same list as the last one, also if the player does not choose the list in
  the new recording. If the new recording has nothing at that place of that list, the recording ends there until something else draws a place **[read]** (`LoadMovementProfile` 217 to 2053, 20578 to 21258).
- A chance is met if the random number from 0 to 1 is not above it, and one of 0 never is (`RandomBoolWithWeight`, 0x142d40860). If a drawn number is on the border of two weights, the
  later one counts (`GetDirectionFromMap` 7031, `InRange_FloatFloat` 0x142d3d1a0).
- `constants/aimbeast/tries.json` has the looping timers for stops, for crouching and for several jumps in the air. A recorded movement tries to stop, crouch and
  jump every 0.2 s. It crouches with the factors of the last movement profile that the same bot had, which are 0 at first.
- Recorded movement can have a list for each direction of the keys of the player. If the player stands still when the bot draws the next part, the recording ends. While the game has no player any more, the bot takes the usual list **[read]** (79690).
  With opposite keys, the right one and the one ahead count, and two or four of them are like none **[read]** (`CheckIfIdle` in `AB_C_Trainer`).
- With `SizeShiftingType` = `Health Based`, the size follows the health, and a bot without any has the smallest size. With `Session Time`, it follows the share of the
  time limit that is left, which is all of it without a limit, and more than that after enough `TIME BONUS`. Every type with another name is a sequence. A change
  that takes 0 s never ends, so the size stays what it is at its start (`Divide_FloatFloat` of the game returns 0 there).
- Bodies with random sizes get them anew in each life, and balls, boxes and people also whenever their size changes. The head of a capsule gets one size as a life begins, and another one with the first change of its size, which then stays
  **[read]** (`LoadBotModel` 293, 2488 and 6957, `Update Bot Size By Multiplier` 1152). Shots and looks go by that. The pictures of the app show the mean one. The body that moves gets the height
  and the width of what the player sees at each of these changes, around its middle **[read]** (`Update Bot Size By Multiplier` 1999, 3372, 3580 and 3788). It is never lower than it
  is wide. Nothing moves it at that moment, also if it is in a wall or a floor then. Its next movement gets it out, like everybody who begins one in something **[read]**
  (`SetCapsuleSize` 0x142b6a0e0, 0x142a05dd0, 0x142b944e0).
- Its sizes, the way down to a crouch, a flight of `V1` or `V2 (LMP)` and the force of a jetpack are time lines (`core/simulation/src/zones/reels.rs`). A time line ends in the
  first frame that is beyond its end, and the rest of that frame is lost, so a sequence of sizes takes longer than the sum of its times. One that is
  switched on in a frame already runs for that whole frame, unless it has run in it before **[read]** (0x143079cb0, 0x143073010, 0x142d5faf0, 0x143073d30). The timers of a frame come after both
  **[read]** (0x143078ec0 at 0x142d60503, and 0x143067f67 and 0x142b7539d for their groups). The time lines that already run come before the movement of the
  same frame **[read]**: the movement waits for the controller (0x142bf2720), and what waits comes after all else of its group (0x143073d30, 0x14306bca0, 0x1411e1ac0). So with `FlyNormalizeMovementSpeed`, what a flight takes of the
  speed counts in the movement of the same frame (78569), and what `ON DIRECTION CHANGED (U/D)` does at the end of a way of the target does too. If the way ends in it on which an event has sent the target, the next direction comes first, with its own speed,
  and only then does the bot get what is left for the level (23972, then 78559).
- **What a time line does as it begins** **[read]** (`PlayFromStart` 0x143073010, `ReverseFromEnd` 0x143075cc0, 0x143077300 at 0x143077b5b to 0x143077bbf). Both put it to its begin or to its end and send its update at once, inside of the step that begins it, before anything after that is
  done. It still runs in the same frame after that, as above. `SetPlaybackPosition` itself is in none of the Blueprints, and `Play` and `Reverse` (the crouches, the aim of a gun) send nothing by themselves. `SetNewTime` (0x1430772c0) sends one too, which is how a death puts the speed of a crouching bot back (`Disable Bot` 1431). What that first update does, for each time line that something begins:
  - **`FlyUp/Down_TL`** (`AB_M_BOT` 77934, 77967): the target goes a whole step, although no time has passed. So a flight by `V2 (LMP)` goes two steps in the frame in which it begins, in every life, and stays ahead by that. The first one still has the speed from before `ON SWAP` or `ON TIMER` draws a new one
    (23691 before 23753, 50922 before 50936), and what it leaves of the speed on the level counts at once (78569, 50422). A way of an event can end with it (78554): within a turn, the choice that follows only changes which direction the bot tries first (50524), and else it is a real one. If the bot begins to
    fly because its look up or down finds something too close, its looks to the sides still begin where the target was, because the game has found the begin of all six before (76265). That can also be in the frame in which the bot appears, whose last group runs the time line too.
    **Limit.** If a pause of the last life ends close to a floor or a ceiling, and an event has given the new life a way that is over with the first step, the choice after that comes with the second step of the same frame.
  - **`Health_Based_Size_Shifting_TL`** (58112, 58265): the size goes towards its goal by a frame of 0.05 s. With all of its health, a bot already has the size for that, so only a whole health of 0 shows it. A whole health below 0 is a share of 1 of itself.
  - **`Session_Time_Size_Shifting_TL`** (51095, 51810): nothing, because the bot has just got the size for the time (98352).
  - **`Start_Size_TL`, `Mid_Size_TL`, `End_Size_TL`** (98236, 95699, 85418, and back 97376, 87606, 85385): the bot gets the size of that end of the change at once.
  - **`Fly_TL_Linear`** (8769, 76007), **`AddRecoil_TL`** and **`ResetRecoil_TL`** (`AB_C_Trainer` 41151, 25574), **`TransformTranslation_TL`** (`Container` 74, 6452): nothing, because all curves begin at 0. Only the power 0 is 1 everywhere: with an `EASE` curve and an exponent of 0, the target, the view or
    the container is there at once, also if the way itself never goes on. A power below 0 has no number at the begin, and nothing moves here then before the time line runs.
  - **`Fly_TL_Smooth_1`, `Fly_TL_Smooth_2`** (8570, 8371): nothing, because their curves begin at 0.
  - **`Jetpack_Acceleration_TL`** (5042, 51015): the force is 0 at once, as it is here for one that grows.
  - **`Aimpunch_TL`** (`AB_C_Trainer` 28849, 28769): it turns the view by 0.
  - Only shown or heard: `Hit Body Color Anim`, `Hit Head Color Anim` (24471, 24698), `Fire_Anim` (21968), `Reload_TL` (68338, only the bar), `AbilityCooldown` (59913, only its bar and its text), `Mentronome_TL` (31401), `TL_Walk`, `TL_Breathing`, and `Blink_TL` of launch pads.
- The first step of a size that follows the health takes 0.05 s for the frame (`Reset Bot Variables` 5800), like the update at its begin, but only if the bot has read its settings anew: else its own step in the frame of its spawn comes first (5509 before 5553) and tells the
  real length. All time lines of a size take their first step in that frame. A bot that comes back has the size that it died with until its
  sizes change it.
- On its way down or up, which takes 0.05 s, a crouching bot gets its speed anew in each frame. So `SPEED UP/DOWN` or `FREEZE` within that time is lost, and one after
  it takes the speed of the crouch away **[read]** (`CrouchTL__UpdateFunc` 102305). In the same way, a size that changes on the way loses against the height of the middle
  part, which is that of the begin of the way times the crouch.
- Bots and the player move with the movement component of the engine **[read]** (docs/game-functions.md): they sweep their capsule, slide along walls, step up, look for floors at edges, and
  go on in the same frame when they land or lose their floor (`core/physics/src/ground.rs`, `core/simulation/src/zones/feet.rs`). The body of a bot whose target flies does the same below
  it, with its own `GravityScale`, `AirControl` and acceleration (`AB_M_BOT` 15639 to 16080). A bot touches something (`ON COLLISION`) if the side of that leads up by less than 0.5
  (`Event1ComponentHit` 98702). The same event only answers to a touch again after a delay of 0.2 s, which is 49 frames at 240 per second and 13 at 60 (28830).
- Bots with `EnableBotCollisions?` stop each other and the player, and the player stops them **[read]**. The others move through everybody (`LoadBotModel` 10292 to 10346, and the template of
  the capsule in `AB_C_Trainer`, which blocks all that it does not name).
  The switch counts one file late **[read]**: `LoadBotModel` asks it before `Load Bot Config` reads it from the new file (`Respawn Bot At Location & Initiate` 850 and 1114, `Load Bot Config` 997), and a life with the same file reads
  neither (1442). A bot begins with the switch off. So the first file of a bot never counts, and with a single kind of bot, nobody ever stops anybody, unless a try to let a bot appear fails after its first life: the next one reads the same file again (2669). With several kinds, the switch of the file
  that the same bot had before counts. A run that begins again goes on with the switches that the bots have then.
  The engine tells both about each touch, and turns the side round for the one that did not move (0x142b7f570, 0x142a349b0). So a bot also answers with `ON COLLISION` when
  another bot or the player runs into it, at that moment.
- Nobody stands on another one **[read]** (0x142b47870, 0x142b31c80, 0x142e90c30). Who lands on somebody jumps off at once. It gets 0.85 of its highest speed in a random direction
  that leads up by 0.5 for each 1 to the side, and its level speed is cut to these 0.85. Its speed up becomes half of `JumpVelocity`, and it takes the speed of the other one with it
  (0x1429fd420, 0x1429faff0, 0x1429fbd20, 0x1429fefff, 0x1429fb4f0). If the other one turns, that adds the speed with which their body turns at the lower end of the one who jumps off
  (0x142b3dd50, `bImpartBaseAngularVelocity` from 0x1429ef800). The physics finds it out at the end of each frame, from how far the capsule turned in it (0x142eead50, and 0x18011a880 in `PhysX3_x64`),
  so what counts is the turn of the frame before. The capsule of a character turns with the view of its controller (0x142e935b0, 0x142b2c3de). If the other one has no speed itself, the one counts that the physics
  found for its capsule in the frame before, for example because a container carried it (0x142b3dfe0, 0x142e97570). Who comes onto somebody while it walks loses its floor, and its frame ends with that: the jump
  off counts from the next one on (0x142a02b90 to 0x142a03453, 0x1429fef88). Before all that, it still lands, with all that a landing does. But its jumps only begin anew once it walks (0x142b42620, 0x142b46040).
- A bot hears about a landing (`ON LANDED`) in the middle of its movement **[read]** (0x142a04a46, `AB_M_BOT` 96764 and 100801). It does not walk yet at that moment, so `JUMP` does nothing then, and only `JUMP (IN AIR)` throws it up. A new speed of its walk counts for the rest of
  the same frame already. A launch waits for the next movement, and has the level speed of this moment.
- Whoever has no acceleration brakes as if they held no key **[read]** (0x1429f3161).
- A body begins its life walking if a floor carries it where it is, and falling otherwise **[read]** (0x142c023d0, 0x142b46490, 0x142a09240). If that is somebody, it jumps off at
  once. A bot that comes back into the body with which it walked when it died goes on walking also without a floor (`RefreshCharacterMovementComponent` 1640 in `AB_M_BOT`
  `Respawn Bot At Location & Initiate`, 0x140b719c0). It loses that in its first frame, before it falls for the rest of it. That is also so in the first life of a bot if a floor carried the body that the
  game has made for it at 0, 0, 0, with a radius of 40 cm and a height of 180 cm (`Add Bots To Pool`, `PlacedInWorldOrSpawned` in `AB_M_BOT`). A bot appears exactly at its place, also if that is partly in something (0x140b71040, 0x142a497a0), and its first movement gets it out.
- In a map without a spawn point for the player, they start 100 cm above its middle and look along the x axis, and the bots play as always **[read]** (`Main_GI` 66161 to 66677). No death brings them back there (see "Deaths of the player by a hit").
- The player appears exactly at a spawn point too. At the begin of a run, they fall from rest, unless a line down from their middle meets something within half of their height and 24 cm more
  **[read]** (`AB_C_Trainer` `ReloadConfig` 145, `Toggle Freeze Character` 217 to 572). After a death, they go on as before: Who fell goes on falling, and can only jump again after a landing. Who walked goes on walking, but has no floor yet, so the first movement leads nowhere before it finds one
  (65973 to 66724, 0x140b71080, 0x1429fdce1). That line only looks for the type `WorldDynamic`, which all blocks have (`BlockAllDynamic` from 0x142bc35dd, `Container` 767). A `Kill_Block` or an `End_Game_Block` is a `Destructible` and does not count for it.
- With `UseFlatBaseForFloorsChecks?`, a bot stands on a flat box with 0.707 of its radius to each side, first turned by 45 degrees and then along the axes, instead of its
  round lower end. So it keeps its height at an edge until the box leaves it **[read]** (0x1429fa870, the bit 2 at +0x389 of the movement component).
- `TimeScale` of a bot changes how fast it walks, falls, flies and how fast its time lines run, but not its timers (`CustomTimeDilation`, `Load Bot Config` 13180)
  **[read]** (0x142a37da1, 0x142e5035f, 0x142e50a73). Its blinks and the delay before a leap go on as usual: they come after its own frame, with the time of
  the frame of the world **[read]** (0x142a4d170, which takes +0x5b0 of the world).
- What a player sees and hits, and the things of a map that notice bodies, follow the size at each moment, also while a bot crouches **[read]**
  (`AB_M_BOT` 4045, 6591 to 6638, 7373 to 7416).
- The body of the player is a wall for the bots when they look for walls to the sides, ahead, back, up and down. A blink also ends in front of the target of another
  bot, which is a capsule here for bots of any shape.
- A launch pad draws its speed and both angles anew for each throw **[read]** (`LaunchPad` 1079). The new speed takes the place of the old one in the next step, and whoever gets it falls from then on
  (0x1429fd730, 0x1429fc800), no matter if they crouch, are stunned or fly. The body of a flying bot falls by its own `GravityScale` then (`AB_M_BOT` 6171). A teleporter leads to its ways out in turn, or to one that chance
  draws by weight, each time. Weights without a way lead nowhere, and a way to the number that the file gives the teleporter itself leads to the one after that (4306 to 4812). Who leaves it has its own speed along the way out, or 25 cm/s with `ResetVelocity`. It closes when somebody gets in and opens 0.1 s after they
  left it, and the way out is closed for 0.1 s **[read]** (`Teleporter` 868–2131). All characters share these turns and closed teleporters. Whoever has no room at the way
  out is moved to the nearest free place or stays where they are **[read]** (`TeleportTo` 0x142a4cd20, `FindTeleportSpot` 0x142d53320), but the teleporters close all the same. The view of the player stays as it is, also with
  `ResetRotation`: the Blueprint only turns it for a character of the class `AB_B_T_C`, and that of a scenario is `AB_C_Trainer_C` (`Teleporter` 1242 to 1309, `Main_GI` L1958) **[read]**. Both delays are those of the engine, which take each
  frame off in 32 bits, and a teleporter has no frame of its own (0x142a405e3): so they end after all have moved and before the timers, and 0.1 s are 24 frames at 240 per second and 7 at 60 **[read]** (0x1408416d0, 0x142d604c9). Pads and teleporters
  notice a body as it leans. A bot keeps its goals and its way of flying **[read]**: the Blueprint says nothing about them. Whoever comes out falls at first, even right above a floor, because the way out throws them like a launch pad
  (0x1429ff230, 0x1429fc800).
- The map notices only the capsule of a bot and that of the player **[read]** (the templates of `AB_M_BOT` and `AB_C_Trainer`). A `Kill_Block`, an `End_Game_Block` and a container notice it
  with their sides, so nothing happens to a body that is wholly inside, and a launch pad with its whole box, because that is a `BoxComponent` **[read]**. Of a mesh, the project takes the triangles for everything (`DefaultShapeComplexity` in
  `DefaultEngine.ini`, 0x1422cd950). A teleporter notices bodies with the mesh of its portal, whose own setting is the same. Its 48 triangles are the six sides of a box
  (`Portal` in `Teleporter`, `TeleporterMesh`) **[read]**.
  Triangles do not notice what comes out of them from within (0x180101720 in PhysX, and only `Image_Block_SM` has two sides).
- What a body crosses within a movement, it notices too, in the order in which it came to it and with the ways on which something carried it **[read]** (0x142b9bcc1, 0x1429ff9cc to 0x142a000dc). After
  that it leaves what it does not touch any more and comes to what is new where it is (0x142b9c5cb, 0x142b9c6bb). If one of these things moves the body, what it touches there comes at once, and then the rest that it
  had crossed (0x142bac3ce). KovaaKs does the same (`core/simulation/src/zones/passing.rs`). The order of things at the same moment is that of their numbers here, first pads and teleporters, then still boxes, then containers **[inferred]**, because
  the order of PhysX there is not read. A bot that is gone notices nothing of the rest. Its way within one step of the movement is a straight line as long as the simulation of its movement notes nothing else.
- **Who asks what a body touches [read].** The one that moves does. The movement of a character only asks if something of it has moved: its place, also if it is back where it was, its size or the direction from its lower to its upper end
  (0x142bac46e to 0x142bac499). A body that something holds where it is has not moved (0x142b8fd81, 0x142bb1d0b), and one that only turns to the side keeps what it touched, because its capsule looks the same (0x142b8fdb1, 0x142b57270, 0x142b9e52c). So whoever stands on a floor asks nothing, in whatever
  direction they look, since the height above the floor only changes if it is not in its range any more. Whoever falls, goes along with a platform or gets another size asks. Each step of a change of the size of a bot asks, also if it is as large as before (0x142b6a12d to 0x142b6a1f5, `SetCapsuleSize` in `Update Bot Size By Multiplier` 1999, 3372, 3580 and
  3788, and 97763). Here that counts from the next movement on, which comes in the same frame.
- The bots of a run lie disabled at 0, 0, 0 until they are needed (`Add Bots To Pool` in `AI_Spawner_Manager` 34 to 38). A bot that appears can be touched again (AB_M_BOT 5478, 0x142a494b0) and is then put at its place (5480, 0x142a497a0 at 0x140b71040), which
  tells it at once what it touches there. So launch pads and teleporters work on it before its first movement. It only hears about `Kill_Block`, `End_Game_Block` and containers from 5495 on, so one that appears in such a box stays until it has left it and comes back **[read]** (2117). When a bot
  dies, it leaves everything (5613, 0x142b9c7d0, 0x142b7a2c0), so a teleporter opens again and the next life is told anew. The game also tells it once what it touches where it lay before (5478), so a pad there throws it into its new life **[read]**. Until then
  it stays where it died, because the movement of a character without a controller does nothing (0x142a0f4e7 to 0x142a0f512, and the setting `bRunPhysicsWithNoController` is off, 0x1429ef853). Not here: a try to appear that fails also touches and leaves what is where it lies.
- Launch pads that the player touches after a death by a box, and at the begin of a run, throw them once more, and all bots that touch the same pad (`LaunchpadFix` in AB_C_Trainer 2390 and 4125, `Force Check Overlap` in `LaunchPad`) **[read]**.
- Nobody lives below −1,048,575 cm **[read]**. That is the lowest height that the engine gives a level (0x1430eb621, `CheckStillInWorld` 0x142a32bd0), and the level `Menu` keeps it. Each movement first asks
  whether the middle of the body is below that, or whether the body leaves the cube of ±1,048,576 cm around the origin (0x142a0f43c, 0x142a32dd1). The game then destroys the character (0x142a37df0,
  0x142e9b680), and no Blueprint listens to that. A bot is gone without a death, but still counts as one that is there (`Spawned Bots` of `AI_Spawner_Manager`), so nobody takes its place, and the
  spawn points that it closed stay closed. The player gets no other body in the same run. Balls that the player has shot still fly on after that and push the bots that they hit, but nobody counts these hits and they take no health, because the engine calls nothing of something that it has
  destroyed (0x14151f13d). For the same reason, no event reaches the score, the clock or the weapon any more, and a bot in an `End_Game_Block` does not end the run (`Execute Event` L989, `AB_M_BOT` L1108 to L1132 and L2131). A player who left the cube to a side is hidden at once and destroyed 0.1 s later (0x142e9b726 to 0x142e9b74c), and until then the bots still
  find it where it was. That time would be longer if the player had an `InitialLifeSpan`, but that would end their life in every run (0x142a312ef), and `AB_C_Trainer` names none **[inferred]**.
  Bots then ask a character that is gone where it is, and the engine answers 0, 0, 0 (0x14151f080, `GetPlayerActor` 7432 in `AB_M_BOT`), so their distances to the player (2739) and their shots (1567)
  go by the middle of the map. Their controller loses its goal (0x14337df40, `SetTargetFocus` 716): while a bot follows its way it looks at a point 5 m behind the end of that (0x1433bfa70, 0x1433d3030), and
  otherwise it stays turned as it is, which is as its spawn point for one that has just appeared, and its view is level **[read]** (0x14337e1e4). The body of the player is no wall any more, and nothing hits it.
- A bot with a recording crouches with `OverrideCrouchHeight` and `OverrideCrouchSpeed` **[read]** (`AB_M_BOT` 102397, 102649). Without them it keeps what the last
  movement profile of the same body said, also if that was another kind of bot, or 0 of its height and speed if there was none, which is the default of the class.
- A recording that moves the player goes on over a death **[read]** (`StartPossession` 52355 in `AB_C_Trainer`), and any file of a recording does that, whatever is in it. Without its file, the keys of the player work
  (48853 to 52330). It runs with the same steps, delays and timers as those of bots (`core/simulation/src/zones/reins.rs` and `takes.rs`):
  - Each step is a `Delay` (1085 to 15674), so it lasts whole frames. An action without a time is a step as well, for the player and for bots. Each missing time is 0, so it ends with the next frame (15468 to 15674). Only the number of times
    decides at which places a part can begin (58753).
  - A timer takes the direction of the step and the turn of the body (`UpdateNextMovementPosition` 53067). It sets itself anew with the length of three frames, which is a bit more than three
    frames in numbers of 32 bits, so it rings in every fourth one. `ReceiveTick` (52947) hands that to the movement, but only after the one of its frame. A step without a direction leads
    away from the middle of the map.
  - Another one looks for walls at the left, at the right and behind the player (`CheckWallDistance` 59988), in every second frame for the same reason. The game asks whether they are nearer
    than 300 cm, but its lines end 125 cm from the middle of the body: at the parts `Left`, `Right` and `Back`, which are 500 cm away from `Movement`, whose size is a quarter of the usual one.
    The targets of bots count like walls, because they block the channel `Camera`. They are capsules here for bots of any shape. A third timer turns the step away from what was there, to the
    right, else to the left, else ahead, in each frame (61992 and 59074). So the player leaves both if there was a wall at a side first and then one behind the player.
  - Every 0.2 s it can jump with the player's own `JumpVelocity` (`JumpChance`, 63160) and stop for a time (`IdleChance`, 62859, with a character file of `GameVersion` 1.9 or later).
  - The player's keys for walking, jumping and crouching do nothing, but the sights change the speed all the same (52533), and leaps and blinks work, straight ahead (18206). `DisablePlayerMovement?`
    does the same to a player without a recording: only the keys are off, so nobody can steer in the air or crouch to shoot straighter (16289 to 16672, 28882 to 29595).
  - A file with more than one time in the list for the left has lists for the directions of a bot, but none of the nine is ever played **[read]**: `UpdateInfo` (41243 to 42742) sets the
    direction to `NONE` in each frame, or to names that the lists do not have, and `UpdateMovementTDS` (54903 to 55536) looks for `None + None`. So the player stands until walls have turned
    both parts of the step (53067 to 53820). The jumps and stops still come.
- A jump gives a bot its speed only if it does not already rise faster **[read]** (`DoJump`, 0x1429f9990 in the program). With `JumpMaxCount` = 0, it never jumps, but
  its events hear `ON JUMP` all the same (`JumpTimerEvent` 104021). The
  room above a bot is measured from the top of its target or of its head (`Check Ceiling Clearance`). The room below it, which only a jetpack minds, is measured on a line down
  from the lower end of its target, and nothing within 10,000 cm is enough room **[read]** (`Check Floor Clearance`). **Limit.** Here, something that is farther away still counts, which only matters to a bot that wants more room than that.
- A bot that comes back is the same one in the game (`Reset Bot Variables`, `core/simulation/src/zones/carried.rs`). It still knows how likely its directions were
  because of walls, which try came first, which profile chance last found and when its jetpack may stop. It begins with its own
  speed, because its death puts the time line of the crouch back to the begin, which sets it (`Disable Bot` 1431).
- A jetpack pushes at the end of a frame, before its timers can start or stop it, and the bot gets that speed when it moves next. So a start counts from the second movement after it on, and with
  `JetpackTimeToFullForce`, its first push already has the force of two frames. The push counts from the speed before `TerminalVelocity` takes some of it, and takes the place of that **[read]**
  (`AB_M_BOT` 104793, 105303, 51015, 8026).
- A jetpack that jumps first starts at the end of the time after that jump only if the last try to start it could jump. It waits anew otherwise. If it is on already, a try with such a jump takes its force away until it starts anew after that time (104725, 54454 to 54523, 5075), or until the next step of its time line while that still runs (51066) **[read]**.
- **Keys held since before the run** do nothing until the player presses them anew **[read]**: the game only hears presses, those for a jump and a crouch do nothing while it holds the player
  (`DisablePlayerMov?`, `AB_C_Trainer` 16304 and 16657), and loading the character ends the crouch and the sights (`UpdateCharacter` 9980 and 12033). The keys for walking count at once.
  A button to shoot that is held since then does nothing either, but for an automatic weapon, which shoots until it is let go (`InpActEvt_Fire` 62342 to 32604). Its
  first shot comes with the begin here. In the game, that depends on when the button was pressed. Other keys that the player presses in the first picture change nothing about that.
- **Values below 0** count as they are **[read]**. With an `AirControl` below 0, the keys push the other way in the air (0x1429fb330 and 0x1429faf70, which only ask whether it is 0). Nobody has a highest
  speed below 0 (0x1429f2e6f), but the speed of the player and a slower one after a hit are multiplied first, so two of them below 0 make one above it (52698). The same goes for a bot, and one whose flight by `V2 (LMP)` takes a part of
  its speed (`Fly Normalize Movement Speed`) takes the square of that, so it is as fast with a speed below 0 (`AB_M_BOT` `Update Movement Speed` 118 and 805). A recoil or its way back with a speed below 0 ends in its first frame,
  while one with a speed of 0 never does (9814 and 9897, 0x143079cb0).
  An acceleration below 0 turns the keys around as well, but there is no speed up to which they push then, so they only bend the way of somebody who walks already (0x1429f7264 to 0x1429f72a8, 0x1429f3165). In the air they do nothing (0x1429fb3c2),
  and who jumps off somebody still does it by the real highest speed. However far an `AirControl` is from 0, nobody gets more than the whole acceleration in the air, in both directions (0x1429fb3c2 to 0x1429fb480).
- Nobody walks on a floor that is steeper than 90°, whatever `MaxWalkableAngle` and `MaxWalkableFloorAngle` say **[read]** (0x142a0a530).
- The player has the same control in the air at each speed. The crouch key changes the highest speed at once, and only the camera goes down. Aiming down
  the sights gives the player `ADSMovSpeed` or `ADSCrouchMovSpeed`.
- With `EnableLeap?`, the player has one leap or blink (`LeapMode`), which comes back `LeapChargeTime` after its use, also over a death. That is a time line
  (`AbilityCooldown` 75085 and 63801), which only ends beyond its length, so 1 s takes 241 frames of 1/240 s and not 240. A leap only works in the
  air. It adds a random speed along the keys, or ahead without any, and gives a random speed up. A leap goes where the keys
  accelerated the player in the last frame, so with only two opposite keys, or without any `MovAcceleration`, it only leads up **[read]** (18206 to 18714). A blink takes 0.05 s along the keys and ends where the body meets
  something of the map or the target of a bot. Who already is in one of them stays there, only with the turn of the blink, because the look for that finds it at once **[read]** (26547, 26956, 0x142b4fa30 with the flags at
  0x142b4fdc0, 0x142b34cd0). The same goes for bots (`AB_M_BOT` 83809). Two keys lead it further than one, because it takes their plain sum **[read]** (0x142e995e0, 0x142e91010). It goes
  ever slower by the square root of its time (0x142a1cc8f), ends with its third frame, because it adds them up in 32 bits (0x142a1cbea), and a death does not end it. It also turns the whole
  body to 0, 0, 0 on that way (27011, 0x142a19fbd and 0x142a1a002). The controller turns it back to the side in each frame (0x142e935b0), but the keys were handled before that, so they lead along the turn of the
  blink for three frames, and a body that its spawn point leans stands upright until its next life. The camera hangs on the body, so a shot of a burst during a blink goes to the side too. `LeapBonusLR` counts with a key to the sides, and `LeapBonusFB` with one
  ahead or back or without any, both without their decimals and at once (19058 to 19745, `T_HUD` 432). Two opposite keys count too **[read]** (20702 to 21683), but they lead nowhere.
- The controller handles the keys before the player moves in a frame, and the leaps before the axes **[read]** (0x142f20220, 0x142f18700, 0x142f20a50, 0x142a27dc0,
  0x142a28200). Only after that, it turns the view and the body (0x142f1873f and then 0x142f18874). The keys lead along the body (29001 to 29684), so they go by its turn at the end of the frame
  before: whoever turns while walking walks one frame behind the view. A teleporter turns the body along the x axis (`Teleporter` 1150), and a new life as its spawn point is (66240), so the keys of one frame lead that way.
  Each of the axes asks whether the player stands still (`AB_C_Trainer` 12915), and the one for walking ahead comes last (0x142a27581, 0x142a282d4). So the
  answer always goes by all four keys of the same frame. So a leap already moves the player in the frame of its key, along the keys of the frame before, and a blink takes its first step after the movement of that
  frame, for all of its time (0x142a4d1fb). The highest speed for the crouch, the sights and the hits is set after the movement, for the next frame
  (`ReceiveTick` 52533 to 52888, 0x142b93610).

**Events of a bot (Aimbeast).** A bot has up to five events, each with what starts it, a chance, a strength and, for a timer, a time.
In the pictures, each of them comes like in the game **[read in the code]**. A conversion can only have the mean of most of them
(C-049, C-065 to C-068), so the bots of both pictures differ there, and the comparison counts that.

- **When.** A timer ends for the first time after a whole interval, and then after a new interval each time, whether the chance
  let the event happen or not. The new interval begins in the frame that notices the end, so timers run late by half a frame of the game
  on average each time. In each frame, the
  body moves first, and an event changes how it moves from the next one on. Other events come when the bot appears, is hit, jumps, lands, leaps, has blinked, touches a wall or a ceiling, or changes between
  left, right and neither, between ahead, back and neither, or between up, down and neither. After an event by such a touch, the next one
  by a touch comes 0.2 s later at the earliest, whether the chance let the first one happen or not. The event of a change comes at once, before the bot moves in its new direction, so a switch
  that answers a change only undoes it, and is no change itself.
- **`JUMP` and `JUMP (IN AIR)`** give the bot a new speed up or down instead of its own. The first one only works on the ground. Without gravity,
  the bot keeps that speed until a floor, a ceiling or the next event. On a floor, it walks. A speed down on the ground takes the bot off it
  for a single frame, so it lands again: that starts each `ON LANDED`, and the timer of its jumps begins anew.
- **`FLY UP/DOWN`** with `Fly System` = `V2 (LMP)` sends the bot on a way up or down that comes before its own times (see below), and
  with `V1` it moves the target of the bot by a way, while its body stays below. The way takes as long as
  `FlyMovementSpeed` needs for it, or the own speed of the bot with `FlyIndipendedSpeed?`, and `FlyInterpType` says how evenly it goes:
  `SMOOTH 1` and `SMOOTH 2`, which also stands for an empty name, begin and end slowly. The 13 others, such as `EASE IN` with `FlyEaseBlendExp` as its power, are
  the curves of the program of the game **[read]** (0x142d32660), and a name that it does not know is `LINEAR`. A way shorter than
  `MinimumDistanceThreshold` is as long as that. With `ForceFullMovement?`, an event does nothing while the target is on its way.
  If the target comes closer to a floor or a ceiling than its range, the game turns the way around, multiplies it by 0.5 to 1.5
  and begins it anew in each frame until the target is out of the range again. So the rest of a flight that begins slowly gets lost
  there. How long that takes depends on the frame rate of the game (0.05 to 0.3 s).
- **`SPEED UP/DOWN`** gives the bot a multiple of its own speed until something else changes that, and `SPEED UP/DOWN (FLY)` does the same
  for its flight by its own times. **`FREEZE`** takes the speed away for a time, and then the bot has its own speed again.
- **`SWITCH DIRECTION (L/R)` and `(F/B)`** let the bot take the opposite direction at once, with a new time for it. With movement
  profiles, a switch away from a direction does nothing within 0.05 s after the last one away from the same direction.

**Leaps and blinks of a bot (Aimbeast) [run in the interpreter]** (`AB_M_BOT.txt` 13370, 13929, 62548, 72835, 83316). They are in
`constants/aimbeast/bursts.json` (docs/logic.md), step by step as in the game. `bursts.json` of the tests has 40 bots of the game's own code
with 309 leaps, blinks and ends of blinks, and a test compares them. In short:

- **When.** A timer ends for the first time after a whole interval, and then after a new one each time, whether the chance let the
  bot leap or blink or not. With `LeapOnHit?` or `BlinkOnHit?`, hits do that instead of the timer, and the blink comes before the
  leap. Nothing begins before the last one of its kind is over.
- **`OverrideActiveBlink?`** **[read]** (85370, 0x142a1a01b to 0x142a1a095). The next blink can come while one still moves the bot. Its way then begins anew from where the bot is, with a new end and a new time, and `ON BLINK` only comes at the end of the last one. If the
  direction that it draws is none, the old way goes on, but the bot takes that direction after it (83631, 13563).
- **Order.** In each frame, the body moves first, and then the bot turns to the player and looks for walls. After that, a blink takes
  it further. Then come the delays that are over, in the order in which they have begun: the end of a blink, a leap that waited gets its speed, and the bot turns away from walls. New leaps and blinks begin last. So a bot that
  leaps while it blinks past the player still leaps to where it faced before.
- **A blink over a death** **[read]**. If a hit lets a bot blink whose event has just ended its life, that blink begins after the death and goes on while the bot is dead. A new life stops it (`Cancel Blink` 103860), but that only means that it moves nothing any more: the next step of the
  delays still ends it, with `ON BLINK` and with its direction (0x142a1a054, 0x142a1d144 to 0x142a1d165). So both come in the first frame of the new life. A blink that begins before that step ends with it too.
- **Where to.** Along the way of the bot, or in one of eight directions by their weights. With the wall detection of its kind, a bot
  turns away from walls that are close to it (see above). Until `GameVersion` 1.5, it then loses the other part of a direction
  between two sides.
- **A leap** begins as a jump. 0.2 s later, the bot gets a new speed instead of its own: a random one along the direction and a
  random one up. The event `ON LEAP` comes then.
- **A blink** moves the body along a line in a time, or with a speed, whatever else moves it. The bot has no keys meanwhile, except
  in the frame in which a hit lets it blink. `BlinkInterpolationType` says whether it begins or ends slowly. It ends 2 cm before
  anything that the body would meet, in less time from `GameVersion` 1.3 on. With a speed of 0, it is there in the next frame, because the game divides by 0 to 0 **[read]** (85156, 0x143192711 to 0x14319279c). Without any way, it leads 2 cm along the first axis of the map, which is where
  the game looks from a place to itself **[read]** (84466, 0x1431961c0, 0x1412984f0, 0x14129c7e0). The event `ON BLINK` comes at its end. With `Override
  Movement Dir To Blink Dir?`, the bot then goes on in that direction.
- **Up and down.** The angle turns the way around the first axis of the map, whatever the direction is, so blinks along that axis
  stay level. Only bots with `Fly System` = `V1` or `V2 (LMP)` look for a ceiling and a floor, and turn their blinks away from these
  from `GameVersion` 1.2 on. What counts is whether the last look of the bot itself found them too close, and nothing looks anew for a blink **[read]** (`Get Blink End Location` 584 and 639, 53240 and 54370).
- **Limits.** The game still pulls the body back to an older place in some frames, which depends on the frame rate. That was seen when its own code ran in the interpreter, and
  why it does so was not read.
- **How close it is [run in the interpreter, 2026-12-27].** Bots of the pictures and of the game's own code got the same random
  numbers, and played 8 s with 960 frames in a second each, which was the length of a frame of bots here then. The table has those that stayed within 20 cm of each other all the time, or within 8 cm for walks.
  The game only looks every third frame where its bot goes, and the pictures look in each one. "Every frame" is the game's code without that delay,
  so it compares the rules, and "every third" is the game as it is.

  | Bots with | Every frame | Every third |
  |---|---|---|
  | events by hits | 56 of 56 | 28 of 28 |
  | events by walls and ceilings | 54 of 56 | 18 of 28 |
  | other events | 56 of 56 | 30 of 30 |
  | leaps | 38 of 38 | 32 of 38 |
  | blinks | 80 of 88 | 14 of 24 |
  | walks and their directions | 39 of 40 | 32 of 40 |

**Jumps of a bot (Aimbeast) [read in the code]** (`AB_M_BOT.txt` 24791–25141, 85732–86070, 96764, 105935). A movement profile with `CanJump?`
has a timer for its jumps. The pictures play it like the game, and only a conversion needs keys for it (C-011, C-023).

- **When.** At the end of the timer, the bot tries to jump with `JumpChance`. That fails if the ceiling is closer to the top of its target (C-010) than
  `MinJumpCeilingClearance`, if the bot is in the air without a jump before, or if it has no jump left of its `JumpMaxCount`. After a
  try that fails, the timer begins anew at once. After a jump, it only does so with the delays of the next frame, by the profile that the bot has then **[read]** (85963, 24791). So if a new profile has begun its own timer in the frame of a jump, that begins once more a frame later, with the time in the air.
- **How long.** From `JumpTimer` to `JumpTimerMax`, which only counts from `GameVersion` 2.1 of the profile on. From 2.2 on, the time after a
  jump is from `InAirJumpTimer` to `InAirJumpTimerMax` until the bot lands, and landing begins the timer anew.
- **Changes of the movement profile** begin the timer anew too, also if the new profile is the same one. So the first try comes after a whole time.
- **`ON JUMP`** comes at the try, while the bot still stands. So an event `JUMP` replaces the speed of a jump from the ground, but not of one
  in the air.

- **Raised targets.** The body of a bot whose target is above the ground (`KeepSpawnHeightFromGround?` or a height without
  `SpawnInAir?`) falls and walks like any other one if it has gravity. Its distance to the player and the bots that it blocks count from the
  body. The walls, the floor and the ceiling that it looks for are those around the target.

Two more rules are the same in both games:

- **Bots block each other (C-074)** if both of them allow it. The one that moves stops at the other one or slides along it,
  and a KovaaKs bot turns around there as it does at a wall. Bots that already overlap let each other out.
- **Steep floors (C-083).** Nobody can stand on a floor that is steeper than the angle of the character. A body slides
  down there, and its keys only work as in the air. A steep part that is not higher than a step does not count.

A body that appears just below a floor, with its head above it, starts on top of that floor in both pictures, as the
converter places it. "patTS Voltaic" and "patCircleSwitch" have such bots and players.

A body whose middle appears inside a block gets out of it by the shortest way, like in the engine of both games
**[inferred]**. If that is up or down, it starts there, and otherwise the walls push it to the side. Until 2026-12-24,
it always went to the side, so the bot of "TSK - VSTP Soft", which appears 8 cm below the top of a platform, jumped 184 cm
to its edge. A body that has neither a speed of its own nor gravity, and that nothing throws, stays inside the block, because the
engine only looks for walls when a body moves. The players of all "VT Floating Heads S5" and "VT DriftTS S5" scenarios float
inside a block like that. Until 2026-12-24, the walls pushed them 10 m to the side in the pictures, and the bots kept their distance
to that place.

**The round lower end of a body.** Both games move characters as capsules, so the round lower end finds the floor, not just the
middle **[inferred]** from the engine. A body stands above a gap that is narrower than itself, a little lower than its edges. It stands
on the edge of a block until its middle is a radius away from that, and gets lower on the way. On a slope, it stands a bit higher
than the floor below its middle. An edge carries it if the floor there is not too steep and at most a step higher than its lower end.
Bots of Aimbeast can have a flat base instead (see above).
Until 2026-12-27, a floor only counted below the middle, so the players of the three "Auto Balanced Strafes" scenarios fell through a gap
of 8 cm in the pictures, and their bots walked up to them. The conversion was not affected.

The rest comes from the neutral scenario that both readers share: directions and their times, distance, speed and
acceleration, jumps, jetpacks, dashes, pushes of a bot by itself, stops, other speeds while it crouches, launch pads,
zones, paths, life times, and where and when the next bot appears.

Chance comes from fixed seeds, so a scenario always plays the same way. Both versions have the same seeds, with one of
its own for each thing that a bot decides: sides, ahead and back, up and down, patterns, and dashes, stops and pushes.
So both begin alike. But the games ask for a different count of numbers, for example at a wall, and then this decision
goes another way for the rest of the life. What should be alike is how the bots move, not where they are at one moment.
The games choose their own seeds, so none of this shows a run exactly as it will happen there.
A draw of Aimbeast can be both 0 and 1. Something with a chance happens if that is above 0 and not below the draw **[read]** (0x142d40860), so a chance of 1 always counts and one of 0 never does.

**Rules of a run (Aimbeast) [read in the code]** (`AI_Spawner_Manager`, `AB_M_BOT`, `AB_C_Trainer`, `T_HUD`). They only count in the app, not in
conversions.

- **Bots appear by a timer** of 0.02 s, which tries once each time. If the spawning system is `INSTANT`, it tries several times, but compares after each try how many there have been
  with how many bots are missing now. So 5 of 10 bots appear at once, then 3 of the other 5 after the next 0.02 s, and so on **[read]** (`AI_Spawner_Manager` 1267 to 1963). A bot
  that goes away lets it try once more: in the same frame if it goes away before the timers of that, and else in the next one (10413, 0x142d604c9, and 0x1411cf81a, because the spawner never ticks). The delay before a bot is waited for one bot after the other.
  Each try first takes a spawn point, also if no bot is left for it, and only then does chance take one of the bots that wait (`Spawn Bot From Pool`).
- **Which bot appears [read]** (`Spawn AI` 214 to 246). The game asks for rounds (`CycleBotProfiles?`) before it asks whether only events choose. With both, the events only choose the first bot. With more weights than bots, some weights are left once a round is over, so no other one begins and `END SESSION` never comes. All bots after
  that have no file (2027 to 2702). `END SESSION` first stops the spawner and the events, and only then asks the player to end the run (2745 to 3001). With `Enable Spawn Bots Threshold?` and a threshold
  below 0, no bot ever appears. Chance takes the first bot whose range has the draw, with both ends of the range. The draw goes from 0 to the sum of all weights, and each range from the end of the last one
  in the list to that plus the weight (`Get Random Weight` 383, 1809 to 1865, 1391). So a weight below 0 lowers the sum, lets the next range begin earlier and has none itself: of 1, −0.5 and 1, the first bot gets 2/3 and the last one 1/3.
  A range that begins like an older one takes the place of that in the list, so a weight of 0 gives the bot the range of the next one. If no range has the draw, the answer stays what it was the last time at that place
  of the Blueprint, which is 0 at first (0x14150d840). Each event that happens begins with 0 again, because `Execute Event` is a function of its own, but all that one event triggers shares the answer (158 to 1117, 4071). `GetRandomWeight` of a container and `GetRandomPortalID` of a teleporter do the same. If there are more weights than bots, it can take a number
  without a bot. As long as no spawn point has been found in the run, no bot comes any more then until an event chooses another number. After that, the game goes on with the last point and takes a bot from the pool without a file
  **[read]** (`GetNextSpawnPoint` 1139 to 1168, `Respawn Bot At Location & Initiate`, `LoadBotModel` 6506 to 6521, `Load Bot Config` 5834): nobody sees that one, it has the body and the health of its last life or none at all, no gravity, and its events do not begin. The body stops
  shots, and a hit can kill it (`Disable Bot` 434, 5455 to 5603). If the last life had no file either, the game begins that life as usual with all settings that the bot still knows, and still nobody sees it (1442 to 2054). One that has never lived
  keeps its place among those that are there and its spawn point until `UPDATE BOT AMOUNT` takes it away. `DESTROY BOTS` spares all of them, because they have no name. A body of a last life
  stands still, unless something has begun after its death (see above). A try to appear that fails takes the file away as well (2658), so the
  next bot of that slot begins without one, with the body that the game had read for the failed try. A bot without a file asks for room like all others (1514 and 2658). It is missing at the end of a run too, so the events for `BOT COUNT` hear of it
  (`Reset Bots Pool` 592, `OnBotDisabled` 10413). It never appears in the air, and closes the spawn point where it has appeared when it goes away, like
  one from before version 1.4 (922, `Disable Spawn` 687). A number without a bot has the group that `BotsGroups` says for it, or 0 behind its end (3296). A body without any size still is one for the engine, 0.0001 cm large (0x142e8e0cb to 0x142e8e0ed), so it keeps its spawn point taken.
  A dead bot that goes away once more, because of its events, loses the delays that its timers have begun meanwhile (636).
- **A scenario without bots or points [read].** With a `BotNumber` of 0, nobody appears until `UPDATE BOT AMOUNT` asks for more (`Spawn AI` 4828 to 4967). Without any spawn point in the map, the game does not even begin the events of the scenario
  (`Start Spawning AI` 6082 to 6116). Containers do begin.
- **Events of a scenario.** What starts one is the begin, a timer, whole seconds that are left (looked at each 0.05 s), a number of kills, each
  kill, a number of bots after one has gone away, or each bullet that misses. Then one chance decides about all that it does: bots are
  destroyed but those of a list, the next bot is another one, or so many bots are there at the same time from now on. The game
  compares the names of a begin and of a timer without the case, and those of the others with it. With `Cycle Bot Profiles Only with
  Events?`, the first bot is chosen at the begin and stays until an event chooses another one. It is the first one of the list with `SpawnInOrderBots?`, and else one by chance. Only the first ten events have
  timers (`Event_Timer_1` 8110 to `Event_Timer_10` 9343). `DESTROY BOTS` takes the bots away in the order in which they appeared.
- **Another weapon.** `SWITCH WEAPON` gives the player another weapon with all that it does to bots. The same weapon again changes nothing
  **[read]** (`AI_Spawner_Manager`, `AB_C_Trainer`). The player keeps it after a death, and only a new run gives the first one back (`T_HUD` 7495
  and 17024). The weapons are only loaded for effects whose name is in capitals, and one with the same name as another one is the same file, so it is
  only loaded once (`Aimbeast_Functions_Lib` 5418 to 6821). The
  other weapon is loaded at once. If the last one was shooting by itself, an automatic one goes on after its own interval, and any other
  one stops. If the button is held without that, an automatic weapon shoots at once if the last shot is long enough ago, and otherwise only
  after the button is pressed again (`Override Weapon` 3245 to 4343). What still flies keeps its way and its push, but the weapon in the
  hand says how much it hurts and how much it slows a bot down (`AB_C_Trainer` 36539 to 36788, `AB_Projectile` 3313).
- **Another weapon in the middle of an event [read].** The event waits while the player gets the weapon, because that is a call like any other (`Execute Event` 1643). So if the weapon shoots at once (`Override Weapon` 4329), that shot comes before all that the event does after that: it can hit bots
  that `DESTROY BOTS` takes away next, and its points, its kill or its miss come first, with all of their own events. If the same event gives the player two weapons, both come, one after the other, and each one fills its magazine. A miss counts before its events happen, and whether there are enough of them is asked after these (33554 to 34185).
  It is like that here for events after hits, kills, misses and seconds, after timers, and after bots that go away in their own step, by a delay or by a timer. **Limits.** If a bot goes away while all move, while it grows or because the player dies, or if the run begins with such an event, all of the event still comes first.
  A shot can bring the very `SWITCH WEAPON` that it comes from again, such as a miss with `ON MISS` that gives the player two weapons in turn. If that always happens, the game never comes to an end, and nothing in its engine limits such calls (0x14151fbc0, 0x14150d840), so it closes **[inferred]**. **Only ours:** from there on, no event
  waits for a weapon any more until all of it is done. So if only chance brings it again, the order after that can differ from the game.
- **Fewer or more bots.** If an event asks for fewer bots than there are places, dead ones leave for good first, those that died last before
  the others. The dead ones close spawn points then too, as if they died once more, around the place where they did (`Update Bots Number` 1178 to 1241).
- **Events that end a life [read]** (`AB_M_BOT`). An event answers to each hit that does not kill, before the next hit comes (59480, 47969). What else has the same trigger is still told if one of them takes the bot away, because the game goes
  through a copy of its list (0x14152cc60, 0x141512490, 0x140873730). So `Unbind All Events Bindings` only counts from the next jump, landing, blink, leap or change of the side on. The same goes for touches, whose list is of another kind, but is told in the same way (0x142a406a0, 0x142a29ca0). An event by a `TIMER` first does what it does and then sets its timer again (95747, 88667). So if that takes the bot away, the timer runs on in the dead bot: each time, the bot goes away once more, with all of its
  events `ON DESTROY`, and then it is one more time among those that wait, so that chance takes it more often. If its next life has another trigger for the event with this number, the old timer goes on there too. `ON DESPAWN` can leave a jump to the next life, but no speed,
  because the death gives the bot its own one back after that. The events `ON DESTROY` come in the order in which the game has bound them, and so does the spawner, which it binds at the end of the first life's begin: those that a place only has since a later life come after
  the spawner has put the bot among those that wait (0x1414e1270, `AI_Spawner_Manager` L172). If one of them does `DESTROY`, or takes the last health with `HEAL`, all of that happens once more before the next one
  comes: spawn points close, the push that waits is lost, all events `ON DESTROY` come again with their chances, and the bot is one more time among those that wait (25643 and 28082, `Disable Bot` 395 to 1510). An event that takes the bot away in each of its deaths never ends, and
  if the chances of several add up to more than 1, only some of such deaths do, although each one alone does not always come. The game has no limit for these calls (0x14151fbc0, 0x14150d840), so it closes in the others **[inferred]**. **Only ours:** here, all deaths end like those that the game gets through. Each such event then comes as often as it does in these
  (`Acts::dies_again`), and one that always comes takes the bot away only once. If the chances add up to 1 or less, nothing is different from the game. `DESTROY BOTS` goes through a copy of its list, so if it happens once more meanwhile because of `BOT COUNT`, the bots that are gone by then go away once more.
- **Misses.** Each bullet of the player that meets no bot is a miss, and `EndGameOnMissCount` of them end the run.
- **Groups.** A bot after the end of the list `BotsGroups` belongs to the group 0, and so does a point after the end of
  `AISpawnPointsGroups`. Both lists are empty if a file does not have them (the classes `Scenario` and `Map`), and nothing fills them, so the group is 0 then too **[read]**.
- **Ways to appear.** `SpawningSystem` is `NORMAL` or `INSTANT`, in any case. With any other text, the game leaves out all that the scenario says about its bots, so none appear and no event happens (`LoadScenarioVariables` 591 to 738) **[read]**.
- **Spawn points close.** Chance chooses one of the open points of the bot's group, all alike, or all points come in turn with
  `SpawnInOrderID?`, and a closed one costs a try. If a group has no open point, the game goes on with the last one that it has found, for whatever bot that was: if it is open and nobody is there, the bot appears at the place that was
  reckoned for that other bot, so also at a point of another group **[read]** (`GetNextSpawnPoint` 164 to 222, whose answer stays in the variable of the caller: 0x14150d89b to 0x14150d8e9, 0x14151fbc0). By `TIME`, a bot closes its point and those around that for a time when it appears,
  and those around itself when it goes away (before version 1.4 of its file those around its point). With
  `SpawnOverlapProtectionRefreshBeforeSpawning?`, all bots that are there close those around themselves before each try instead of when they appear. Dead ones do not. Any other name than the two counts like `TIME`, but with this setting only bots
  that go away close something then (`Spawn AI` 3933 to 4068) **[read]**. By
  `BOT LIFETIME`, the points stay closed as long as the bot lives, and then for the time. A time of 0 never ends. An area closes a
  point if it touches the ball of 10 cm around it. No bot appears within 10 cm of the body of another one or of the player.
  The middle of a human bot counts here instead of its bone `pelvis`, whose place is only in the model. After a try to appear that failed,
  the next life of a bot reads all of its settings again (`AB_M_BOT` `Respawn Bot At Location & Initiate` 2658). Such a try changes nothing about
  its timers and its jumps in the air: only a bot that has found a place begins them anew (1034 to 1100).
- **Destroyed bots in the list of those that wait [read].** An event can make the number of bots smaller while one of them is about to go away, for example an event for the kill that has just ended its life. The game destroys that bot then, but it still goes through the rest of its end and is put into the list of
  those that wait (`AB_M_BOT` 47851 to 47941, `OnBotDisabled` 10413). It counts there like any other one, but nobody comes if chance takes it, because the engine does nothing with a destroyed bot (0x14151f13d, `Spawn AI` 3516). So such tries are wasted. The same goes for a bot of the last run that lives on and leaves the
  world. Nothing else counts them: events by `BOT COUNT` only count those that are there.
- **One body for all lives.** The game never makes a new bot for a place, it hides the old one and uses it again **[read]** (`AB_M_BOT` `Disable
  Bot`). When it dies, all delays end, and it gets its own speed back, because its way down for a crouch goes to its begin (871 and 1431, 0x1430772c0
  and 0x143077b87). So a slow or a stop does not stay for the next life, but the events `ON DESTROY` only come after that (1510): what they do to
  its speed, and a jump, is for the next life. All its timers end as well (636, 0x143071250). So the
  next life begins anew. A crouch or a stop that begins while the bot is dead goes on too **[read]**: a hidden bot has no frame of its own, but
  the world then ends its delays, and asks only whether the bot still exists (0x142d604c9, 0x142d572c0, 0x142d60a50). It does that once in a frame for each bot, so if a dead one had a delay in the frame in which it appears again, its new delays do not lose that frame (0x142d577b1). The next life is slower until its time is over, but
  stands with its whole height until its time line moves again (`LoadBotModel` 6351). That is when it stands up, from the crouched height on, or when the next
  try to crouch succeeds: a new life may go down again (`Reset Crouch` 17481), which sets the crouched height at once if it was already at the
  bottom. If its settings are read again, it also has its own speed until then (`Load Bot Config` 15639).
- **Triggers that stay.** If a place gets another bot, the triggers `ON HIT`, `ON DIRECTION CHANGED (F/B)`, `ON DIRECTION CHANGED (U/D)` and
  `ON DESTROY` of the ones before still count, and do what the event with the same number of the new bot says **[read]** (`AB_M_BOT`). Such a one
  does not let a bot fly that has no flight of its own. A number without an event has a chance of 0.5 and `FLY UP/DOWN` by default, so conversions give it a chance of 0, and `ON DIRECTION CHANGED` gets the last number (`core/trainers/aimbeast/src/common/events/write.rs`).
- **Looks of length 0.** A range of 0 sees nothing, also not what the bot touches: the engine casts no look that is not longer than 1e-8 cm **[read]** (0x142b4e7f0 in Aimbeast, 0x142b0afd0 in KovaaKs).
- **Blocks.** A bot whose body touches a `Kill_Block` goes away without a kill and does what its events say for that. The player
  begins the next life, which is no end of the run for `OnPlayerDeath`, and nothing happens with a character from before version 1.9. An
  `End_Game_Block` ends the run in both cases.
- **Containers.** A container is a block of a map that changes during a run **[read]** (`Container` 126 to 6581). It does the same as the block that it is, also as a `Kill_Block` or an
  `End_Game_Block`. All of them begin with the run. `TIMER` first ends after `EventTimer` and `InitialStartDelay` together (0x142a18936), and then after each `EventTimer`. An end counts by `EventChance`, and not while the
  container moves. `SESSION TIME` and `KILL COUNT` only count once: at the first whole second with more or less time left than `SessionTimeRequired`, but not at 0, and at exactly `KillsRequired` kills.
  `CHANGE TRANSFORM (CYCLE)` leads to the next place by a time line of `TransformsInterpolationSpeed` seconds, with its turn and its size, by the curve of `EaseFunction` (0x142d32660, 0x142d45190). At 0 s it never gets there. In a random order, each
  place comes once before any comes again. After the last one it stays, or begins again with `LOOP`. `HIDE / UNHIDE` draws one of both by their weights, but with a `HideWeight` of 0 it always hides, because
  `GetRandomWeight` keeps both ranges by where they begin. `TOGGLE HIDE` does the other one each time, and `DESTROY` takes it away. A hidden one still stops others without `DisableCollisionsOnHide?`.
  Whoever stands on one goes along with its place and turn, but not with its size, at the begin of their own movement and not before **[read]** (0x142a0ac21, 0x1429fdbd0, 0x142a10260). **It tells nobody whom it touches where it has moved, turned, grown or appeared.** It asks for that with its own simple shapes and leaves out triangles (0x142b9bbd0, 0x142b7ab80, 0x142e8bf3d to 0x142e8bf41), and it has nothing but these, so it finds nobody. The same question
  ends all touches that it had (0x142b9c5cb). So a `Kill_Block` or an `End_Game_Block` that moves through somebody who stands still does nothing, and neither does one that appears around them. Their own next movement tells them, if they touch it then. Each change makes that a new touch: a bot that appears in such a container and
  does not hear about it dies in its first movement after the container has changed. Other blocks and other characters stop them on that way as in any other movement, but not the container itself
  (0x142b99290, 0x142b8f150), and both hear about that touch. Whoever leaves it by a jump, by a push or over its edge takes its speed along, with that by which it turns under the lower end of their body (0x1429fefff, 0x1429fb4f0, 0x142b3dfe0, 0x142b3dd50). That is the speed that the physics has
  found: how far it moved and turned in the frame before, so nothing in the first frame of its way, and still something in the first one after it (0x142ee3070, 0x18011a880 in `PhysX3_x64`). **Limit.** The physics takes the speed of the center of mass, and the project that of the origin of the block. These only differ while a block turns
  whose middle is not its origin. The player looks where they did before (`bIgnoreBaseRotation`). A bot turns along with it (0x142a11280) until its controller turns it to its goal again at the begin of the next frame, so only what it
  decides at the end of the same frame goes by that. Nothing stops a container, and it pushes nobody away: the engine leaves the triangles of a mesh out when a body moves (0x142b53608), and blocks have nothing but these
  **[read]** (0x142ed6eb0 adds the simple shapes unless the setting is `CTF_UseComplexAsSimple`, which the project says and no mesh of a block changes). Containers move in the first group of a frame (0x143067f67, 0x142d60358).
  One that begins to move later in a frame still does so in it, after all others: two more groups come after the timers (0x142d60503, then 0x142d60613 and 0x142d60644) **[read]**. A time line adds up its frames in 32 bits and only ends beyond its end
  (0x143079cb0), so a way of 1 s takes 61 frames, of which the first one is that of its begin. Until then, a timer changes nothing. Spawn points stay where they are, and the ground below them is what is there before launch pads, teleporters and
  containers appear (`AI_Spawn` 53, `Main_GI` 1715 to 1853) **[read]**. The page shows how containers
  move, turn, grow, hide and vanish, while somebody watches and while somebody plays, and only those that stop something there stop shots.
- **Things that somebody touches.** They only do something at the end of the movement of a body, with the place that it has then, and before anybody hears about what the body has hit on its way (0x142bac582 and 0x142bac609 before 0x142bac76d) **[read]** (the scope from 0x142a0aaeb to 0x142a0af98 in the movement, `bEnableScopedMovementUpdates` from
  0x1429ef7fd, and 0x142b900ba in the engine's function that moves a body). After that a bot decides what it does next (`ReceiveTick`).
- **Bots that appear where something is.** `SpawnCollisionHandling` asks at the moment when a bot appears, with all blocks, containers and characters that are there then (`AB_M_BOT` 5479, 0x142d53320, docs/porting-followup.md, C-063). A bot that
  finds no room and must not appear lets the next try draw again. The size of a life is drawn before that (5477, 5498), as a multiple of the size that the last life in the same slot had in the end, and anew for each try. So a large one of random sizes
  finds room less often **[read]**. The game asks at the bare place: 1 cm or whatever `CapsuleHeightMin` says above the ground, or the point itself with `SpawnInAir?`. Half of the height of the body only comes on top of that if the bot does not
  ask, or finds nothing and appears anyway (0x140b70f6e, 0x140b70fc9), or has asked with `DO NOT SPAWN` (0x140b70d15, then 0x140b70dc6). So a bot without `SpawnInAir?` is halfway in the ground when the game asks: with `DO NOT SPAWN` it never appears above any
  ground, and with the other two it is moved out of the ground, and nothing is added after that (0x140b70e09, 0x140b70f06) **[read]**. The ways out of
  all blocks that it touches are added up (0x142d4ee50), and it goes up or down by that, or else to the side, or else both. The bots of the pool have begun to play long before (`Add Bots To Pool` 37), so they only
  try one step to the side and not eight (0x142d53578). Conversions still ask half of its height above that (docs/porting-followup.md, C-063).
- **Bots at the seam of two platforms.** Each platform there can lead a body to the side of the other one, and both ways cancel each other out, so that it would never appear. But the library of shapes rounds with 32 bits, and that often lets it lead the body up instead (0x180080e80). AimPort rounds the same way, with the ground, the turn and the triangles that the game has. By that,
  `Q AIM CLOSE STRAFES THIN` has a bot 82.25 cm above its spawn point at (200, 0, 350) **[confirmed in the running game, 28 December 2026]**, `Q AIM LONG STRAFES THIN` one at (1000, 0, 300) and `CS2 LHS CORRIDOR ANGLEHOLD HS ONLY` one 89.2 cm above (190, 109, 150). Their other points stay empty, and so does the only one of
  `HUMAN HIGHTTK APEX - KG - WCL` **[read]**. An `Invisible_Block` has the mesh of a cube, and so the same triangles.
- **Blocks of the map.** Everything meets the triangles of a mesh, so what is seen is what is solid **[read]** (0x1422cd950). A size below 0 mirrors a block of any shape
  (`Main_GI` 57960 to 58083, 0x142ea2320); only a conversion leaves out those that are not the same shape in a mirror. The meshes of all blocks have convex bodies in their files too,
  but the game leaves these out: `DefaultShapeComplexity` in `DefaultEngine.ini` is `CTF_UseComplexAsSimple`, no mesh of a block has a setting of its own, and then only the triangles are added (0x142ed6eb0, 0x142eb4410) **[read]**.
  They stop only what comes from outside, unless the mesh says `bDoubleSidedGeometry` (0x142eb4de4), which only that of a picture does **[read]**. So a block is hollow: whoever is wholly inside is not pushed out, and rays, balls
  and characters leave it freely. A block that consists of several parts here is one body without any sides between these, as in the game, which only takes the triangles of its mesh. So it stops, carries and pushes somebody once, however many of its parts he touches **[read]** (0x142ed6eb0, 0x180033880). The list `InvisibleWalls` hides its blocks and nothing else (`Main_GI` 1697 to 1702): only an `Invisible_Block`
  lets looks and shots pass, and all others stop them. An `Invisible_Block` in the list `Objects` is not seen either: its material adds
  black to what is behind it (`Invisible_M`). A picture (`Image Planes`) stops everything like a plain block, because neither its template nor its Blueprint says anything else, and it is a plate of 1 × 1 m without a thickness (`Image_Block_SM`) **[read]**.
  A portal is a box of 15 × 100 × 200 cm of which only the sides notice somebody (`TeleporterMesh`) **[read]**. Not the same: the three blocks
  `SM_Terrain_4x4` are boxes of 100 cm here, and a scene with one says so in its list of what nobody plays yet.
- **Uneven blocks.** Each of the three `SM_Terrain_4x4` is a closed mesh of 32,268 triangles: 128 × 128 heights of up to 137.5, 115.7 and 100.5 cm, 400 / 127 cm apart, with two triangles in each cell between four of them, and ten triangles
  for the flat base and the four sides **[read]** (`Terrain_Block_4x4_A` to `_C`). The cells are not all cut along the same diagonal, so the heights alone do not say where the triangles are. The game cooks no field of heights but these triangles
  (0x142ed6eb0), which only stop what comes from outside. `constants/aimbeast/grounds.json` has room for the heights and the cuts of each block. **These lists are empty**, because no meshes of the games belong into this project, and as long
  as they are, the block is the box. With a list, the block stops nobody as a box, and its triangles are in `Customs::grounds`. **Nothing hands these to the physics yet**, so a list must not be filled before that is done. The page still draws the box then, and conversions always use it.
- **Events of bots.** Bots that wait for a hit in our pictures only have the speed 0 in the game, by an event, until another one gives
  it back. So they jump, fly and blink meanwhile. The names of some triggers and effects only count in capitals.
- **Which moment counts [read].** Points of events and bots count at once, each fine with its floor of 0, and so do a bonus, a penalty and the end of the run. A hit counts before it does anything, a kill before its events (`AB_C_Trainer` `Hit` 34222, `AB_M_BOT`
  L1936, `T_HUD` 2202). So a kill that brings time also saves a run in the last frame, before the look at the clock. The age of a killed bot is that at the end of the frame, because the clock of the world goes on at its begin (0x142d5fe8f). Accuracy, critical
  rate, K/D and damage are what the game last copied for the score, once in each frame before its other timers (`UpdateInfo` 41243, `UpdateStats`): so the miss or the death that ends a run is not in them any more. The end by `KillLimit` copies them once more
  (`T_HUD` L7).
- **What still counts at the end [read]** (`EndSession` 8777 to 9348 in `T_HUD`). First the timers for the time and the score stop, and those of the events and of the spawner, and the events of the scenario hear no more about seconds, kills and misses (`Stop AI Spawner`). Then the game puts
  the bots back into their pool, and only after that it reckons the score. So the points of their events `ON DESTROY` still count, and those of the events `BOT COUNT` too, because the game calls these itself (`OnBotDisabled` 7800). Each bot takes itself out of the list while the game goes through it by numbers, so
  only the first, the third, the fifth and so on go away (`Reset Bots Pool` 344 to 1026), without closing any spawn point (`Disable Bot(false, true)`). The rest of that frame still runs, and points that come in it only count if something ends the run once more, because that reckons the
  score anew: each further miss of the same shot does (`AB_C_Trainer` 33928 to 34185), and so do a death of the player, a box, and an event `END MATCH` or `TIME PENALTY`. The last kill of `KillLimit` does too, also if something else has ended the run in that frame:
  its delay comes in the own step of the widget, after the world (506 to 601, 39 and 97, 0x1427c85ef), and copies accuracy, K/D and damage once more before that. Each end also stops the timer of a `FULL AUTO` weapon, whatever has ended the run (9159, `AB_C_Trainer` 33110). A weapon that an event gives the player after that
  in the same frame still shoots at once if the key is held.
- **Ends inside of ends.** An event `ON DESTROY` that does `END MATCH` ends the run once more while the bots go away, and that takes the same bot away again. The game has no limit for that. Its program only registers the one of the engine (`bp.ScriptRecurseLimit`, 0x140690ea0) and never reads it. So if the event always comes, the stack of the
  game gets full, and the game closes **[inferred]**. **Limit.** Here, such a bot goes away only once inside of its own end. If only chance leads to the next end, that goes on as in the game, however often. What is still to be done is in a list (`core/simulation/src/stage/chain.rs`), in the order of the calls of the game, and nothing lies on the stack of the program.
- **Score [read]** (`T_HUD` 2202, 2778, 24298, 46682, 47388 and `AB_C_Trainer` 33554, 34408). Each hit of the body or of the head and each kill
  gives its points times the factor of the bot, rounded to a whole number with halves up (0x1431aa972 to 0x1431aa995). With `DivideByLifetime(ScorePerKill)`, those of a kill
  are divided by the seconds for which the bot has lived. `POINTS BONUS` adds points and `POINTS PENALTY` takes them away, but never below 0. The
  score is the root of the square of the points times both multipliers. `KILLS/DEATHS` is 0 as long as the player has not died, and `TIME
  REMAINING` is the time limit without any bonus, minus the whole seconds that have passed at the last look, which comes each 0.05 s. All of that is reckoned with 32 bits (0x1431a2700, 0x1431a2890, 0x1431ab900), so 100 points times 0.29 are 29, and the
  root of a large score can be just below a whole number. A distance is added to the points after these have 32 bits, but points for moves before that (24298 to 24516). The game
  counts these seconds in each run with or without a time limit, and only not in the editor (`T_HUD` 6489, 8135, 6909, 10886). The page shows the score while you play, as the game does (`GetScore`), and that of the end without its fraction.
- **Around a run [read]** (`T_HUD`). Four things of the game are not here, and none of them changes a score. The countdown before a run
  (3192, 46900) is a setting of the player, and the time, the bots and the points only begin after it. Until then, and after a run, the player has no gravity, no speed and no keys
  (`Toggle Freeze Character` in `AB_C_Trainer`, at 264 of `Start Initial Countdown Timer` and at 6102). Whoever hangs in the air falls from rest once the run begins, and whoever has a floor close below stands on it. The simulation begins at that moment. `RestartSession` (`T_HUD` 7531) does not hold the player, who then goes on walking or falling as at the end of the last run (see "A run that begins again"). `Smart Restart` begins a run
  anew if it falls behind the high score of the player, which the page does not know. The hint `MOVE TO EARN EXTRA POINTS!` (2795) comes after 3 s
  without a key in the systems for moving. The real time that has passed (47527 to 48205, 10006) is only for the curves after a run and for the leaderboard.
- **A run that begins again [read]** (`T_HUD` `RestartSession` 7080 to 8482, `AI_Spawner_Manager` `Start Spawning AI` 5971 to 6663). If you play the same version of an Aimbeast scenario once more, with the same seed and the same changes, and the page has
  not loaded it again meanwhile, the world goes on from where it was at the end, as after `RESTART` in the game. All else begins with a first run, and so does each run of KovaaKs, each conversion and each trial of the converter.
  - **The list of the bots that wait** stays as it is. The end of a run goes through the bots that are there by numbers, while each one that goes away takes itself out of the list. It then puts whoever is at the same number after that into the list of those that wait too
    (`Reset Bots Pool` 344 to 757). So every other bot lives on, moves, shoots and can be killed in the next run, although the spawner does not count it. An odd number leaves an empty place there. A try that finds an empty place brings nobody
    (`Spawn Bot From Pool` 107, `Spawn AI` 3530), and nothing takes these places away but a smaller number of bots. With a single bot, there is one more after each run, so its first try fails more and more often. If chance takes a bot that still lives, that one gets a new life
    without a death. If you kill it before, it is in the list twice.
  - **A bot that still lives and finds no room** for its new life stays where it is and goes on with its old one (`Respawn Bot At Location & Initiate` 1034 to 2691). It has already read the body of the new file, and nothing touches it any more: no shot, no explosion, no
    other body and no thing of the map hits it, and it keeps nobody away from a spawn point. Nothing stops it either. If it walks, it stands still from then on (0x142a02c78 to 0x142a02c9e), and if it falls, it falls through everything until it leaves the world. Its events and timers go on. It is still in the list, so a later
    try can bring it back.
  - **The events of a bot that still lives** stay as they are in its new life, and those of the new file come on top, because only a death takes any away (`Disable Bot` 622). So event 1 can answer to a jump by its old file and to a landing by its new one, and does what the new file says for both. Nothing is there
    twice: the engine only adds what is not in the list yet (0x14152bf10, 0x1414e1270 and 0x140b3e010, for touches 0x1414e12e0 and 0x141510c9b). The timer of an event also goes on, unless the new file gives that event a timer of its own.
  - **The bots** keep their files, their bodies and all that they carry from one life to the next. The number of bots is that of the scenario again, which can destroy some or bring new ones (6000).
  - **Also kept:** the last answers of chance, the next way out of each teleporter and whether it is open, balls in the air, the wait of the weapon after a shot, a burst, a blink of the player and the wait for the next one, pushes that have not moved the player yet, and the try for the bots that have just gone
    away, which comes in the first frame (`OnBotDisabled` 7823).
  - **New:** the clock, the score, all counts, the timers of the events, the first bot of a list or of a round, and the points in turn. All spawn points are open (6374). Containers are back at their first places at once, because nothing stops them on the way (`ResetContainer` 2234, 0x142b53603), and only their last answer of chance stays. The player has the
    first weapon with a full magazine and no recoil, stands at the spawn point with all health and without a speed, and is not slowed down (`TPMainSpawn` 66803 to 67572). The view begins at the spawn point, as with the setting `ResetCameraRestart?`.
  - **When the player has left the world,** the game has nobody to begin with (7393), so the next run is a first one.
- **Points for moving [read]** (`AB_C_Trainer` 39084 to 44410, `T_HUD` 39084 to 44442 and 48556 to 50261, and the timers at 0x142a18700,
  0x143071620 and 0x143078ec0). In each frame, the game adds its time to that of the move. If the player is slower than
  `StrafeMovementSpeedThreshold` times the full speed of now, the move begins anew. The keys say where it leads: of two opposite ones, the
  left one and the one ahead win. It also begins anew if all keys are up, with each key that goes down on the axis of the system,
  and with any change of the keys in `CONDITIONAL (AIMER7)`. The systems look at that again and again, each by its own timer among all others of the run. The timer that adds the time ends after a tenth of each frame
  (43549 to 43643), so a look that comes before that still sees the frame before. A key that begins the move anew adds the time of its frame at once and sets that timer anew, so the timer does not add it again. All of
  these times are sums in 32 bits (`core/simulation/src/stage/strides.rs`). The systems see what `UpdateInfo` has shown last. Its timer takes as long as a frame (42806), and a timer only ends after its time, so with
  frames of the same length it comes twice in every second frame, before the others:
  - `DISTANCE TRAVELED` gives 20 points for each second of moving, whatever the speed, up to `DistanceTraveledLimit`.
  - `MOVEMENT BASED (L/R)` gives `MB_BonusPoints` times the factor of the first range that has not ended, without the fraction, if the move is
    longer than `MB_MinValidTime` and shorter than `MB_ValidTimeLimit`. It only leaves out straight ahead and straight back, and
    `MOVEMENT BASED (F/B)` only takes these two.
  - `CONDITIONAL (AIMER7)` gives `CS_BonusPoints` if the player goes where the setting for the direction of the last bot that was hit says,
    or anywhere with `ANY IS VALID`. The direction of the bot is that of the look before. A dead bot keeps its last one
    until the next life of its place. If the game has destroyed that bot, that counts like one that stands still (`UpdateInfo` 42711, 42742 and 42682).
  - `MOVEMENT PENALTY (L/R)` looks each 0.01 s. It takes `MP_PointsPenalty` away each `MP_PointsPenaltyInterval` while the moves have been too
    short for a time, while a move is too long, or while it has not led just to a side for a time. This never leads below 0.
- **Clock of a run [read]** (`T_HUD` 26349, 27472, 14212). The clock begins before the spawner and the events, so a bonus at the begin counts (6621 to 6663). The first look comes right after these (6822), so an event can hear about the first whole second at the begin. Each look sets its timer of 0.05 s anew, so the next one comes 12 frames later at 240 per second, and 3 at 60. A bonus or a
  penalty also counts between the end of the time and the look that notices it. The clock has a time without a limit too, so a penalty can end such a run, but no look does. A penalty takes no more than the rest. The game rounds that to 32 bits and then to
  0.1 µs (0x143198700, 0x142d37493 to 0x142d374de), and reads the clock in whole milliseconds (0x1413327b0). So a few of these can be left of a rest of some seconds, and then only the next look ends the run (`T_HUD` 27702 to 28171). `TimeCap` compares with its whole number and then leaves its whole seconds without the hours. The share
  of the time that sizes follow is that of the time limit as it is written (`AB_M_BOT` 7910).
- **Who moves when [read]** (0x142bf2720, 0x142b93610, 0x1411e1ac0; that the player comes before the bots is a choice, see docs/known-gaps.md). The movement of a body waits for its controller, and its actor waits for its movement. What has waited goes to the end of the queue. So first all controllers turn, then all bodies move, and only then
  does each actor take its own step: a bot looks around, and its delays end, one bot after the other. The step of the player comes before those of the bots, with the later bullets of a burst, the end of the time after a shot, and the next part of a blink. So these bullets meet
  all bodies where they have moved to, but a bot that blinks is still where its last blink step has left it, and one whose `LifeTime` ends in this frame is still there. A blink of a bot ends before the targets of the others where these are now, and those with `EnableBotCollisions?` stop each other where they have moved to.
  New balls fly after all of that. A bot that dies in between, such as by `ON COLLISION` with `DESTROY` as the player or another bot runs into it, is gone at once: it does not move or take a step any more, comes to no pad or box, and stops nobody who moves after that (`AB_M_BOT` 479, 505 and 1468).
- **The first frame of a run [read]** (`AB_C_Trainer` 38371, `T_HUD` 5652 to 6837). The key that begins a run counts in the step of the controller, so the player already moves in that frame (`Toggle Freeze Character(false)` 6102), while all timers that begin then count from its end (0x143079612). So the player is one frame ahead of
  all bots, events and looks at the clock, and moves in it by the keys that were held as the run began. What is pressed after that counts from the next frame on. A countdown takes that away, but there is none if nobody has set one in the game, and here there is none.
- **Order in a frame [read]** (0x142d5faf0). First comes what has moved, with its own delays, also balls. Then the other delays end, such as the one that lets the spawner try once more after a death. The timers come last, in the order of their ends
  and not of what they belong to: spawn points that open, containers, events of the scenario and of bots, the delay before a bot, and the spawner itself (0x143079103). A timer that is set during a frame begins at its end (0x1430716c8, 0x143079612). The game
  adds up the lengths of its frames, which it keeps with 32 bits like its times. One of 1/60 s or 1/240 s is a bit longer then, so a time of some whole frames is over with the last of them (0x143078f43 to 0x143079108).
  All timers of a bot do that: those of its directions and the pauses between them, the place to which it walks, its jumps, its looping tries, its blinks and leaps, its flight, its jetpack, its events, its weapon, its health and its movement profile (`Clock` and `lasting` in `core/logic/src/beats.rs`, [logic.md](logic.md)).
- **Which look comes first at the end.** Two timers of 0.05 s run together: one counts the seconds that have passed, for `TIME REMAINING`, and the other one ends the run. If the first one comes first, all seconds have passed, and the score is 0. Else one second is left. Both always
  end at the same moment, and then their places in the heap decide (0x143065dc0, 0x1430793f0), which depend on all other timers of the game and on the length of each frame: with the timers of `T_HUD` and the spawner alone, the first one comes first at every rate, with one more timer that a
  bot has, the second one does, and with uneven frames it changes from one run to the next. So there is no right answer for a scenario, and here the first one comes first.
- **End of a run [read]** (`T_HUD` 8777, 12231). The game looks at the time each 0.05 s, in all of its modes alike. At the end, it stops
  its timers and the bots, reckons the score and pauses, so nothing counts after that. The last kill of `KillLimit` ends it by a delay of
  0 s: in the same frame, whatever has killed the bot. After a kill by a click, a burst or anything else before the timers, that comes before these. After a kill by a timer, such as that of an automatic weapon, it comes at the end of the frame, because a widget ends its delays in its own step after the world (L33, 0x1427c85ef, 0x1407eb49b).
- **View after a death.** The player looks along a spawn point that is drawn once more, so it is often another one than that of the
  place.
- **End of the sizes.** After all sizes of a sequence, `SizeShiftEndTrigger` can take the bot away without a kill, hurt the
  player by `SizeShiftEndDamage`, or end the run. That comes with the end of the last time line, before anybody moves in that frame (`AB_M_BOT` 87961, 0x142bf2720, 0x143073d30). The bot is the cause of that damage, so if the player dies of it, its weapon gets
  back what a kill gives (`AB_M_BOT` L3554, `AB_C_Trainer` L2332) **[read]**.
- **Hits of the player [read]** (`AB_C_Trainer` 36539, 12557, 4219 and `AB_Projectile` 3313, 5720). A weapon with `SlowEnemyOnHit?` makes the bot
  slower before the hit takes health away. Each new hit begins the time anew. After all else, a hit adds the speed `GroundKnockback` or
  `AirKnockback` to that of the bot, away from where the shot came from, and lifts it off the ground. For a ray, the one for the ground counts
  if the target of the bot began at most 0.5 cm above it, wherever the bot is now. For a projectile and its explosion, it counts if the
  bot is on the ground, and with `ProjectileScaleKnockbackForce?`, the push gets smaller towards the edge of the explosion. If the hit kills, the
  next bot of that place begins with this speed. Only the last push of a frame counts, and the
  next movement of the bot begins with it (0x142b413a0, 0x1429fd730, 0x1429fc800). A bot that throws itself up does the same with its own speed (`LaunchCharacter` in `AB_M_BOT` 94 of
  `Jump In Air`, and 15117), so the later one of both wins: a leap comes by a delay, and these end before all timers, while several jumps in the air and most events come by a timer, like
  the shots of a held key, and timers end in the order of their time (0x143078ec0). An answer to a hit comes before the push of that hit. Only `Jump()` (62610 and 85930) always loses, because the
  movement handles it before the push (0x1429f8170). Not decided is a leap in the frame of a later bullet of a burst, which is a delay too. The push wins here. A target that has other heights than its spawn point
  begins at the ground if the height that it really got is at most 0.5 cm (`AB_M_BOT` 366 to 3214). With `OnlyHeadshot?`, a
  hit of the body does not count, but still pushes (34222). The page tells the way of each hit for that.
- **Turning.** Bots only turn to the sides **[read]** (0x142e935b0, 0x142b2c250): nothing in `AB_M_BOT` changes that rule of the engine for characters.
- **Bots of the kind HUMAN [read]** (`LoadBotModel` 3439 to 3892, `Update Bot Size By Multiplier` 3636 to 4089). They walk with a capsule of 45 cm in radius and 180 cm in height, times `HumanBodyScale` and all changes of the size, whose lower end is where the feet of the model are. Shots
  meet the model and not this capsule. The capsule keeps its middle while the size changes, so the model goes up or down with its feet. Each change also puts the model back to `HeightFromGround`, where it was at first. So the flight of a bot whose size changes begins anew in each frame.
  Only a way of `V1` puts the model where it wants to have it in each frame (74968, 75348 and 75673). It counts from the place of the feet as the way began (`LastFlyLocation`, 7100), so these stay on it while the size changes, and the middle of the model goes up with the size.
  At the end of the way, the next change of the size puts the model back. For `STEP` and for a curve that the game does not know, no time line begins (8204), so the size puts the model back all the time. **Limits.** The flight comes after the size in each frame here, which the game can decide otherwise
  ("Who comes first in a frame" in known-gaps.md). While a leaning bot turns, its capsule turns around the middle of the model and not the other way around, which is up to 9 cm times the scale.
- **Leaning [read]** (`core/simulation/src/zones/lean.rs`). A spawn point that looks up or down leans its bot by this angle, for its whole life (`GetNextSpawnPoint` 1361 to 1407 in
  `AI_Spawner_Manager`, which leaves out a turn to the side like that of a head, and `AB_M_BOT` 922). The bot turns to the player all the same, so it leans to the player or away from them. Nothing stands
  it up again (0x142a03831 only does that for characters that turn to where they move) but a teleporter, whose way out has no turn at all (`Teleporter` 1150), and with `LockRotationOnSpawn?` that
  only lasts until the end of its own step (59720). So the body looks along the x axis from then on, until its controller turns it at the begin of the next frame. A bot looks for walls in between, so for one frame along the axes of the map and upright, also with `LockRotationOnSpawn?`.
  - **Its body.** The capsule that moves is swept as it leans (0x1429fdcb0, 0x142a0e7e0, 0x142a003c0, 0x142a01850), so walls, others and the things of a map meet it like that. It looks for floors
    as if it stood upright (0x1429fa870 with the turn at 0x144cba5a0), and its lower end is half of its height below its middle for that.
  - **Its target** hangs on the body: the parts, the head, the place where its shots begin, and a target that is raised above the body lean with it. A flight by `V1` leads along the body. A flight by
    `V2 (LMP)` leads straight up on the map, but the game keeps where the target is seen from the body, so it goes around with the next turn (78277).
  - **Its directions.** The places to which it walks are on its own axes (`LoadBotModel` 10510 to 11581), so those ahead and back are nearer and a way between two directions leads more to the side. Its
    speed stays the same, because the engine takes the height out and keeps the length (`RequestPathMove`, 0x142a05b90). A leap ahead or back is shorter by the same part, because only its
    level part counts (14970). A blink ahead or back also leads up or down (`Blink Direction To Vector`).
  - **What it looks for.** Walls ahead and back, floors and ceilings are looked for along its own axes (`Get Wall Detection Vectors New`, `Check Ceiling Clearance` 341). The end of a
    blink is looked for with an upright capsule, because the function for that has no turn (`CapsuleTraceSingle`, 83809).
  - **The player** leans in the same way after each life has begun (`AB_C_Trainer` 66240 and 67387, `Main_GI` 66677), whatever the view does later: with the capsule, and with the eyes, which are on an arm 75 cm
    above its middle. The keys ahead and back lead along the body (29001 and 29202), and the engine only takes their level part and does not make it longer (0x1429f80e0, 0x142a065a0). So with a spawn
    point that looks 20° up or down, the player gets 0.94 of the acceleration and of the highest speed ahead and back (0x1429f7220, 0x1429f3165), and all of them to the sides. A leap without a key
    is shorter by the same part (18416), and so is a blink ahead or back (26106 to 26409). A spawn point can also turn the player to a side, unlike a bot (66194 to 66240). The view then is turned to that
    side too, by the spawn point that decides where the player looks (66679), at most by 89.9° (0x142ee8fa4 and 0x142ee9159, with the limits from 0x142ed1a95). The mouse does not change
    that. The middle of the view stays, but projectiles begin beside another place, and the points of `PREDICTIVE (Multishot)` turn with it.
- **Weapons of bots.** A bot pulls its trigger for the first time as it appears, but no shot comes from that and none is used up, in its first life too **[read]**: the spawner turns each new bot off
  (`AI_Spawner_Manager` 489), and `Is Disabled?` only ends after `Load Bot Config` or `LoadMovementProfile`, in which `InitializeBot` runs `ShootingTimer` (`AB_M_BOT` 326, 1114, 1415, 2701, 2736 and 72750). So the first shot
  comes an interval later. With `BURST`, that first shot counts among those of the burst (80 to 122), so one is missing. Other bots stop their shots like walls do, each with the shape that it shows, turned as it is (`AB_M_BOT` 9259).
  A bot is in cover unless the first thing on a line from there to the middle of the player is the player **[read]** (`IsBotInCover?` 106 to 539). So something behind the near side of the player's body does not matter, also if it reaches into that
  body, and a bot whose shots begin in the player shoots, and hits without a push (0x18002f150 of `PhysX3Common_x64.dll`, `ApplyKnockback` 174). A player whose body is gone counts as cover. A line that begins in a block or in another bot leaves that freely, because of these the
  game takes only the triangles. The shots of a capsule begin at the lowest point of its head, even if nobody sees that,
  and those of a ball or box in its middle (`Get Shooting Start Point`). A hit can make the player slower for a time, which begins anew with each hit of the same bot, and without a time ends in the next frame. The end of the time of any bot makes the player
  as fast as before, even if another one hit later **[read]** (`AB_M_BOT` 96613 and 19069). If the bot dies before that, the player
  stays slow, also in the next life. That time, the one to reload and the pause of a burst are delays of the bot (L64, L160, L3994), so they end right after the bot itself has moved (0x142a4d170), and the later shots of a burst come then: the bots before it in
  the list have moved in this frame, and those after it have not. **Limit.** A human bot does not shoot yet, because the end of its weapon is only in the model.
- **Pushes of the player [read]** (0x142b413a0, 0x1429fd730, 0x1429fc800). A hit by a bot that pushes gives the player the speed of the last move and the push
  on top, and the next move begins with it, off the ground. Only if all of it together is 0, nothing happens (0x1429fc80c). The same goes for bots, and for a throw by a launch pad. Only the last push of a frame counts. A jump of the
  same frame is lost, but a leap of the player takes the place of a push that came before its key. The game handles the jump key first and then the push, so the player has used the jump up all the same (0x1429f819f, 0x142b33b90, 0x1429f9990,
  0x1429ffac8). After a hit that kills, the new life begins with the push alone. A throw by a launch pad in the frame of a death is not lost either: it waits in the movement component, which the new life keeps, and nothing in
  `RespawnAtRandomSpawnPoint` (65973 to 66802) takes it away **[read]**.
- **Deaths of the player by a hit [read]** (`AB_C_Trainer` 64427 to 65064). The next life begins within the hit that kills, at its new place and with all health. So another hit in the
  same frame hurts the new life already, and the player moves on in the next frame. The things of the map at the new place act within the hit as well: what the player touches there comes as they are put there (66240), and
  then each launch pad there throws them, also one that they touched already (`LaunchpadFix` 66788). The push of the hit comes after that and takes the place of the throw, also if it is 0 (`AB_M_BOT` 1799, 2065 and
  `ApplyKnockback` 363). Damage by the end of a size pushes nobody, so there the throw stays. In a map without a spawn point, a death leads nowhere **[read]** (65734 to 65963): it counts, and one by a hit gives all health back (64912),
  but one in a `Kill_Block` does not even do that (65349), and the player just goes on. With `OnPlayerDeath` = `END SESSION`, the run ends within the hit, and there is no next life: the player stays where they are and has all health again (65065 to 65101).
- **Shaken views [read]** (`AB_C_Trainer` 28690, `Aimpunch_TL`). A shot that hits turns the view of the player up for 0.1 s: in each frame by
  `AimPunchBody` or `AimPunchHead` times 0.025°, times the part of this time that is over. So a computer with more frames turns it further, as in the game. A
  later hit begins this anew. Balls never do it. The server turns the view, so such a turn does not count as a move of the mouse, which would take some of the
  way back of the recoil.
- **Balls of bots [read]** (`AB_Projectile` 5928 to 8413, and the program at 0x142cb0b50, 0x142ba9610 and 0x142ba9d00). A bot with a weapon that
  shoots projectiles aims at the player, or with `PredictPlayerLocation?` at where the player is after the time for the straight way. By its
  accuracy, it is up to 5 cm off along each axis, or 50 to 200 cm. The ball leaves on the lower one of the two ways that lead there. If none does,
  there is no ball. `ShootingAngleOffset` is a speed upwards that comes on top. Without gravity, the game loses the height in its small numbers, so the
  ball flies level. Before version 1.9 of the weapon, balls always fall by the gravity of the world. A ball flies through bots, is gone at a wall
  without an explosion, and hurts the player by the damage of the body, slows and pushes. It never shakes the view. A new one flies in
  the frame of its shot already (0x142d5faf0, 0x143076260). One that already flies comes before all characters in a frame: it moves in the same group as they do (0x142b75360, 0x142ba0a30), but
  waits for nothing, while they wait for their controllers (0x142bf2720, 0x143073d30). So it meets them where they stood, and they move with its push in the same frame. The boxes of launch pads and teleporters end its way as well, and a teleporter opens 0.1 s after that, because it does not ask who has left it (`Teleporter` 3858, 0x142a32e60, 0x142b8140f), but invisible blocks,
  kill blocks and the ends of a game do not: that is what their channels and `IgnoredClasses` say. An invisible container does end it, as only `Invisible_Block` is one of these classes (`Container` 1205, `AB_Projectile` 5951). Looks and other
  shots pass it. One that begins in a wall is gone at once, and
  one that begins in the player hurts without a push (0x142a34810, 0x142b78780, 0x142b9fc20). If the player moves into a ball, the game takes the
  ball itself for what was hit: it hurts nobody, and its explosion goes off in the middle of the map. It has no longest time and no
  highest speed, and only ends 1,048,576 cm from the middle of the map (0x142ba8a50, `Menu.umap`). Two things
  differ: the game aims at the bone `spine_03` (`AB_Projectile` 7599 to 7717), which is 44.05 cm above the middle of a player in first person, and looks for the model of the player, while the middle and the body count here (docs/known-gaps.md). Shots that hit at once do go to the middle (`AB_M_BOT` 685 to 735 and 2231).
- **Bots that move into a ball of the player [read]** (`core/simulation/src/session/hands/balls.rs`). Each part of a bot asks with its own simple shapes what it touches as the bot moves, blinks, appears or grows (0x142b9bbd0, 0x142e8be00). `sphere_c`, `box_c` and the four parts of a capsule only have triangles, which that
  leaves out (0x142e8bf3d to 0x142e8bf41), so these bots notice no ball. The next flight of the ball finds them where it begins (0x142b8f901 to 0x142b8f914), and that is a hit as any other (`AB_Projectile` 2677 to 3313): the push leads from the middle of the ball to the nearest place of what it touches, or nowhere if the
  middle is in the bot, and the explosion goes off where the ball is. Sides that look along its way do not count (0x180112500). If the ball only touches such sides, it leaves the bot and flies on. The model of a `HUMAN` has simple shapes (`CTF_UseSimpleAsComplex` in `Char_arena_rigged_Physics_Simple`, 0x142fbc3d0, 0x142fa92b0), so
  this bot does notice the ball. The game then takes the ball itself for what was hit, as with the player: that is a miss, and the explosion goes off in the middle of the map. **Not decided** is which part or bot comes first if the ball touches several as its way begins. The body counts here before the head, and then the first bot of the list.
- **Explosions of the player's balls [read]** (`AB_Projectile` 2494 to 5841, `core/simulation/src/session/blast.rs`). A ball hits one bot, and then its
  explosion looks for others by a ball that moves by nothing, in the direction of +X (0x142b4f190). What is seen of a bot are its triangles,
  because the project of the game says `CTF_UseComplexAsSimple`, and these have only an outside: `sphere_c` and `c_head` are whole balls, `c_top` and `c_bottom_c` half
  ones without a floor, `c_middle_c` is a tube without ends, and `box_c` a box. The library for physics leaves out triangles that look along the direction (0x180112500), so of
  a ball, only the half towards -X counts. The body with which a bot moves is found, too, from all sides, but comes after what is seen (0x142b2b390). So the
  explosion finds a bot whose body it reaches, and one whose target is raised also at its shoes. Only the first find of a bot counts, and it is a hit of the head if
  that is the head. The push goes from the middle of the explosion to the nearest place of what it found (0x180033880), or nowhere if the middle is in it,
  but always to the surface of the body with which the bot moves (0x180038f60). Without anything that stops shots in reach, such as a wall or a bot, nobody
  is hurt (4280). Not decided is which part comes first if the explosion reaches the head and the rest. All have the same time, so they stay in the order in which the library found them, but
  the body with which the bot moves changes places with the last one to get to the end (0x142b2b8d3). The library goes through its tree of all that can move along +X, and of two groups with
  equal middles, it takes the one whose bodies are lower first (0x1800e44a0, 0x1800d2380). So the lower parts of a bot come before its head, unless the body with which it moves was the very
  first. Which groups there are depends on where all were when the library last built the tree, step by step over many frames (0x1800d02d0). The body counts here. The model of a human bot is one part whose head the explosion never tells, and its
  shape is that of the page. The model of the player also stops shots, so one that explodes near nothing but the player goes off in the game.
- **The weapon of the player [read]** (`AB_C_Trainer`, `core/simulation/src/session/hands.rs`). It shoots by itself while the key for shooting
  is held, and what a shot hits is decided at once, before the next one.
  - **Clicks.** `FULL AUTO` shoots one bullet at a click, whatever `BulletsPerShot` says, and then by a timer each 60 / `FireRate` seconds. `SEMI AUTO`
    shoots `BulletsPerShot` bullets, and `BURST` one at the click and the others `BurstInterval` apart, also if the key is let go or the
    weapon reloads. A click before the time of a shot is over does nothing at all, also if the key stays down. After a burst, the next one can
    begin at once. Letting go ends the timer (32604, 33131, 9405 and 37596). The timer counts from the end of the frame of the click (0x143071620 and
    0x143078ec0) and shoots several times in a frame if it has to, unless a shot sets it anew or ends it (0x143079265 to 0x1430792cb).
  - **How time passes.** The pause after a click, the one in a burst and the one before the way back of the recoil are delays. Each frame takes its time off what is left, in numbers of 32 bits, and the
    delay ends when nothing is left (0x1408416d0). So with 60 frames per second, 0.1 s always take 7 frames, because a tiny rest stays after 6, but 24 with 240. The timer compares 64 bits, to which it adds frames of 32
    bits (0x143078f43), and comes each 6 or 24 frames then. `core/logic/src/beats.rs` does both.
  - **Magazine.** Each bullet takes one away. At `AmmoCount`, rounded, it reloads for a random time between `ReloadTime` and `ReloadTimeMax`, and a key that is
    still held shoots again then. Bullets of a burst during that begin it anew. With `RefillAmmoOnHit?` and `RefillAmmoOnKill?`, a hit or a kill
    fills the magazine at once, and otherwise puts back the amounts beside them. Both end the reloading, but then nothing shoots until the next click or the timer
    (67965, 68466, 68525, 78795 and 79500). There is no key for reloading. Each time it begins, that costs `ScorePenaltyPerWeaponReload` points at once, before what the other bullets of the shot give, rounded, but
    never leaves less than 0 (`T_HUD` 48403 and 47388), so a score below 0 becomes 0. Without a penalty, nothing happens to the score. A hit fills the magazine before the last bullet is checked (12308 to 12599, 11461), so a last bullet that
    hits and brings back others does not reload. An explosion does that for each bot that it hits (`AB_Projectile` 5214).
  - **Spread.** The half angle of the cone is `Spread` while standing and `SpreadMoving` at the highest speed that the player has now, with all speeds between
    them in proportion, also up and down. Crouching and the sights multiply that by `SpreadCrouch`, `SpreadADS` or `SpreadADSCrouch`, and 20 of it are a degree
    (5126, 0x140a81540). The first draw turns the bullet around the middle. The second one gives an angle by the arc cosine of an even number from -1 to 1, of which only the rest
    after dividing by the half angle counts, so all distances from the middle are nearly as likely (0x1412a09c0).
  - **Categories.** A click only knows `FULL AUTO`, `SEMI AUTO` and `BURST` letter by letter, but a shot that is under way takes them in any case (22029 to 22137, 32604 to 32982) **[read]**.
  - **Recoil.** After each bullet, the view turns by a strength within 0.2 s / `RecoilSpeed` (its time line has the rate `RecoilSpeed` times 5 in 32 bits, `UpdateCharacter` 9814), along `RecoilInterpolationType`. A bullet before the end of that
    drops the rest. `RANDOM` draws it, first up and then to the side. `PREDICTIVE` and `PREDICTIVE (CSGO)` go from one point of the pattern to the next, and after the
    last one from `RecoilLoopRangeStart` to `RecoilLoopRangeEnd` again and again. The first bullet already leads to the second point. The stance has its own `RecoilScale`
    (4988, 11244, 39926 and 76691). With `ResetRecoil?`, it goes back within 0.2 s / `RecoilResetSpeed`, `RecoilResetDelay` after its end (27181, 76861).
    The mouse takes from the way back what it already pulls down, and any move to the side nearly ends that part of it, and all of it if less than 0.00025° are left (0x1412946a1). Pulling up by more than 1.1 of the way back ends it
    (77859 to 78722). The view turns by 2.5 times the numbers that the game adds up (`InputYawScale` and `InputPitchScale` in `BaseGame.ini`). A new life begins without recoil, and looks along the
    direction of its place at once, wherever the mouse is. What the mouse does after that comes on top (66679 and 66774). A teleporter with `Reset Rotation?` turns the view in the same way
    (`Teleporter` 1551).
  - **`PREDICTIVE (CSGO)`** also shoots off the middle of the view, by what the recoil has turned it so far. On the way back, this gets smaller in each frame by the part
    of the time that is over, so it is gone sooner with more frames, as in the game. **`PREDICTIVE (Multishot)`** does at each shot for every point of the pattern what a
    click does, with each bullet off by the way from the first point, and then turns the view once like `RANDOM`. It can shoot again at once (22507, 5062).
    A pattern without a point at some place, such as before its loop, has a 0 there (0x14317ca39, 0x142d37c59).
  - **Order in a frame.**
    1. The keys, in the order in which they were pressed and let go: each of these gets a number (such as at 0x142a241af), and what they do is sorted by it (0x142a1e340). So the
       sights count for a shot if they came before the click, and the shot goes where the frame before looked. Two clicks in one frame are two clicks (`Turn.strokes`).
    2. The view turns (0x142f18700, 0x142f21840) by the mouse and by what recoil and hits have added since the last time (0x142f202e7), at most to 89.9° up or down (0x142ee8ef0, 0x142ee7260 with
       the limits from 0x142ed1a7c).
    3. The time lines that already run: recoil, its way back, hits of bots, and reloading, at whose end a held key shoots. They come before the movement (0x142bf2720, 0x143073d30). Whether they come
       before or after the keys is not decided: the engine goes through a set of all that runs, place by place (0x1430735f0 and 0x143073960), and which place a time line gets when it is switched on depends
       on what else was switched on and off before. Here they come after them. The balls that already fly do the same.
    4. The movement of the player, and then the delays (0x142a4d170): the later bullets of a burst, and the end of the time after a shot. The body has turned to the side with the view by then
       (0x142e935b0, with the flags from 0x142b2c3de), but the arm that holds the camera follows it up and down only in a later group of the frame (0x142c88813, 0x142cb2840, 0x142d6042a). So these bullets
       leave from the new place, to the side of the new view, and as high as the last picture looked.
    5. The timer (0x142d60503), whose shots come from the new place and view. What has begun meanwhile, such as the recoil of these shots, still runs in the same frame.
  - **Sights.** `FixedHFOVRange?` of a scenario forbids them. They change speed, spread and recoil at once (`IsADSing?`), as crouching does (`isCrouching?`), and the picture within 0.15 s (`ADSin`).
    How far they zoom and how much they slow the mouse are settings of the player in the game (`TargetGameFOV`, `ADSMultiplierMethod`) and not of the scenario, so nothing says that here.
  - **Own models.** A player can also choose in the settings of the game which model he sees for each shape (0x141068790). Shots then hit the bodies of that model, so the same scenario is a bit different for him (C-114). Nothing in the scenario says that, so everybody has the model of the scenario here.
  - **Another weapon by an event** comes with a full magazine and without recoil. A held key goes on with it, at once if the timer did not run (`Override Weapon`).
    A burst that has begun goes on with the new weapon, whatever that is (9405). If the player's own hit or miss starts the event, the weapon changes in the middle of the shot, and all that comes after
    that in the same shot belongs to the new one: the push of a ray, the recoil, the look at the magazine, the other bullets of the shot, the pause and the timer. So the last bullet of a magazine that
    brings another weapon does not reload, and a click with `FULL AUTO` that brings a weapon of another kind lets that one shoot by the timer until the key is let go (32668 to 32775). The events of a kill
    come before the bot goes away (`AB_M_BOT` 47851 to 47941). If the new weapon is `FULL AUTO` and the key is held, it shoots at once, and can kill the same bot once more. That counts as a second kill, and the
    bot goes away twice. The game looks at the kill limit after that, so a second kill can jump over it. An event graph has only one set of variables for all of its calls (the flag 0x8000 at 0x14151fcb6), so the outer
    shot goes on with the numbers of the inner one: its bullet, its place in a pattern, and its ray for the push. If the inner ray has hit a wall, there is no such push, and if it has hit nothing at all, it leads towards the
    middle of the map.
  - **Projectiles.** One begins 11 cm ahead, 22 cm to the right and 23 cm below the camera and flies to what the line from the camera meets (9748), with the movement and the explosion of the balls of bots above
    (`AB_Projectile`). It always falls by its own `ProjectileGravityScale`, also with an old weapon file: the rule for files before version 1.9 is only for bots (180 to 272 and 603 to 772). Without a speed, it
    crawls with 1 cm/s (0x142ba0ade, 0x142bb1569). At a wall or at its end without a bot it counts as a miss, and if it hits, as a hit for each bot. One that begins in a bot hits that at once. The game
    knows no place of such a hit, so the push has no direction, and the explosion is in the middle of the map (0x142b78780, 0x142b9fc20). With `OnlyHeadshot?`, a hit of the body only pushes, and counts as neither
    (34222 to 34398).
  - **Numbers below 0.** The game takes all numbers of a weapon, a character and a recording as the file has them: `RamaSave_LoadStaticDataFromFile` gives them back, and `UpdateCharacter`
    (5232 to 9939), `Override Weapon` (71 to 3204) and `InitPossession` (48973 to 51842) only copy them **[read]**. So a damage below 0 gives health (`AB_M_BOT` 59499, `AB_C_Trainer` 64573),
    `LeapBonusLR` and `LeapBonusFB` can take points away, a leap can go backwards, and a time below 0 is over at once. Playing does the same. A conversion still counts them as 0.
  - **A player without health** (`Health` 0) dies of each damage (64573 to 64680).
  - **Hits without damage** count and give points, make the bot slower and push it, but nothing else: the engine leaves out a damage of 0, so the bot does not notice it (0x142c8b8a8).
  - **Whom a ray meets.** It meets the first wall or bot, each with the shape that it shows, turned as it is. These shapes have only an outside, so a ray that begins in one leaves it without a hit
    (the flags 0x607 at 0x142b4eb28 are without 0x80, which stands for both sides at 0x180112500, and 0x180030350 of `PhysX3Common_x64.dll`). The game shoots at what its last picture shows, and so does the
    server: the page says which moment its picture shows, and the server looks up where the bots and the eyes of the player were then, for up to 30 frames (`core/simulation/src/session/hands/ground.rs`).
  - **A crouch key that is held** when a new life begins goes on, because that does not touch it (65734 to 66802). Only the begin of a run lets it go (`UpdateCharacter` 9980, `Reset Crouched`).
  - The sway of the weapon only moves its model (`UpdateWeaponSway`), and so do its shots, its looks and its presets (`SpawnShootingEffects`, `LoadWeapon`, `Load Config Preset`).
  - **Settings and keys of the player** that the game has and the app does not. No scenario decides them, so nothing is built for them:

    | Setting or key | What it changes | What a scenario says about it |
    |---|---|---|
    | third person, key `SwitchFPSTPS`, `DefaultCameraMode` (31434 to 32603) | moves the camera behind the player by `TPCameraOffsetX`, `TPCameraOffsetY`, `TPCameraOffsetZ` and `TPCameraPivotOffset…`. Rays and projectiles begin at the camera, so they come from there too (5126) | `DisableThirdPerson?` forbids it |
    | `ADSMethod` `SWITCH` (76251) | the sights stay until the key is pressed again | `FixedHFOVRange?` forbids sights |
    | `CrouchMethod` `SWITCH` (16406) | the same for crouching | `DisablePlayerMovement?` and a recording that moves the player forbid crouching |
    | `EnableADS?` | no sights at all | - |
    | `ADSSensMultiplier`, `ADSMultiplierMethod`, `TargetGameFOV` (29846 and 30595) | how much the sights slow the mouse and how far they zoom | - |
    | `SensitivityX`, `SensitivityY`, `InvertMouse?`, `Sens Multiplier` | how far the mouse turns the view. The page has cm/360 instead | - |
    | sensitivity randomizer (`T_HUD` 656, `InitRandomizer`) | multiplies each move of the mouse by a number that changes all the time | - |
    | sticks (70082 to 75084) | turn the view by a curve with `ControllerDeadzone`. They take from the way back of the recoil in another way: pulling down only counts while a shot turns the view, 1.25 of the way back ends it instead of 1.1, and a stick that does not pull up lets that count begin anew | - |

## Playing yourself

The button "Play" on a picture lets you play this version: the original, or the conversion before you install it. It
goes to the full screen and locks the mouse. A click starts the run, Esc ends it, and it also ends with the time limit
of the scenario.

- **Mouse.** The page turns the view by your cm/360 and DPI, without mouse acceleration if the browser can do that. The
  field of view is the horizontal one of a 16:9 screen, as in most games. The page remembers all three. Sights slow the
  mouse down by as much as they make everything larger. In KovaaKs, the key for sights halves its speed with a weapon that
  has none (`ZoomSensMultiplier`, 0.5 unless a player changes it, `steer.idle` in `constants/kovaaks/arms.json`). The page
  has no setting for either. A browser inside
  another program, such as the one of the Claude app, may refuse to lock the mouse. The run starts there too, but the
  view stops turning when the mouse is at the edge of the window. The page says so, and Chrome or Edge has no such
  limit.
- **Bots.** The server plays them frame by frame, by the same rules and the same seed as in the pictures, but they
  follow you instead of a player who touches no key. A hit takes away health, wakes a bot that waits for the first hit,
  and a kill lets the next bot appear after its delay.
- **Auto fire in Aimbeast [read]** (`AB_C_Trainer` 64187 and 79046). The game has this as a setting of the player, `Auto Fire Enabled?`, with a key of its own, and no scenario can turn it on. A `FULL AUTO` weapon with endless bullets then shoots from the begin on, as if the button was held, and the button does nothing. "Playing" has the same as a switch, which is off at first, because
  "Infernal Maze", "Worm The Eater" and "The World's Hardest Scenario" need it (C-118).
- **Weapon.** The server plays it by the rules of the game, with magazine, reloading, bursts, spread, recoil and
  projectiles, and turns the view for that. The score at the top shows the bullets that are left. Walls stop shots, and
  invisible walls for characters do not.
- **Bots that shoot (C-056).** A bot with a gun shoots at you while it sees you: after its delay, then at each interval of its
  weapon. The picture shows a line for each shot. Shots take your health away, which is next to the time, and push you as
  the weapon does.
- **You.** W A S D and Space move you as the character of the scenario moves. C crouches, the left mouse button shoots, the
  right one holds the sights, and R reloads. The number keys take another weapon, X lets it help to aim, and the left Shift key, E, Q and V
  are for the abilities. In Aimbeast, the left Shift key blinks, and there are no keys for reloading, other weapons and more abilities. The
  left Ctrl key does nothing, because it closes the page together with W. Zones hurt, move and throw you, as the
  launch pads in Revolving Tracking do. If you die, you start again at the spawn point.
- **Not played yet.** The page lists what the scenario has and the server leaves out (`Scene.unplayed`), next to the
  settings of the mouse.
- **Blocks that kill or end the run** (`Kill_Block` and `End_Game_Block` of Aimbeast, `Hurt` of KovaaKs, and containers that do that) are only in both pictures with "Invisible walls" too, although Aimbeast shows its own. One of them can stand right in front of the player and colour the whole view, as in PRESSURE AIMING - 2 TARGETS HARD. They work the same without being in the picture.
- **Hidden blocks of Aimbeast [read].** The game hides whatever is in the list `InvisibleWalls` of a map, also a block that is no `Invisible_Block` (`Main_GI` 59088), and a container without `ShowinGame?` (`Container` 2303). Both stop shots and looks, and are only in the picture with "Invisible walls". The glass of KovaaKs (`FullClip`) is always in it, because the game shows that.
- **Launch pads of Aimbeast** are only in the picture with "Invisible walls", unless the map shows one of them (`ShowinGame?`), because nobody sees them in the game.
- **The field of view of Aimbeast.** With `FixedHFOVRange?`, the page keeps yours between `HFOVRangeMin` and `HFOVRangeMax`, as the game does (`AB_C_Trainer` 1538).
- **The camera behind the player in Aimbeast.** The T key puts it there and back, like the key for it in the game (`SwitchFPSTPS`), if the scenario allows it (`DisableThirdPerson?`). It is as far away as the settings of the game allow: 500 cm behind the eyes and 100 cm above them (`Camera_Offset_X_Spin` and `Camera_Pivot_Offset_Z_Spin` in `Settings` **[read]**).
  A green ball shows where you are. If the weapon does no damage, a run begins like that, with the view straight down, because such a scenario is played by walking. No wall holds this camera back, unlike in the game.
- **KovaaKs.** Your keys do the same as in the game, in the order in which you press them, and the view turns by the recoil, hits, landings and sights
  of the scenario. A scenario with the camera behind the character shows it from there, also before your click, with a green ball in place of your own body. The weapon only helps you to aim or shoots by itself if the
  scenario allows cheats, as in a challenge of the game. The details and limits are in C-112.
- **Result.** Kills, accuracy, damage and time, for the last run of each version next to each other, so that you can
  compare how hard they are. For KovaaKs, the accuracy, the damage and the score are written like in the result of the game, and count for all weapons
  together. During a run of KovaaKs, the page shows the clock of the game and the score in a minute, because the game never shows the score itself then
  (C-112).

The server decides what a shot hits, and does it by what you saw. For Aimbeast, the picture is a frame of 1/60 s behind the
server, so that the bots move smoothly between two frames (`Scene.looks_back`). With each question, the page says which keys
are held, where the mouse looks and which moment the picture shows. The answer has the view, the shots, the hits and the bullets that are
left, and the page adds to the view what the mouse has done since the question. Keys of a picture that comes before the
answer wait for the next question, with each press and each release in their order (`Turn.strokes`), so that none is lost.

**Between two pictures.** The games play more frames than the page draws pictures: 240 in a second. Aimbeast shoots before it turns the view in the frame of a
click, and KovaaKs after that (C-112). If a whole picture counted as that frame, a shot in Aimbeast would go where the mouse was up to 17 ms before the click at 60 Hz, and one in KovaaKs where it is up to 17 ms after it. So the page says for each stroke when it was and where the mouse was then (`Stroke.at`), and the server shares that out
(`core/simulation/src/course.rs`):
- The mouse goes evenly from the last picture to the first stroke, from there to the next one, and to the new picture (`Turn.glides`). Each frame gets its part of that way, which
  also decides how far the mouse takes back the recoil.
- A stroke counts in the frame in which it was. A click shoots where the mouse was at the begin of that frame in Aimbeast, and at its end in KovaaKs, so at most 1/240 s away, and
  in Aimbeast at what the player saw then. The keys
  for walking, jumping, crouching, blinking and the sights begin and end in their frame as well.
- The server plays whole pictures of 1/60 s, so it is up to one of them ahead of a page that draws more often or not evenly. Its frames then share evenly what the page has
  told since the ones before. So a stroke can count up to 1/60 s late, but always on its place on the way of the mouse.
- A stroke without `at` counts right after what is before it, so at the picture before if it is the first. `Turn` alone says how long its key is held, then for all frames
  of the turn. Without `Turn.glides` and `at`, the mouse is at its new place from the first frame on.

Limits: a change of the speed of the mouse between two strokes is lost, because the page only tells its place at pictures and strokes.

## Score

The tab "Score" answers two questions about each version: how many points are possible at all, and what a good run gives. It
uses the rules of the scoring that a conversion knows too, so the numbers of the original and the conversion can be compared.

**Highest possible score.** Somebody who never misses, needs no time to aim and always has a target if there is one. That
player is played shot by shot:
- The first shot is at the start, and the next one after the time that the weapon needs, however short it is: the games shoot several
  times in a frame if they have to. A weapon that has to be clicked is
  clicked that fast. An empty magazine is loaded again.
- Each shot hits the bot that needs the fewest shots until it dies, with all bullets and with the full damage.
- Bots that are no targets, such as those that only wait for a time or help the player, are skipped as if they were gone at once.
- A bot that died comes back after the shortest delay. Bots that only come back together wait for the last one.
- The run ends as the scenario says: with the time, the kills, the damage or the lives of the bots. Kills that add time do that here too.
- All shots hit the head, or all hit the body, whichever gives more. With several weapons, the best one is used all the time.

Below the number is what sets the limit: the weapon, the targets, which come back too slowly, or the end of the run by kills or damage.
There is no highest score if a run never ends, or if the weapon is not known.

**What a run gives.** A table with the points of the whole run:
- **Clicking:** by kills a second and by accuracy, if a bot dies within half a second of hits. The rows are 1 to 2.5 kills a second, or
  quarters of the highest rate if that is lower than 2.5.
- **Tracking:** by accuracy alone, if it takes longer or if bots never die. The player shoots all the time then. Hits of the head have their own
  column if they give more.

If accuracy changes nothing, there is one column. Each run without an end is reckoned for one minute. A dash is where a run is not
possible, because the weapon does not shoot that fast, or where it would never end.

With a conversion, the highest scores of both versions are next to each other. If the conversion multiplies all points, a line below them says by how much, and which score of the original is as good as
the highest one of the conversion. The rest is about one of them, which somebody can switch,
unless it is the same for both.

**Worth knowing.** What follows from the rules, such as "A miss costs half a kill", or the accuracy below which a KovaaKs score is
negative. It also names everything that the numbers leave out.

**Limits.** Left out are points for moving, for shots in the air and for direct hits, the loss of damage with distance, explosions
that hit several bots, health that bots gain, and damage and deaths of the player. KovaaKs also has a multiplier for the share of possible kills, which counts as 1.

**Scoring helper.** While somebody edits a copy, the tab also has the settings that decide about the points, and shows whom they
favour. Each change is one of the copy, which "Undo" takes back.
- **Settings.** Points for a kill or for a hit, whichever the copy uses, points lost by a miss, and whether the accuracy multiplies the score. Each game says
  which of its settings these are.
- **Who wins?** Two players who click: a fast one with 2.5 kills a second and 75% accuracy, and a careful one with three fifths of that
  speed and 98%. If the weapon or the bots do not allow 2.5, the fast one has three quarters of the highest rate. The helper says who gets more points, and what a
  miss would have to cost so that both get the same, with two digits.
- **Ready-made.** "Speed": a miss costs nothing. "Balanced": both players get the same. "Accuracy": a miss costs twice as much as that.
  None of them multiplies by the accuracy. Everything else is "Own".
- **Limits.** Tracking has no such players, because there only the accuracy counts, so only the settings are there. In Aimbeast, an
  event takes the points for a miss, and the helper does not change events yet, so "Speed", "Balanced" and "Accuracy" are missing there. The
  accuracy multiplies an Aimbeast score by its square root, and only if no other multiplier has the first place.

## Similar

The tab "Similar" lists the installed scenarios of both games that play most like the open one, with a percentage and what differs
most. A click on a name opens that scenario. For a copy, the list goes by the copy.

The button at a line shows that scenario in the lower picture, in place of the conversion, with the same seed, time and camera. Then
"Numbers", "Playing" and "Score" are about these two and name them, and there is no report. A second click on the button, the switch "Convert to" or
another scenario ends that. A copy can be changed meanwhile, for example until it looks like the other one.

**What is compared.** The program looks at the first ten seconds of each scenario, always with the seed 1, as the player who touches no key
sees them. If bots die within half a second of hits, it looks a second time, and lets each bot die after a second then, so that others
appear in other places. How bots move is only from the first time. From that come:

| | What it is | Closeness |
|---|---|---|
| Target size | the angle that a target covers from side to side, in the middle of all moments | the smaller angle divided by the larger one |
| Number | how many targets are there at the same time. Targets that cover each other's middle count as one | the root of that ratio |
| Area | how far targets are from the middle of them all, as the angle that most of them stay within (80%) | the root of the ratio, with 2° more for both |
| Movement | how fast targets move across the view, and how often they turn around | the ratio of the speeds, with 5° a second more for both, times the root of that of the turns, with one a second more for both |
| Distance | how far away targets are | the fourth root of the ratio, because the size counts already |
| Scoring | the share of the points that is left with 80% accuracy | one minus the difference |

The percentage is the product of all that are switched on, times the ratio of the time that hits need to kill a target, with 0.3 s more
for both and at most 10 s. So clicking and tracking never look alike. "Scoring" is off at first.

**When.** The first time, the program looks at all scenarios, which took about 10 seconds for 2,209 of them with 8 threads. It keeps the
numbers until it is closed, and only looks again at files that have changed.

**Limits.** Colours, maps, sounds, weapons and field of view do not count, and neither does what happens after ten seconds. Scenarios
that change later are only known by their start. Scenarios without targets, or that cannot be read, are missing. If
several files of a game have the same name, only the first one is listed. The version for the browser has no such tab, because it only knows the opened files.

## Exporting movement

Somebody marks a stretch of the time below the pictures and presses "Export". A dialog asks for the rest and saves the movement.

- **Stretch.** The button with the brackets marks one around the time now. Two handles on the slider, or two numbers, are its
  start and its end. The pictures play it in a loop until "Clear".
- **Late starts.** The first bots of KovaaKs only appear a moment after the start of a run, by a timer that starts with it (offset 2036 of the Blueprint `FPSCharacter`). If nobody is in the place of the bot yet when the stretch begins, the movement begins with the moment in which the
  bot appears, since 2026-12-28. In the same way, it ends when the bot dies or is moved somewhere else. The names of the files and the dialog say from when and until when.
- **Bot.** The dialog lists the bots that are there at any time of the stretch. If none is, the page says so and asks for another stretch.
- **Game.** The movement is for KovaaKs or for Aimbeast, whichever version the bot is from.
- **What it is saved as.** There are three ways, and a game has not all of them:

| | Keeps | Loses | KovaaKs | Aimbeast |
|---|---|---|---|---|
| Path | the places | changes of speed: the bot has the mean speed of the stretch all the way | a copy whose bot follows waypoints (docs/builder.md, C-051) | not yet for a scenario of Aimbeast. The conversion of the copy has launch pads or spawn points instead (C-051, C-052) |
| Recording of keys | the directions that the bot presses | the places: the bot that repeats them has its own speed, does not turn around at walls and keeps no distance | `.plbck` in `Playbacks`, and a movement profile that plays it, `.dodge` in `Dodge` | `.tds` in `Bots/TDS`, which a bot names as its movement profile |
| Recording of places | the places and the speeds | the physics: walls do not stop the bot, and the places are those of this map | the same two files, with `PlaybackMode=AbsolutePosition` | not possible, because recordings only have directions |

- **Way back.** A path and a recording of places are repeated again and again. The end leads straight to the start with the mean
  speed of the stretch, or back the same way.
- **Number.** One is the movement as it is in the pictures. With N recordings, the scenario is played with N different seeds, and
  each file has the same stretch of time of another run. The first one has the seed of the pictures. A run in which the bot is not
  there for the whole stretch is left out, and another seed takes its place.
- **What the keys are.** In KovaaKs: ahead, back, the sides, jumping and crouching. In Aimbeast: ahead, back, the sides and
  between them, but no jumping, crouching or flying up and down. The dialog lists what the format cannot hold before the files are saved.
- **How Aimbeast plays them.** 6 steps from a random place of the recording, then 6 from another one, and never the last
  step of all. So the file has one more step without a direction at its end. A stretch of 6 steps always plays the same way.
- **Path** saves nothing at first. It opens "Edit a copy" with the path as a change, or adds it to the copy that is open. The pictures show how the bot follows it in both
  games, and the copy is saved there. The path is always that of the bot in the scenario itself, not in the conversion.
  If the bot of the copy would get more than 25 cm away from the stretch, the dialog says how far before anything opens.
- **Saving** of recordings works like "Install": files that are there already with something else in them need a second click and are kept in the
  backup folder. In a browser, the files are downloaded.

Limits: whether the editor of KovaaKs offers a recording that was not made in the game is not known. The code that loads and plays
recordings took such files in an emulator (C-089), but nobody tried them in the game. Bots that stand still, follow
a path, are carried by launch pads, or fly at the player until they die, press no keys, so they can only be saved as a path or
as places.

### The window

`platform/window` knows Tauri and nothing about scenarios: it gets a function that turns a request into an answer, and shows
the page with it. The server has the same function (`App::answer`), so the page and everything behind it are the same in both.

- The window opens no port. Its requests go through a protocol of its own (`aimport`), which only this window can use.
- Each request has a thread, as in the server, so that a long one does not stop the window.
- The window never leaves the page, and opens no others. A link to another page (`https`) opens in the browser of the user.
- When the page fills the screen, the window does the same, because the browser inside it only fills the window.
- `AimPort.exe` has no console. The commands (`convert`, `inspect` and the others) stay in `aimport.exe`, which players don't
  get.
- The window needs WebView2, which is a part of Windows 11 and of Windows 10 since version 1803.
- Choices that the page remembers, such as the theme, are in `%LOCALAPPDATA%\io.github.bassel-bakr.aimport`. They start anew
  once, because the window does not share them with the browser.
- The linker gives `AimPort.exe` its icon (`apps/desktop/window.rc`). `platform/window/icons/icon.ico` is the icon of the page
  in several sizes.

Checked in the window on Windows 11 with WebView2 159: it catches the mouse without its acceleration while somebody plays,
fills the screen and gets its old size back, and refuses other addresses. Not checked: Windows 10.

## Handing it to others

`python scripts/package.py` builds `dist/AimPort-<version>.exe`, such as `AimPort-0.2.0-beta.1.exe`. A release on GitHub has this file and nothing else. Its version is the
one in `Cargo.toml`, which follows [Semantic Versioning](https://semver.org), and the tag is the same with a `v` before it. The rest of the docs says `AimPort.exe` for it.
The settings do not depend on the name, so a new version finds those of the one before.

**The check before it.** `python scripts/release_check.py` converts every installed scenario to the other game and back (`corpora_convert` in `core/tests/corpus.rs`), which takes about half an hour, and writes down what it has found and in which code: a fingerprint of everything that a conversion depends on. `package.py` builds nothing if

- that check has not run, or anything of this code has changed since then, also what is not committed yet,
- or it has found a difference that is not in `scripts/known_differences.tsv`, or one in there is right now.

The list has the scenarios whose reports lack a difference, with the kind of it, from before this rule. It only gets shorter. A changed version number, the docs, the page and the tests do not count as other code. There is no way around it in the script, because 0.2.0-beta.3 came out before this check had seen its last two fixes. Limit: GitHub builds the page
for the browser from the same code, but without this check, because it has no games. So the program comes first.

- The program needs no other files, not even the runtime of Visual C++ that many computers lack.
- It is built with the profile `desktop` of `Cargo.toml`, which has the settings of the browser version: the compiler sees all crates as one (`lto`), which takes longer. The rules of the simulation are
  compiled too (docs/logic.md, "Compiled rules"). `cargo build --release` has neither.
- `LICENSES.txt` is inside of it, with the license of AimPort (MIT) and those of everything by others in the program. The script
  writes it first and names it to `build.rs` with `AIMPORT_LICENSES`. "Credits" in the help shows it.
- The compiler writes the paths of source files into programs, and these contain the name of the user. The script replaces
  their beginnings, and stops if the name is still in it.
- The program is not signed, so Windows warns when it is started for the first time.

## How the page shows bots

- The page shows the shape that shots meet, at the same place and turned in the same way in all three axes: a box turns with its bot in both games, and whoever leans because of a spawn point is
  shown leaning, with the head at the end of the leaning body (see "Leaning" for Aimbeast, and C-112 for KovaaKs). A box of Aimbeast has two widths, `BoxWidth` and `BoxLength`. The head of a box is a box in KovaaKs, and
  boxes of Aimbeast have none.
- The simulation only tells how a bot is turned if that can be seen, so not for balls, cylinders and capsules that stand upright (`Seen::turn` in a run, `Scene::turns` while somebody watches). Five numbers do for that: the
  quaternion of its turn, and how wide a box is from its left to its right side, as a multiple of its mean width.
- Between two moments, a bot turns by the shorter way.
- **Limit.** Bots with a model with bones, and bodies of other forms, are shown as the simple shape of their profile.

## Limits

- Steam is not found by itself if the path of its own folder has letters that the console of Windows cannot show.
- Models of characters are not part of the app. In KovaaKs, shots hit the model of some characters. The app only plays that with the files of the installed game. The page says when it
  could not read them. In Aimbeast, bots with the model `HUMAN` do not shoot here, and the page says so for such a scenario. Their shots begin at the muzzle of the weapon in their hands (`Get Shooting Start Point` 443), and the
  place of that hangs on their skeleton and its movement. An explosion finds the shape that the page shows of them.
- If the explosion of a ball reaches the head and the rest of an Aimbeast bot, it counts as a hit of the body. Which one comes first in the game depends on all that
  has moved before.
- A spawn point of the player that
  is also turned like a head to one shoulder leans the player and the view to that side while somebody plays, as in the game. The pictures leave the turn of the view out.
- Runs of Aimbeast have no countdown and no `Smart Restart`. With the countdown, everything would begin later by the time that the player has set. `Smart Restart` would
  end a run early that falls too far behind the high score, which the app does not know. Neither changes the points of a run that ends.
- The app plays how a KovaaKs bot aims, but the converter writes that 35% of its shots hit if nobody knows how well it does (C-056). So the original and the
  conversion can differ in how often you are hit.
- It is a simulation from the rules that were found in the code of the games. It is not the games, and a wrong rule is
  wrong here too. For KovaaKs, the turns, pauses, distances, reactions to walls, jumps and crouches of bots were compared with the functions of the game itself:
  a bot differs less from the game at 240 frames per second than the game does at 60 (C-039).
- The maps have plain greys without textures, and blocks of another size are a little lighter or darker. Decorations
  look like the simple shapes that the converter reads.
- In the two pictures, the player touches no key and does not shoot. So nothing shows that depends on hits: pushes of
  bots, and bots that react to hits. Only waiting bots get their first hit. A fall straight down at the start is left out.

## Safety

The page is only served to this computer (127.0.0.1). Requests with another host name are refused, and installing and
playing need a header that other web pages cannot send. The page can only name scenarios of the list, never a path. The
name of a copy (docs/builder.md) must be a plain file name, and its settings can only name files in the folders of its game. The
app does not start the games and never touches their statistics. Playing happens only in the page, so nothing of it
reaches the games or their leaderboards.
