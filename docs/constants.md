# Numbers of the program

Numbers that somebody chose or measured are not in the code. They are in JSON files in the folder `constants`, one for each part
of the program:

| File | What it is for | In the code |
|---|---|---|
| `geometry.json` | shapes and rounding | `GEOMETRY` |
| `scenario.json` | what all scenarios share, such as gravity | `SCENARIO` |
| `support.json` | drafts, messages and threads | `SUPPORT` |
| `physics.json` | how bots move, meet walls and are compared | `PHYSICS` |
| `simulation.json` | playing whole scenarios, their score and what is compared of them | `SIMULATION` |
| `kovaaks.json` | the rules of KovaaKs, and reading and writing its files | `KOVAAKS` |
| `aimbeast.json` | the rules of Aimbeast, and reading and writing its files | `AIMBEAST` |
| `convert.json` | what a conversion finds out by playing both games | `CONVERT` |
| `desk.json` | what the app does with a scenario | `DESK` |
| `archive.json` | where the installed game has the files that AimPort reads, and how much of its archive is read at once | `ARCHIVE` |
| `desktop.json` | the window and the small server on a computer | `DESKTOP` |

The folders `kovaaks` and `aimbeast` have the tables of each game:

| File | What it is for |
|---|---|
| `kovaaks/poses.json` | which sequences the models of characters show when: the names of the files, the bounds and times of the states, and the kinds of weapons (C-111) |
| `kovaaks/dresses.json` | which models of characters are made of the shapes of the body, and how much smaller the program makes the larger meshes of one of them (C-114) |
| `kovaaks/models.json` | what the program of the game says about the models of characters: the bone that is the head, how models are turned, and which ones have nothing to hit (C-110) |
| `kovaaks/meshes.json`, `kovaaks/props.json`, `aimbeast/blocks.json` | the shapes of brushes, props and blocks, as parts (`Form` in `core/geometry/src/forms.rs`) |
| `kovaaks/objects.json` | the names of brushes, and the properties of each kind of object with their usual values, which also tell what kind of value they take |
| `kovaaks/shells.json` | the flat sides of the brushes that have nothing behind them and are not one convex body (`Form` in `core/trainers/kovaaks/src/map/shells.rs`) |
| `aimbeast/cuts.json` | which corners each triangle of a side has in the five blocks of Aimbeast that are plain boxes, 180 in all, in the order of the game's mesh. The library of shapes rounds in 32 bits, and at the seam of two blocks the corner at which a triangle begins decides that. They were read from the game's meshes, with the OK of the user on 28 December 2026 for exactly these numbers |
| `aimbeast/grounds.json` | the heights of the uneven blocks and how their cells are cut, which are empty on purpose (docs/app.md) |
| `kovaaks/settings/…`, `aimbeast/scenario.json` | the settings that a file can have, with their usual values |
| `aimbeast/firsts/…` | the first values of the classes of the files of Aimbeast, which a run takes for a record that a file lacks. They come from the defaults of the classes, and what is not in there is 0, off or empty (docs/app.md, "What a file says for a run") |
| `kovaaks/templates/…`, `aimbeast/presets/…` | what new files say if the scenario does not decide it |
| `aimbeast/distances.json`, `aimbeast/solved.json` | where the searches for the settings of a bot begin |

## How they get into the program

- **Once at the start.** `convert::load` reads all files before anything else happens. All simulations use the same numbers in memory,
  so 2,000 of them read nothing again. A file that misses a number, or has one that nobody knows, stops the program and is named.
- **No compiling.** Tests and programs that Cargo builds look for the folder `constants` beside or above themselves. After a change, they only have to be
  started again.
- **Finished programs carry a copy.** `scripts/package.py` puts all files into `AimPort.exe`, which then never looks for the folder. The browser version loads
  `constants.json` beside the converter. So neither can be changed by accident.
- **Rules are code in finished programs.** Both also have the rules of the simulation compiled (docs/logic.md, "Compiled rules"). All other numbers are read from the copy as before.

`numbers.rs` of each crate says what each number means. The files have no comments.

**One number for one meaning.** Where two things could differ, such as the time before and after a turn, up and down, or a floor and a ceiling,
each has a number of its own, also if both are equal today. So a change of one of them never needs a change of the code.

**Orders are lists.** Where a game does several things in a certain order, such as its looks to each side in a frame, the order is a list of
names in the JSON files, and the code follows it.

## Where a number comes from

A number that somebody made up, or changed until a check passed, breaks on other computers, frame rates and scenarios. So each one needs a source, and
the crate `core/sources` stops the build of the program, its window and the browser version if there is any other. It looks at the numbers in `constants` and at those in the code that are more than maths. A changed value counts as a new number.
Nothing turns this off. There are only three lists, in `core/sources/lists`:

| List | What is in it |
|---|---|
| `read.tsv` | numbers with their place in the decompiled code: `AB_M_BOT 6865` for a line of a Blueprint, `0x14102f7a0 DAT_143baf330` for a function of KovaaKs and a constant that it reads. The build looks there whether the number is true |
| `allowed.tsv` | numbers that no game has, and that the user allowed, each with why it was picked, what it changes, the day and the words of the user. The question to the user shows all of that. Nobody else adds one |
| `unsourced.tsv` | numbers from before 29 December 2026, 18:00, for which nobody has looked yet. It only gets shorter |

A number that is right in one place is a guess in another one, and that check only sees new numbers. So the test `numbers_are_only_used_for_what_they_are` in `core/tests/constants.rs` stops each part of a trainer from using a number of another part, or of the simulation and the converter. Uses from before 30 December 2026 are in
`core/tests/constants/borrowed.tsv`, which only gets shorter.

The places in `read.tsv` are in the folder `decompiled`, which git does not have:

| Place | Where the build looks |
|---|---|
| `AB_M_BOT 6865` | the line 6865 of that Blueprint of Aimbeast |
| `Settings FPS_Limit_Background_Spin` | `aimbeast/Settings.txt`, the lowest and highest value of each setting in the menu of Aimbeast, taken from its file |
| `0x140d214d0` | that function of KovaaKs. Whole numbers do not count there, because most of them are places in the memory |
| `brushes cylinder` | `kovaaks-files/brushes.txt`, the corners of each brush of KovaaKs. The test `the_brushes_are_those_of_the_installed_game` in `platform/desktop` writes it from the installed game, or compares it with that |

A whole file is one entry, such as `constants/kovaaks/meshes.json *`. Then every single number in it has to be there, but 0: at one of several places with ` + ` between them, or with `brushes *` in the line with the name of its part.

Before a number gets into the second list, there are two questions: does the game need one there at all, and does the program already have it? If neither helps, ask the user.
In Claude Code, `.claude/hooks/numbers.py` asks the user before anything can change the last two lists, this check or the hook itself, and before a commit with such a change.

## What stays in the code

- Maths: a whole turn has 360 degrees, a percentage goes up to 100, and a mean of two values divides by 2.
- What the code itself decides: how many values are in a list whose type has a fixed length, such as the 4 runs that a processor plays at once.
- How a file of a game is built, such as its first bytes, the names of its settings and what each file says without any effect.
- The lists of the editor, which mostly are texts, with the lowest and highest value of each setting beside them.
- Shapes that are worked out, such as a dome, a bent pipe or a staircase. Their sizes are in the files.
- Numbers of tests.
