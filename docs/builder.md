# The builder

The page of `aimport app` (docs/app.md) can also change a scenario. It always works on a copy, so the original stays as it is.

## What it does

1. **Start.** Choose a scenario of either game and press "Edit a copy". The left picture becomes the copy, the right one is
   its conversion for the other game.
2. **Change.** Each change plays both versions again and writes the report anew. So the losses for the other game are there
   at once. Everything is allowed that the game of the copy can do, also if the other game cannot.
3. **Settings.** The panel on the left has the settings of the scenario, the player, the weapons, the bots and their movement. The
   usual ones come first and have a plain name and a unit. All others follow under "More settings", with the names that the game uses.
4. **Map.** A click in the left picture selects a block, a spawn point, a zone or another mark, such as a waypoint. Spawn points are
   green and the other marks are grey, each with a line to where it looks. Invisible walls can only be selected while "Invisible walls"
   is on. Then:
   - Dragging it moves it on its height. With Shift, it moves up and down.
   - Dragging one of the six handles makes it longer or shorter at that side.
   - The panel has its middle, its size and its turn as numbers.
   - "Duplicate" puts a copy next to it, "Delete" or the key Del removes it.
   - Places and sizes snap to 10 cm. With Alt they do not.
5. **Undo.** Takes back the last change, as often as there are changes, also with Ctrl+Z. "Throw away" takes back all after a second click. The page remembers the changes to a scenario until they are
   thrown away, also after it was closed.
6. **Save.** Writes the copy into the folders of its game under a new name, and its conversion into those of the other game. It never
   writes over the original. Other files that are there already need a second click and are kept in the backup folder.

## How it works

The copy is not built from the model that both games share, because the model does not have everything. Instead, the changes go into the
files of the original, and all that nobody touched stays as it is. A `.sce` keeps every other byte. The files of Aimbeast are packed
again, so only what they contain stays the same:

| | KovaaKs | Aimbeast |
|---|---|---|
| Settings | lines `Key=Value` of the `.sce` | records of the `.scen` and of the files that it names |
| Blocks | objects of a JSON map, corners of a Reflex map | entries of the `.map` |
| Name | `Name=` and the file name | the file name; all other files get names that start with it |

The page sends the number of the scenario and the list of all changes each time. The server makes them in their order and forgets them
again, so undo only means a shorter list. An item is named by its position in the map before the change.

A length in the panel is in centimetres as they are in the pictures. A block grows and turns about its middle, although the game
has its pivot elsewhere. What both games call a turn is a roll, a pitch and a yaw in degrees.

## Limits

- Nothing new can be made from nothing: a new block is a copy of another one, and a new kind of bot needs its own file or section.
- A Reflex map has corners and no turns. A block that was turned there shows a turn of 0 again, with the box around its corners.
- Two settings that must fit together are not checked. The simulation shows what comes out.
- The limits of the simulation are those of docs/app.md.
- Aimbeast: lists cannot be changed yet, such as the bots of a scenario, events and recoil patterns. Settings that a file lacks, because
  an older version of the game wrote it, are not in the panel. Teleporters cannot be deleted, because others count on their numbers.
- A change that the server refuses is taken back. Names of files or bots that do not exist are not refused, but the report says that they
  are missing.
- Somebody who changes the original afterwards may find that the remembered changes no longer fit. The page says so and keeps them until
  they are thrown away.
- The pictures show the marks of at most 400 spawn points.
