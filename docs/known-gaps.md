# Known gaps

What a converted scenario lacks, counted on 2026-12-20, and from C-054 on on 2026-12-21, in the reports of all
1,887 installed scenarios of KovaaKs (`aimport convert-all <folder> <folder> --to scen`). A scenario counts once
in each row, and can be in several rows. `porting-followup.md` explains the single rules.

## KovaaKs to Aimbeast

Counted anew on 2026-12-24: the reports of 1,546 of 1,883 scenarios (82%) leave out nothing that affects how they
play. It is 1,655 (88%) without counting helper bots that only push or do nothing to a target (C-020). Looks, sounds,
light and small settings do not count here. All but 44 have at least one approximation, often a small one. A bot can
still move differently, which these counts do not show.

### Not built yet

In the order of their effect. A note is in a report as soon as a scenario has the setting, but often it does
nothing there. The last column says how many scenarios really play differently without it.

| What | Notes | Play differently |
|---|---|---|
| Single pushes of a bot without gravity or at hits: Inclined Static Tracking, Flip off Flick Random, Emotional Damage (C-061), pushes up or down that nothing stands in for | 85 before C-061 | about 6 |
| Recorded movement in a movement profile of KovaaKs, if it has directions. A recording that only stops the bot for a moment is converted, and so is one that starts when a bot or the player appears (C-087, C-094) | 0 | 0 |
| Adaptive difficulty, put off by the user on 2026-12-23, because Aimbeast has no setting for it (C-086) | 8 | 8 |

A second weapon to choose comes last of all.

### Built, but only close

| What | Scenarios |
|---|---|
| Pushes of other bots to the side: walls turn the target around farther away, some are faster (C-045) | 53 |
| Sprints of bots become a steady speed (C-047) | 14 |
| Dashes at hits: blinks come at once and without a cooldown (C-046) | 10 |
| Abilities that take health become a life time (C-048) | 2 |
| Hits turn bots around that follow the player, mostly without a change of the movement profile (C-054) | 24 |
| Bots that die at the sight of the player have a life time from when they appear (C-054) | 2 |
| Cooldown of a movement profile becomes a lower weight (C-055) | 1 |
| Movement rules of other games become a steady acceleration (C-055) | 2 |
| Bots that fly up a slope at once and then rest at its end fly on through the ceiling (C-073): TSK - Hewchy's VAI 20 MASSIVE Accel and Flick | 2 |
| Bots that shoot: at once, and always or by a guessed chance of 35% (C-056) | 3 |
| Explosions that keep a gliding player going become launch pads with a steady speed (C-070) | 2 |
| Misses that explode at walls end the run or cost points, wherever they go (C-057) | 11 |
| Recoil patterns: the view follows all or half of the recoil, without random recoil next to it (C-058) | 8 |
| Places of bullets and recoil patterns need a list that the game was never seen to load (C-058) | 22 |
| Bent pipes and trims, spiral stairs, props and large solid meshes are built from simple shapes and boxes (C-060) | 93 |
| Props that only look good are left out at the player and close in front of bots (C-060) | 8 |
| Water is a block without waves (C-060) | 4 |
| Text labels are left out (C-060) | 1 |
| Pushes of floating bots at hits: they drift to the sides, but not up or down (C-061) | 3 |
| Jumps of bots of Aimbeast whose target floats above their body: the target stays at its height (C-012) | 2 |
| Bots of one spawn group come back together, if all bots share the group (C-062) | 3 |
| Points for distance only count the time at full speed (C-050) | 27 |
| Points for strafes come while a strafe lasts, and its time only counts at full speed (C-050) | 23 |
| Paths between two waypoints become a movement to and fro that starts at the lower one (C-051) | 11 |
| Paths round more waypoints become tracks of launch pads, partly nearer or farther away (C-052) | 2 |
| Paths round more waypoints that touch a wall become hops along spawn points, 25 times a second (C-051) | 6 |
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
| Bots that follow the strafes of a player who can move: they keep their own ones (C-054) | 21 |
| Bots that go back to their spawn point at the sight of the player (C-054) | 3 |
| Shots of bots at other bots, beside the player, or that stay with the bot (C-056) | 16 |
| Explosions that hurt a player who can walk, bullets that explode, damage of misses to bots nearby (C-057) | 5 |
| Shots through several bots, and projectiles that bounce or home in (C-058) | 5 |
| Health for a hit or a kill (C-059) | 1 |
| Several spawn groups: Aimbeast can only wait for all bots (C-062) | 2 |
| Another speed of a bot in each direction | 72 |

