# Known gaps

What a converted scenario lacks, counted on 2026-12-20 in the reports of all 1,887 installed scenarios of
KovaaKs (`aimport convert-all <folder> <folder> --to scen`). A scenario counts once in each row, and can
be in several rows. `porting-followup.md` explains the single rules.

## KovaaKs to Aimbeast

1,121 scenarios (59%) lack nothing, but most of them have small differences. 587 lack one thing, and 179 more
than one. Looks, sounds and small settings do not count here.

### Not built yet

In the order of their effect. A note is in a report as soon as a scenario has the setting, but often it does
nothing there. The last column says how many scenarios really play differently without it.

| What | Notes | Play differently |
|---|---|---|
| Single pushes of a bot without gravity or at hits (C-048), pushes up or down that nothing stands in for 3 | 85 | 10 |
| Objects in a map that aimport does not know, or bodies with more than 32 corners (C-053) | 96 | not counted yet |
| Bots that shoot | 80 | 28 in which that costs points |
| Bots that react to the movement or the sight of the player | 89 | about 30 |
| Weapons: see [weapon-details.md](weapon-details.md) | 282 | about 25 |
| Explosions that hurt the player, or at a wall | 14 | not counted yet |
| Recorded movement | 9 | not counted yet |
| Health for a hit or a kill | 9 | not counted yet |
| Spawn groups | 8 | not counted yet |
| Adaptive difficulty | 8 | not counted yet |
| Movement rules of other games, cooldown of a movement pattern | 6 | not counted yet |

A second weapon to choose comes last of all.

### Built, but only close

| What | Scenarios |
|---|---|
| Pushes of other bots to the side: walls turn the target around farther away, some are faster (C-045) | 53 |
| Sprints of bots become a steady speed (C-047) | 14 |
| Dashes at hits: blinks come at once and without a cooldown (C-046) | 10 |
| Abilities that take health become a life time (C-048) | 2 |
| Points for distance only count the time at full speed (C-050) | 27 |
| Points for strafes come while a strafe lasts, and its time only counts at full speed (C-050) | 23 |
| Paths between two waypoints become a movement to and fro that starts at the lower one (C-051) | 14 |
| Paths round more waypoints become tracks of launch pads, partly farther away (C-052) | 7 |
| Paths round more waypoints become hops along spawn points, 25 times a second (C-051) | 1 |
| Targets that fly at the player grow in their place instead (C-044) | 28 |
| Turns at walls: bots look for them on their sides, or have the times that they really have (C-039) | 1,063 |
| Walls that throw bots back in the air only stop them (C-042) | 122 |
| The first direction of the first life is random for bots that die (C-040) | 447 |
| How bots keep their distance to the player: other ends and pauses bring them close (C-038) | 998 |
| Where and when bots appear | 902 |
| Invisible walls, walls that only stop shots, round shapes | 698 |
| Cylinders have round ends | 568 |
| Crouching, also how it changes the spread | 489 |
| Reactions to hits: pushes, turns, health | 305 |
| Jetpacks, also for targets that pushes keep in the air | 211 |
| Flight, jumps and distance are the same for all movement profiles of a bot | 130 |
| Jumps | 111 |
| Dashes | 82 |
| Teleporters that wait, zones that hurt without killing, launch pads for several characters (C-041) | 11 |
| Friction in the air: turns are close (C-037), but nothing slows down a character without a key | 338 |

### No setting for it in Aimbeast, as far as is known

| What | Scenarios |
|---|---|
| Body, flight and speeds of the player, and a second weapon to choose | 413 |
| Some rules for the score | 350 |
| Lives, and some ways to end a run | 177 |
| Range of bullets, less damage far away, parts of bullets | 123 |
| Bots that push other bots | 123 |
| Melee hits of bots on the player or on other bots (C-048) | 13 |
| Shots of abilities of bots, unless a bot only kills itself with them (C-048) | 10 |
| A second dash of a bot, because a bot blinks in only one way (C-046) | 5 |
| Conditions for the points for distance, and points for strafes besides those for distance (C-050) | 12 |
| Paths of bots that take turns, such as the Flow Fix Osu sliders, and paths that do not come back (C-051) | 4 |
| Waits at waypoints (C-051) | 4 maps |
| Another speed of a bot in each direction | 72 |

## Aimbeast to KovaaKs

Only 7 scenarios are installed, and 5 of them are conversions themselves, so counting says little.

- Not built yet: bots that leap or shoot, and all events but points for a miss and pushes up and stops by a timer
  (C-049). Blinks at hits are converted (C-046), and so is a single bot that hops along spawn points in their order,
  which follows a path then (C-051).
- Only close: directions of dashes that are drawn by weights, random ways and times of dashes, pushes up and stops,
  stops of random length, and the times at which a jetpack is on.

## What was never tried in a game

The rules are checked against the code of both games: functions of KovaaKs run in an emulator, and the
Blueprints of Aimbeast in an interpreter. Neither shows whether a game accepts a file, how bodies touch
walls, or how a map looks.
