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
| `desk.json` | what the app does with a scenario | `DESK` |
| `desktop.json` | the window and the small server on a computer | `DESKTOP` |

The folders `kovaaks` and `aimbeast` have the tables of each game:

| File | What it is for |
|---|---|
| `kovaaks/meshes.json`, `kovaaks/props.json`, `aimbeast/blocks.json` | the shapes of brushes, props and blocks, as parts (`Form` in `core/geometry/src/forms.rs`) |
| `kovaaks/settings/…`, `aimbeast/scenario.json` | the settings that a file can have, with their usual values |
| `kovaaks/templates/…`, `aimbeast/presets/…` | what new files say if the scenario does not decide it |
| `aimbeast/distances.json`, `aimbeast/solved.json` | where the searches for the settings of a bot begin |

## How they get into the program

- **Once at the start.** `convert::load` reads all files before anything else happens. All simulations use the same numbers in memory,
  so 2,000 of them read nothing again. A file that misses a number, or has one that nobody knows, stops the program and is named.
- **No compiling.** Tests and programs that Cargo builds look for the folder `constants` beside or above themselves. After a change, they only have to be
  started again.
- **Finished programs carry a copy.** `scripts/package.py` puts all files into `AimPort.exe`, which then never looks for the folder. The browser version loads
  `constants.json` beside the converter. So neither can be changed by accident.

`numbers.rs` of each crate says what each number means. The files have no comments.

**One number for one meaning.** Where two things could differ, such as the time before and after a turn, up and down, or a floor and a ceiling,
each has a number of its own, also if both are equal today. So a change of one of them never needs a change of the code.

**Orders are lists.** Where a game does several things in a certain order, such as its looks to each side in a frame, the order is a list of
names in the JSON files, and the code follows it.

## What stays in the code

- Maths: a whole turn has 360 degrees, a percentage goes up to 100, and a mean of two values divides by 2.
- What the code itself decides: how many values are in a list whose type has a fixed length, such as the 4 runs that a processor plays at once.
- How a file of a game is built, such as its first bytes, the names of its settings and what each file says without any effect.
- The lists of the editor, which mostly are texts, with the lowest and highest value of each setting beside them.
- Shapes that are worked out, such as a dome, a bent pipe or a staircase. Their sizes are in the files.
- Numbers of tests.
