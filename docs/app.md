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
3. **Camera.** It starts at the eyes of the player. The mouse turns it, the keys W A S D move it, Q and E move it down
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
9. **Use recordings.** A switch above the report, which is only there if the bots of an Aimbeast scenario repeat recorded
   movement that KovaaKs can repeat too (C-089). It is off at first, and the bots move at random with similar times. With it, they
   repeat the recording, but don't turn around at walls, and the conversion has a second file. The text beside the switch
   says that. The switch counts for watching, playing, installing and copies, and goes off with another scenario.
10. **Edit a copy.** Changes the settings and the map of a copy (docs/builder.md).
11. **Convert or not.** The switch "Convert to …" at the top is on at first, and the page remembers it. Without it, the
   app is only about the scenario itself: one large picture, the numbers and runs of its own game, and no report, "Use
   recordings" or "Install". Nothing is converted then, so a scenario is there sooner, and it also opens if its conversion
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
- **Narrow windows.** Below 1280 pixels, the panel with the report is below the pictures and scrolls with them. The pictures
  leave room for its first lines, so that everybody sees that it is there, and its tabs stay at the top. After a run, the
  page scrolls to its results. Below 768 pixels, a switch shows either the list or the pictures with the report, and "Help"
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

- Everything is in one of four groups, with their counts on top. A click on a count shows or hides its group. "Left out"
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

"Help" covers the page. It has the texts of `docs/about.md`, `docs/features.md`, the props, `CHANGELOG.md` and `docs/credits.md`, with
a list of their sections on the left. "Back" above it, "Help" and the Esc key go back to the scenario.

- The tables of the features show one direction at a time, so they have one result for each feature instead of two.
  Features that do not exist in the game of the original are not shown then.
- A search, and a button for each result with its count, choose what is shown.
- In a narrow window, each row becomes a block with everything below each other. In a wide one, texts and tables use the
  whole width.

- "What's new" has all versions with their day, the newest one first. It begins with how close conversions are to
  their originals (C-092), if that was measured. The changes are grouped by what is new, better or fixed, and by which
  scenarios are worth converting again. After an update, "Help" and "What's new" have a blue
  dot until somebody opens that page. The browser remembers the version for that, and a new visitor sees no dot.
- "Settings" has all props, by the parts of the editors. Within a part they are sorted by their names in the game, and
  those without one come last. Settings with the same name and text are one row. The search finds a setting by its name in
  the files, by its name in the game and by what it does. `#setting/KovaaKs/ScorePerKill` in the address opens it at one
  setting, so a link can be shared, and the Back button of the browser returns to where somebody clicked.
- "Credits" names the people who helped, with what they did and a public link, how to help, and the software in AimPort. Its links
  open in a new tab, so that the scenario stays open. "All licenses" at its end shows `LICENSES.txt`, which only builds for others
  have.

The icon of GitHub at the top of the page, beside "Help", leads to the repository.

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
converter meant to write. Then the same player goes through the map frame by frame, 60 times a second, with the rules of
each game where they differ. Times are real seconds, so a scenario with a slower game also looks slower:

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

**Flights by own times (Aimbeast).** A bot with `Fly System` = `V2 (LMP)` flies up and down by its own times. The rules for that are in
`constants/aimbeast/flight.json` (docs/logic.md), step by step as in the game **[run in the interpreter]**. `flights.tsv` has 21 flights of the
game's own code with the random numbers of ours, and a test compares them. In short:

- **Choice.** When its time is over, the bot takes down with the chance of its weight, then up, then down again. The next time, it asks for up
  first. If nothing comes of that twice, it rests, or takes one of both with `FlyForcedUD?` or close to a surface. With
  `FlyAvoidRepeatingDodgeDirections`, it takes the other direction or rests. The time is random between the two ends for its direction.
- **Surfaces.** In each frame, the game looks up from the top of the body and down from its lowest point, as far as the ranges say. When something is
  closer, the bot chooses again at once, and a direction towards that becomes the other one. The new time only begins when nothing is close any more.
  Until then, the bot can choose again in every frame. So how it leaves a surface depends on the frame rate, for which the pictures count 960 frames in
  a second. `FlyIgnoreWallDetection` keeps the direction and the time.
- **What flies.** Only the target of the bot, which is what everybody sees and hits. The body that bumps into walls stays at its height and moves
  below or above it. So on its way to the side, nothing solid holds the target back, and it can get into a slope, a step or a round ceiling.
- **Limit.** A surface within a range also stops the middle of the body 2 cm before the place where the body would touch it, whatever its direction and its speed
  are. One that is further away than the range at one look and passed at the next one does not. If the body is in a surface already, because a slope came
  to it, the limit moves it out by 2 cm in each frame (C-076). Until 2026-12-27, the pictures only did that 60 times a second.
