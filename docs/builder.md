# The builder

The page of `aimport app` (docs/app.md) can also change a scenario. It always works on a copy, so the original stays as it is.

## What it does

1. **Start.** Choose a scenario of either game and press "Edit a copy". The upper picture becomes the copy, the lower one is
   its conversion for the other game. Without "Convert to …" (docs/app.md), there is only the copy.
2. **Change.** Each change plays both versions again and writes the report anew. So the losses for the other game are there
   at once. Everything is allowed that the game of the copy can do, also if the other game cannot.
3. **Settings.** The panel on the left has the settings of the scenario, the player, the weapons, the bots and their movement. The
   usual ones come first and have a plain name and a unit. All others follow under "More settings", with the names that the game uses.
4. **Map.** A click in the upper picture selects a block, a spawn point, a zone or another mark, such as a waypoint. Spawn points are
   green and the other marks are grey, each with a line to where it looks. A mark less than 50 cm from the camera is not drawn, because it would hide everything. Invisible walls can only be selected while "Invisible walls"
   is on. Then:
   - Dragging it moves it on its height. With Shift, it moves up and down.
   - Dragging one of the six handles makes it longer or shorter at that side.
   - The panel has its middle, its size and its turn as numbers.
   - "Duplicate" puts a copy next to it, "Delete" or the key Del removes it.
   - "Add" puts something new where the middle of the upper picture looks: a cube, a ball, a cylinder, a ramp, an invisible wall, or
     a spawn point for bots or for the player. It stands on what is there, or hangs 10 m ahead if nothing is. Blocks are 1 m long.
   - Places and sizes snap to 10 cm. With Alt they do not.
5. **Paths.** "Export" with "Path" (docs/app.md) opens a copy whose bot follows the marked stretch again and again. That is one
   change like all others: the pictures show it at once, and "Undo" takes it back.
6. **Lists of Aimbeast.** Three lists can be changed under the settings:
   - **Bots** of the scenario, each with its file, its group of spawn points and its weight. "Add" makes a copy of the last bot with a
     file of its own, so its settings can differ. Another name in "File" takes a bot that is installed instead.
   - **Events** of the scenario. All ten and their four actions are there. "Events Amount" says how many count, and "Actions that happen"
     how many of the actions of an event.
   - **Recoil pattern** of a weapon, as points to the right and down.
7. **Undo.** Takes back the last change, as often as there are changes, also with Ctrl+Z. "Throw away" takes back all after a second click. The page remembers the changes to a scenario until they are
   thrown away, also after it was closed.
8. **Save.** Writes the copy into the folders of its game under a new name, and its conversion into those of the other game if that is wanted. It never
   writes over the original. Other files that are there already need a second click and are kept in the backup folder.

## How it works

The copy is not built from the neutral scenario that both games share, because the neutral scenario does not have
everything. Instead, the changes go into the files of the original, and all that nobody touched stays as it is. A `.sce`
keeps every other byte. The files of Aimbeast are packed again, so only what they contain stays the same:

| | KovaaKs | Aimbeast |
|---|---|---|
| Settings | lines `Key=Value` of the `.sce` | records of the `.scen` and of the files that it names |
| Blocks | objects of a JSON map, corners of a Reflex map | entries of the `.map` |
| Name | `Name=` and the file name | the file name; all other files get names that start with it |

Something new has the same form as in the maps that the converters write. A new spawn point in KovaaKs is for the team of the player or for that
of the first bot. One in a Reflex map gets the same faces as most boxes there have. A new spawn point for bots in Aimbeast is in group 1.

An entry of a list is named like a setting, with colons: `Bots:1` is the second bot, and `Events:0:EventsTriggered:2:Weapon` the weapon of the
third action of the first event. The three lists of the bots grow and shrink together.

The page sends the number of the scenario and the list of all changes each time. The server makes them in their order and forgets them
again, so undo only means a shorter list. An item is named by its position in the map before the change.

A path in KovaaKs gives the bot a character and a movement of its own, so nothing else that used the old ones changes:

- The character is a copy with the speed of the path and an acceleration that gives it that speed at once. It flies, so that it follows the path up and
  down too. A body that is too high for its radius would circle its waypoints if it flew (C-051), so it walks instead, and stays at one height.
- The movement only follows the waypoints and faces them.
- The waypoints and one spawn point for the bot are new objects at the end of the map. A bot heads for the next waypoint before it is there, so each waypoint
  lies as much farther along the way (C-051), and the bot turns where the path does.
- Spawn points that were for everybody of the team name all old characters now, so that the bot only appears at its path.
- The copy is played once for a round of the path. If its bot gets more than 25 cm away from the stretch, the dialog says how
  far. In a test with 652 stretches of 368 scenarios, half of the bots stayed within 5 cm, three quarters within 8 cm, and 69 got
  more than 25 cm away, most of them because they have to walk.

A length in the panel is in centimetres as they are in the pictures. A block grows and turns about its middle, although the game
has its pivot elsewhere. What both games call a turn is a roll, a pitch and a yaw in degrees.

## Limits

- Zones, such as launch pads, teleporters and blocks that hurt, can only be duplicated. In KovaaKs, a new kind of bot needs its own section,
  and a Reflex map only takes cubes, invisible walls and spawn points.
- Paths: only for KovaaKs so far. A Reflex map has no waypoints, so its bots cannot follow any. If the scenario has the same bot several times, all of them follow
  the path from the same place.
- A Reflex map has corners and no turns. A block that was turned there shows a turn of 0 again, with the box around its corners.
- Two settings that must fit together are not checked. The simulation shows what comes out.
- The limits of the simulation are those of docs/app.md.
- Aimbeast: recorded movements and the size of the box that keeps spawn points free cannot be changed. Settings and lists that a file lacks,
  because an older version of the game wrote it, are not in the panel. Teleporters cannot be deleted, because others count on their numbers.
- Aimbeast: events name bots by their number in the list, and these numbers stay as they are when a bot before them is removed. Of
  all events, the simulation and the conversion only know points that every miss takes, and the report names the others. No known file has a recoil pattern with points, so nobody has seen the game
  load one (C-058).
- A change that the server refuses is taken back. Names of files or bots that do not exist are not refused, but the report says that they
  are missing.
- Somebody who changes the original afterwards may find that the remembered changes no longer fit. The page says so and keeps them until
  they are thrown away.
- The pictures show the marks of at most 400 spawn points.
