# Known gaps

What a converted scenario lacks, counted on 2026-12-20 in the reports of all 1,887 installed scenarios of
KovaaKs (`aimport convert-all <folder> <folder> --to scen`). A scenario counts once in each row, and can
be in several rows. `porting-followup.md` explains the single rules.

## KovaaKs to Aimbeast

762 scenarios (40%) lack nothing, but most of them have small differences. The other 1,125 lack something:
702 one thing, 322 two, and 101 three to five. These numbers are from before friction in the air was imitated.

### Not built yet

| What | Scenarios |
|---|---|
| Weapons: spread of each bullet, aim assistance, second weapon, aiming down sights, recoil of each shot, delays, bouncing or homing projectiles | 282 |
| Abilities that are no dash and no push up | 240 |
| Paths along waypoints | 194 |
| Bouncing off walls | 157 |
| Bots that shoot | 115 |
| Objects in a map that aimport does not know, or whose shape has too many corners | 96 |
| Bots that react to the movement or the sight of the player | 89 |
| Zones that hurt (40 maps), teleporters (26) and jump pads (15) | 64 |
| Points for distance or movement | 50 |
| Explosions that hurt the player, or at a wall | 14 |
| Recorded movement | 9 |
| Health for a hit or a kill | 9 |
| Spawn groups | 8 |
| Adaptive difficulty | 8 |
| Movement rules of other games, cooldown of a movement pattern | 6 |

Aimbeast has blocks for teleporters, jump pads and for killing the player. The first two also move bots,
the last one only concerns the player **[read in the bytecode, not run]**.

### Built, but only close

| What | Scenarios |
|---|---|
| Turns at walls: bots look for them on their sides, or have the times that they really have (C-039) | 1,052 |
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
| Friction in the air: turns are close (C-037), but nothing slows down a character without a key | 338 |

### No setting for it in Aimbeast, as far as is known

| What | Scenarios |
|---|---|
| Body, flight and speeds of the player, and a second weapon to choose | 413 |
| Some rules for the score | 350 |
| Lives, and some ways to end a run | 177 |
| Range of bullets, less damage far away, parts of bullets | 123 |
| Bots that push other bots | 123 |
| Another speed of a bot in each direction | 72 |

## Aimbeast to KovaaKs

Only 7 scenarios are installed, and 5 of them are conversions themselves, so counting says little.

- Not built yet: bots that leap, shoot or push themselves up, and all events but points for a miss.
- Only close: directions of dashes that are drawn by weights, random ways and times of dashes, and the
  times at which a jetpack is on.

## What was never tried in a game

The rules are checked against the code of both games: functions of KovaaKs run in an emulator, and the
Blueprints of Aimbeast in an interpreter. Neither shows whether a game accepts a file, how bodies touch
walls, or how a map looks.