- **Speed.** With `FlySpeedScaledAccelerationDeceleration`, the speed changes by the accelerations and decelerations in cm/s². Without it, a share from -1 to 1
  of the full speed changes by 2/1000 of them in a second. Random speeds are drawn at a change of the direction, and with `ON TIMER` also when the bot
  goes on in the same one.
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
- **Between two of our frames**, these rules see the body where it is at that moment, because the game moves it in each of its own frames. If it stood still for 1/60 s, bots that keep a distance would stay at the
  far end like in the game at 60 frames per second (docs/porting-followup.md, C-038).
- **Limits.** The game rounds each time up to its next frame, and only looks every third frame where the bot goes, both of which depend on the frame rate.
  The pictures do neither. Each life begins with new counters for the choice, while the game keeps them (C-078). Recorded movement has rules of its own
  (C-089), and the search of the converter still uses its own simpler rule for walls (C-039).

**Events of a bot (Aimbeast).** A bot has up to five events, each with what starts it, a chance, a strength and, for a timer, a time.
In the pictures, each of them comes like in the game **[read in the code]**. A conversion can only have the mean of most of them
(C-049, C-065 to C-068), so the bots of both pictures differ there, and the comparison counts that.

- **When.** A timer ends for the first time after a whole interval, and then after a new interval each time, whether the chance
  let the event happen or not. The new interval begins in the frame that notices the end, so timers run late by half a frame of the game
  on average each time. The pictures count 960 frames in a second for that. In each frame, the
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
  `SMOOTH 1` and `SMOOTH 2`, which also stands for an empty name, begin and end slowly, and all others are `LINEAR`. A way shorter than
  `MinimumDistanceThreshold` is as long as that. With `ForceFullMovement?`, an event does nothing while the target is on its way.
  If the target comes closer to a floor or a ceiling than its range, the game turns the way around, multiplies it by 0.5 to 1.5
  and begins it anew in each frame until the target is out of the range again. So the rest of a flight that begins slowly gets lost
  there. How long that takes depends on the frame rate of the game (0.05 to 0.3 s), and the pictures count 960 frames in a second for it.
- **`SPEED UP/DOWN`** gives the bot a multiple of its own speed until something else changes that, and `SPEED UP/DOWN (FLY)` does the same
  for its flight by its own times. **`FREEZE`** takes the speed away for a time, and then the bot has its own speed again.
- **`SWITCH DIRECTION (L/R)` and `(F/B)`** let the bot take the opposite direction at once, with a new time for it. With movement
  profiles, a switch away from a direction does nothing within 0.05 s after the last one away from the same direction.

**Leaps and blinks of a bot (Aimbeast) [run in the interpreter]** (`AB_M_BOT.txt` 13370, 13929, 62548, 72835, 83316). They are in
`constants/aimbeast/bursts.json` (docs/logic.md), step by step as in the game. `bursts.json` of the tests has 40 bots of the game's own code
with 309 leaps, blinks and ends of blinks, and a test compares them. In short:

- **When.** A timer ends for the first time after a whole interval, and then after a new one each time, whether the chance let the
  bot leap or blink or not. With `LeapOnHit?` or `BlinkOnHit?`, hits do that instead of the timer, and the blink comes before the
  leap. Nothing begins before the last one of its kind is over, but a blink with `OverrideActiveBlink?` lets the next one be drawn
  meanwhile.
- **Order.** In each frame, the body moves first, and then the bot turns to the player and looks for walls. After that, a blink takes
  it further, a leap that waited gets its speed, the bot turns away from walls, and new leaps and blinks begin last. So a bot that
  leaps while it blinks past the player still leaps to where it faced before.
- **Where to.** Along the way of the bot, or in one of eight directions by their weights. With the wall detection of its kind, a bot
  turns away from walls that are close to it (see above). Until `GameVersion` 1.5, it then loses the other part of a direction
  between two sides.
- **A leap** begins as a jump. 0.2 s later, the bot gets a new speed instead of its own: a random one along the direction and a
  random one up. The event `ON LEAP` comes then.
- **A blink** moves the body along a line in a time, or with a speed, whatever else moves it. The bot has no keys meanwhile, except
  in the frame in which a hit lets it blink. `BlinkInterpolationType` says whether it begins or ends slowly. It ends 2 cm before
  anything that the body would meet, in less time from `GameVersion` 1.3 on. The event `ON BLINK` comes at its end. With `Override
  Movement Dir To Blink Dir?`, the bot then goes on in that direction.
- **Up and down.** The angle turns the way around the first axis of the map, whatever the direction is, so blinks along that axis
  stay level. Only bots with `Fly System` = `V1` or `V2 (LMP)` look for a ceiling and a floor, and turn their blinks away from these
  from `GameVersion` 1.2 on.
- **Limits.** A body stops a little too early at the edges of solids, because it meets their sides moved out by its size. The game
  still pulls it back to an older place in some frames, which depends on the frame rate.
- **How close it is [run in the interpreter, 2026-12-27].** Bots of the pictures and of the game's own code got the same random
  numbers, and played 8 s with 960 frames each. The table has those that stayed within 20 cm of each other all the time, or within 8 cm for walks.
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
  try that fails, the timer begins anew at once, and after a jump one frame later.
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

## Playing yourself