## Aimbeast to KovaaKs

Of 300 scenarios from the Steam Workshop, the reports of 228 (76%) leave out nothing that affects how they play (2026-12-24).
Before, it was 38 of only 42 (90%). What the other 72 lose, where a scenario can be in several rows:

| What | Scenarios |
|---|---|
| Events of bots: mostly a jump, another speed or another direction after some time | 36 |
| Extra points for movement, distance or stops | 13 |
| Blocks that end the run or kill, and others that are not known | 10 |
| The order in which the bots appear | 6 |
| Every run scores 0, because nothing that gives points is converted | 5 |
| Events that take points or time away | 6 |
| Factors of the score, spawn points in their order, a setting that is not known | 5 |

- Not built yet: bots that leap or shoot, and scenario events that cycle through bots. Blinks at hits are converted
  (C-046), and so is a single bot that hops along spawn points in their order, which follows a path then (C-051).
- Not built yet: containers, which are blocks of a map with an event of their own, such as hiding after some time. 4 of the installed
  scenarios have them (2026-12-28), and the report counts them.
- Only close: directions of dashes that are drawn by weights, random ways and times of dashes, pushes up and stops,
  stops of random length, and the times at which a jetpack is on. Runs that end at a miss shoot projectiles that
  explode (C-064). Stops after blinks or turns come as often, but at other moments (C-065). Speeds that a timer or hits
  change become the mean speed (C-066, C-067). Turns ahead and back that follow turns to the sides get a timer of their
  own (C-068). Points that fade over the life of a bot become points for its health (C-069).
- Only close: the way of bots through the distance that they keep. KovaaKs turns them around by their times and not at the
  ends of the distance, so a search chooses both (C-038). In 64 of 959 scenarios from KovaaKs, the bots are clearly nearer or
  farther away than in the original. C-092 names them.
- No setting for it in KovaaKs, as far as is known: events that take time away, in 2 scenarios, and a factor for the friction of a
  stop, which 239 scenarios have (C-096).
- Only close: recorded movement, of which Aimbeast plays random parts, in 6 scenarios. It becomes random movement with
  similar times. In 4 of them, the option "Use recordings" has KovaaKs play the same parts from a second file (C-089). In CLOSE LONG STRAFES - S 15S and GROUND PLAZA, the bots keep a distance, which a recording would
  ignore, so they move at random with similar times. A recording that keeps the distance itself is planned.

## Planned next

In this order. The reports of testers are done (C-094 to C-099).

1. **Flying targets that helper bots push up or down** lose these pushes, in 14 scenarios. In 5 of them, a longer look for floors
   and ceilings would bring the target closer, but only a search finds how long (C-099). In TwisterTrack, the target already leaves
   its dome through the ceiling in some simulated runs.
2. **Points that a target takes on a path.** In VT Widepulse Entry, a waypoint, a teleporter and a zone make a target hurt the player.
   Its points stay lost, and the report says so (C-098).
3. **Jetpacks whose fuel only comes back on the ground**, such as in WALLHACK - Rinsphere. Their targets fly too high, because Aimbeast
   has no fuel (C-096, C-097). So do targets that can be killed, but live longer than their fuel lasts. ClusterXY loses its jetpack and flies too low.
4. **Spawn volumes that are equally likely.** KovaaKs chooses each spawn point or volume equally often. In Aimbeast, volumes with
   fewer points come up to 36% too rarely, in 24 of 71 scenarios with several places. The points should be repeated by the exact
   share, and the report should name what is left.

## What was never tried in a game

The rules are checked against the code of both games: functions of KovaaKs run in an emulator, and the
Blueprints of Aimbeast in an interpreter. Neither shows whether a game accepts a file, how bodies touch
walls, or how a map looks.