The button "Play" on a picture lets you play this version: the original, or the conversion before you install it. It
goes to the full screen and locks the mouse. A click starts the run, Esc ends it, and it also ends with the time limit
of the scenario.

- **Mouse.** The page turns the view by your cm/360 and DPI, without mouse acceleration if the browser can do that. The
  field of view is the horizontal one of a 16:9 screen, as in most games. The page remembers all three. A browser inside
  another program, such as the one of the Claude app, may refuse to lock the mouse. The run starts there too, but the
  view stops turning when the mouse is at the edge of the window. The page says so, and Chrome or Edge has no such
  limit.
- **Bots.** The server plays them frame by frame, by the same rules and the same seed as in the pictures, but they
  follow you instead of a player who touches no key. A hit takes away health, wakes a bot that waits for the first hit,
  and a kill lets the next bot appear after its delay.
- **Weapon.** Its damage to body and head, its bullets, its time between shots, whether it goes on while the button is
  held, its reach and its spread while standing. Walls stop shots, invisible walls for characters do not.
- **Projectiles.** A weapon with projectiles shoots balls that fly with their speed and gravity until they meet a bot or a
  wall. If they explode, every bot within the radius of the explosion takes the whole damage of a hit on the body.
- **Bots that shoot (C-056).** A bot with a gun shoots at you while it sees you: after its delay, then at each interval of its
  weapon. The picture shows a line for each shot. Shots take your health away, which is next to the time, and push you as
  the weapon does.
- **You.** W A S D and Space move you as the character of the scenario moves. Zones hurt, move and throw you, as the
  launch pads in Revolving Tracking do. If you die, you start again at the spawn point.
- **Result.** Kills, accuracy, damage and time, for the last run of each version next to each other, so that you can
  compare how hard they are.

The page decides what a shot hits, because it knows what you saw. The server is about two frames ahead of the picture,
so that the bots move smoothly.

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

With a conversion, the highest scores of both versions are next to each other. The rest is about one of them, which somebody can switch,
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
- **Bot.** The dialog lists the bots that are there for the whole stretch. If none is, because all of them die or appear within
  it, the page says so and asks for another stretch.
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

`python scripts/package.py` builds `dist/AimPort.exe`. A release on GitHub has this file and nothing else. Its version is the one in
`Cargo.toml`, which follows [Semantic Versioning](https://semver.org), and the tag is the same with a `v` before it.

- The program needs no other files, not even the runtime of Visual C++ that many computers lack.
- `LICENSES.txt` is inside of it, with the license of AimPort (MIT) and those of everything by others in the program. The script
  writes it first and names it to `build.rs` with `AIMPORT_LICENSES`. "Credits" in the help shows it.
- The compiler writes the paths of source files into programs, and these contain the name of the user. The script replaces
  their beginnings, and stops if the name is still in it.
- The program is not signed, so Windows warns when it is started for the first time.

## Limits

- Steam is not found by itself if the path of its own folder has letters that the console of Windows cannot show.
- Playing has no recoil, magazines, loss of damage with distance, second weapons, crouching or score of the games. Hits do
  not push, stun or slow down bots, and bots do not react to them.
- Your projectiles start at your eyes, not at the gun, and the damage of an explosion does not depend on the distance.
- Shots of bots hit at once, also those that fly in the game. If nobody knows how well a KovaaKs bot aims, 35% of its
  shots hit, which is also what the converter writes (C-056).
- Only bots of KovaaKs scenarios shoot. AimPort does not read the guns of Aimbeast bots yet, so the conversion of such a
  scenario has bots that shoot in Aimbeast, but not in the app.
- It is a simulation from the rules that were found in the code of the games. It is not the games, and a wrong rule is
  wrong here too. For KovaaKs, the turns, pauses, distances, reactions to walls, jumps and crouches of bots were compared with the functions of the game itself:
  a bot differs less from the game at 240 frames per second than the game does at 60 (C-039).
- The maps have plain greys without textures, and blocks of another size are a little lighter or darker. Decorations
  look like the simple shapes that the converter reads.
- In the two pictures, the player touches no key and does not shoot. So nothing shows that depends on hits: pushes of
  bots, and bots that react to hits. Only waiting bots get their first hit. A fall straight down at the start is left out.
- Bots do not block the player, and none of them can stand on another one.
- A body only looks for steep floors below its middle. So it can get a few centimetres onto a steep slope before it slides back.
- The size of a bot only changes how it looks and what hits it. Walls and floors still meet the body that it had at first.
- Sizes that depend on the health or on the time left (`SizeShiftingType`) do not change. The same goes for what a size
  sequence does at its end besides `LOOP` and `REVERSE`. No installed bot that others made has any of these.

## Safety

The page is only served to this computer (127.0.0.1). Requests with another host name are refused, and installing and
playing need a header that other web pages cannot send. The page can only name scenarios of the list, never a path. The
name of a copy (docs/builder.md) must be a plain file name, and its settings can only name files in the folders of its game. The
app does not start the games and never touches their statistics. Playing happens only in the page, so nothing of it
reaches the games or their leaderboards.
