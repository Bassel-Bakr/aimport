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
| A weapon with which a bot lifts itself, the "smooth jump weapon" of Whisphere and Wheirdsphere 67 Radius. The bot stays on the ground (C-048) | 8, with other shots of abilities | 6 |
| Adaptive difficulty, put off by the user on 2026-12-23, because Aimbeast has no setting for it (C-086) | 8 | 8 |

A second weapon to choose comes last of all.

### Built, but only close

| What | Scenarios |
|---|---|
| Heights of targets that helpers push and that are always at the limit for their whole speed (C-103), such as in VT Raw Control Intermediate S5: the original has its heights within 870 cm, and the new one within 490 (16 runs of 40 s). A longer search and a wider range for the gravity do not change that. It is open whether the search weighs the heights too little (`heights_look.weights`), or whether a jetpack of Aimbeast cannot have these heights and these speeds together | 10 |
| Jetpacks and jumps that stand in for the pushes of helpers, for targets that one shot kills: the search for them compares endless lives of 60 s, so the first moments count too little (C-010). In Pasu Revosect, the target only falls in its first second, with 218 cm/s on average, but the new one already jumps, with 315 cm/s | not counted yet |
| Eyes of a player without gravity who begins near a floor (C-021): the conversion puts them where the player appears. KovaaKs lets a new life begin by walking, so a floor within `StepUpHeight` below the feet carries the player after all, and a body in the floor is pushed out of it (0x1410458c0, 0x142b3f7f0). In B180 Voltaic, the eyes rest 68 cm lower than they begin. In the simulation, 74 players come down by more than 5 cm like that, and 55 go up. The conversion does not know that yet | 129 |
| Lives of bots (`BotMaxLives`) that end in some slots, if a slot has more than one life or a list of bots, or if bots without a limit can die: they always come back (C-125). Slots with one life beside helpers that are left out do not count either, which no installed scenario has | 26 |
| Pushes of other bots to the side: walls turn the target around farther away, some are faster (C-045) | 53 |
| Pushes of other bots up or down: the search for the jetpack gets the heights and the speed up and down closer in most scenarios (10% off in the middle, 38% with the formula alone), but not in AmareRawControl Easy, cloverRawControl, Leisphere Easy Small & Slow, VT Pasu Novice S5, its Tracking version and WhisphereRawControl Larger + Slowed. The formula would be closer there | 6 of 90 |
| Sprints of bots become a steady speed (C-047) | 14 |
| One speed stands for the jumps of a bot, its jumps in the air and its pushes up. SmoothBot Perfected and its Easier version leave the floor 14 and 16 times a minute instead of 16 and 18 times, and are about as high as in KovaaKs (C-034) | 2 |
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
| Hollow domes that a whole ball cannot stand for are built from 96 flat plates. Right beside such a wall, and where the view just passes one, up to a tenth of the view is closer or farther away: REVENGE - LinearClick and ControlTrack (C-060) | 43, 2 of them visibly |
| Water is a block without waves (C-060) | 4 |
| Text labels are left out (C-060) | 1 |
| A player whom zones throw about in a tunnel starts beside its walls and not in them, because every player of Aimbeast is 52 cm wide: Anti-Centering, 54 cm to the side (C-041) | 3 |
| A player who starts in the middle of a prop stands on top of it, because the body of 170 cm has no room there: a version of 1w2ts reload with a large cookie as its floor, with the eyes 225 cm higher (C-021) | 1 |
| Pushes of floating bots at hits: they drift to the sides, but not up or down (C-061) | 3 |
| Jumps of bots of Aimbeast whose target floats above their body: the target stays at its height (C-012) | 2 |
| Bots of one spawn group come back together, if all bots share the group (C-062) | 3 |
| Points for distance only count the time at full speed (C-050) | 27 |
| Points for strafes come while a strafe lasts, and its time only counts at full speed (C-050) | 23 |
| Paths between two waypoints become a movement to and fro. The bot always turns around at the same places, and one of KovaaKs now and then flies past its waypoint (C-051) | 21 |
| If somebody can kill such a bot, its sides move up to 3 frames later than its flight. So each turn is a narrow curve, about 6 cm wide at 240 frames per second and 24 cm at 60. The line does not wander any more. Bots that nobody can kill glide on a block instead, exactly along their line (C-051, C-073) | 12 |
| Some bots that fly along a slope between walls still leave it: one slope of tamAngleSmoothness Extra Small & Slow Horizontal and of Multi Angle Smoothness, and those of Frog House Smooth and Fireworks Reverse (C-073) | 4 |
| Paths round more waypoints lead over an invisible block that carries the bot, which is 1.5 times as fast and rests in between, ten times a second (C-051) | 7 |
| Paths whose bot appears inside of a wall become tracks of launch pads, partly nearer or farther away (C-052) | 1 |
| Paths of bots that somebody can kill go round and round on such a block if launch pads do not work: after a kill, the next bot waits until it comes by again (C-051) | 0 |
| Targets that fly at the player grow in their place instead (C-044) | 28 |
| Turns at walls: bots look for them on their sides, or have the times that they really have (C-039) | 1,063 |
| Walls that throw bots back in the air only stop them (C-042) | 122 |
| The first direction of the first life is random for bots that die (C-040) | 447 |
| How bots keep their distance to the player: other ends and pauses bring them close (C-038) | 998 |
| Where and when bots appear | 902 |
| Invisible walls, walls that only stop shots, round shapes | 698 |
| Cylinders of KovaaKs have eight flat sides, and capsules of Aimbeast a round one | 568 |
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
| Melee hits of bots on the player or on other bots (C-048 says why the weapon of a bot does not stand in for them yet) | 13 |
| Shots of abilities of bots, unless a bot only kills itself with them (C-048) | 10 |
| A second dash of a bot, because a bot blinks in only one way (C-046) | 5 |
| Conditions for the points for distance, and points for strafes besides those for distance (C-050) | 12 |
| Paths of bots that take turns, such as the Flow Fix Osu sliders, and paths that do not come back (C-051) | 4 |
| Waits at waypoints (C-051) | 4 maps |
| Weapons that make a bot faster while it holds them (`MaxSpeedModifier`), such as in VAI 1 Grandmaster Accel, where it is 1.35 times as fast for most of the time. The report does not say so yet | not counted yet |
| Bots that fly straight up or down leave their body at their spawn point in Aimbeast. If it could keep all others away, nothing blocks spawn points, and two targets may appear inside each other (C-027) | 3 |
| Bots that follow the strafes of a player who can move: they keep their own ones (C-054) | 21 |
| Bots that go back to their spawn point at the sight of the player (C-054) | 3 |
| Speed up that walls which lean give a bot: Aimbeast never lifts a body along a wall, so stronger jumps or less gravity make up for the height (C-042) | not counted yet |
| New bots of Aimbeast only begin to move 0.15 s after they appear (docs/app.md), and those of KovaaKs at once. No setting changes that. So a target that is shot after 1 s is up to 20% slower on average, such as in Multi-directional Tracking, and as fast as in the source once it moves | most with targets that die soon |
| Bots that appear in a wall: in VT Penta Bounce Advanced S5, they jitter by about 5 cm for up to 0.2 s until Aimbeast has pushed them out, which KovaaKs does not do | not counted yet |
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
  (C-046), and so is a single bot that hops along spawn points in their order, which follows a path then (C-051). A bot that stands on a block that moves is not read as one with a path yet.
- Every run scores 0 in DMR, NTEC, OBEYA and OBIR, because only hits on the head give points there. KovaaKs gives the same points for a hit wherever it lands and only tells the head by its damage (`HeadshotMultiplier`),
  which is the same for the body here. More damage for the head would kill sooner.
- Only a kill puts bullets back in KovaaKs (C-019). In AIR HOCKEY 360 (NORESET) and TRM APEX ARENA - MID DODGE CLICK each hit fills the magazine, but the bots never die. So the player has to reload after 4 and 6 shots, also if all of them hit.
- The reader stops at 1,000 bots of a scenario, and the report says so. AIMBOOSTER lists 2,001, but each waits 0.2 s, so at most 300 come in its 60 s.
- Bots on slopes begin 26 to 37 cm beside where they do in DMR, NTEC, OBEYA, OBIR and both COLBY 45 AP. The conversion looks for room with the whole body above the ground, but Aimbeast with half of it in the ground, so it also moves aside there (C-063). For the
  same reason, one of the 61 spawn points of AIMBOTZ_INFERNO_B SITE lets no bot appear in Aimbeast, but in the conversion it does.
- In GRIDSHOT 5X5 - STATIC - DYN SIZE, the target in the middle of the grid begins in a small ball and is 13 cm nearer to the player than in the original, who stands 13 m away (C-063) **[played in the simulation]**. The game pushes it out with the triangles of its ball, which has 64 sides,
  and the conversion with a ball of 16 sides. With triangles of the ball of 16 sides, it is at the same place as now, so the rounder ball makes the difference **[inferred]**.
- Not converted yet: containers, which are blocks of a map with an event of their own, such as hiding after some time. They only work when a scenario of Aimbeast is played. 4 of the installed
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
  similar times. In 4 of them, the choice "Let bots repeat the recording" has KovaaKs play the same parts from a second file (C-089). In CLOSE LONG STRAFES - S 15S and GROUND PLAZA, the bots keep a distance, which a recording would
  ignore, so they move at random with similar times. A recording that keeps the distance itself is planned.

## Simulation of KovaaKs

How bodies move follows the code of the game (docs/game-functions.md). These parts are missing or only close:

- **Without the installed game**, which the browser version only has after somebody has chosen its archive (docs/web.md), some things are only close, because they are only in the files of the game (docs/porting-followup.md, C-113). The page says so.
  - **Props.** In the game, 170 props are full bodies, many of them with slanted sides, and 20 are triangles. The 1,484 parts of the simulation follow what a player sees, and only 16 of them are a body of the game.
  - **Blocks that are thinner than 1 cm**, if they are a prop or a convex body that is no cube, such as `Ramp`, `CornerA` and `QuadPyramid`, are 1 cm thick. All other blocks are as thin as in the game.
  - **Corners of slanted full bodies.** Where more than three sides of `CornerA`, `CornerB` or a prop meet, or several ways out are equally short, the order of the sides decides. The simulation takes its own order.
  - **Which diagonal divides a side with four corners** of a brush such as `Cylinder` or `StairsA` into two triangles. The simulation always begins at its first corner, and about half of these sides are the other way round. That only changes how far the middle line of a
    capsule is pushed out that is already in the side.
  - **More than 64 triangles at once.** The game only looks at 64 triangles that a body touches, and at 64 places where it does. The simulation takes all, because it does not know which ones come first. That also holds for blocks of old maps and those with a mesh of their own (`procedural`),
    whose trees the game builds when it loads the map.
- **The radius of a head that a profile leaves out** (`MainBBHeadRadius`, and `ProjBBHeadRadius` for projectiles) is 45 cm here, and nothing shows where that number is from. The code of the game has 44 (0x140d08460). For a profile in a file, the asset `ProfileDefaults` can replace that (C-027), but nobody
  has that asset at hand, and the notes on it do not name this setting. If 44 is right, the eyes of such characters are 1 cm too high, and their capsules 2 cm. A character without any profile has 44 here too.
- **Balls are no balls in the game** (C-114). The usual body of a target is a convex body with 254 sides, whose sides are 0.8 to 3.2% nearer to its middle than those of a real ball. AimPort knows it from the files of the installed game. Without these, shots hit a real ball, and 2.3% of the lines
  that hit it would miss in the game. The same goes for heads. The models `Stylized Shape`, `Ghost`, `Mummy` and `Witch` have other bodies too, and there the page says so.
- **Hits on the model of a character** (`MeshHitDetection`, C-110) need the files of the installed game, which the browser version only has after somebody has chosen them (docs/web.md). AimPort reads the files of KovaaKs 3.9.16.
  An update that changes how these are built takes the hits away until AimPort knows the new form. Files that somebody has added to the game do not count.

### What KovaaKs does not decide the same way each time

The same scenario never plays exactly alike twice in KovaaKs, because these things do not follow from the scenario and the rules alone. The simulation has the same rules, and chooses one way for each of them. They are to be looked at again when the simulation
is finished.

| What | In KovaaKs | In the simulation |
|---|---|---|
| A bot that floats, or flies without its view deciding, whose `BlockedMovementPercent` is 1, at exactly its highest speed (15 files) | the last bit of its speed is rounded as the game cuts it to the highest one, so it can be below that and turn around | it is never below that speed. On the ground, and for bots that fly by their view, the rounding is the same as in the game (C-039) |
| Chance, such as where a bot appears, when it turns around and how far a shot spreads | other random numbers in each run | the same chances, with numbers that come from a seed, so a run can be repeated |
| Where a player stands who has no spawn point | where the last scenario has left him, or far above the map and hidden if it is the first one after the menu | always far above the map and hidden, so he does nothing (C-107) |
| Frame rate | reckons once in each frame, so 144 and 360 frames per second give slightly different ways | always as at 240 frames per second (`beat` in `constants/kovaaks.json`) |
| Several characters in one explosion | the shooter comes first, and the order of the others depends on where everybody was in earlier frames (C-109) | the shooter, and then the others in the order in which they were made |
| Two blocks that a body meets at the same time | the order is known, but it can also depend on where the characters were in an earlier frame, and on how many frames the game has drawn since it loaded the map (C-109) | the order that the map alone gives |
| Which other bot a bot sees first | the order in which they were made in the first run, and in later ones it depends on what was cleaned up before (C-108) | always as in the first run |
| Whether the first bots live before the player in a frame | depends on how long Steam takes to answer for the leaderboard, on the countdown and the input lag in the settings of the player, and on what the level has seen before (C-107) | the player comes first, as if the run began right after the menu, until the recording of a bot takes a place before him |
| How long the player's first pause of `HealthRegenDelay` still lasts as a run begins, and when his health takes its steps of 0.1 s | it begins with the level and goes on while no menu pauses the game: in free play, in the countdown that he has set, and while Steam answers. In later runs it is mostly over. An ability that he has used just before still needs its time too (C-107) | it begins with the run, as right after the menu, and he has used nothing before |
| What was played in the level before | the places of its bots, zones and abilities in the queue are free, and the next ones take them in the opposite order. Timers can go on, and the player keeps his weapon in the hands, the jumps that he has left and the wait of his jetpack (C-107). If the game does not know the name of his model, he also keeps the mesh of his last one (C-110) | nothing: the level has just opened with this scenario as the last one that he played |
| A new try of the same scenario | he gets one new place and not three, and his health is not filled once more after `RespawnAnimationDuration` (C-107) | always the first run |
| A rotation that names a bot that is not there | from that name on, the game reads memory that it has not filled (C-107) | the body stays as it was in its last life |
| Settings of the player that show more or less | `HideGibs` takes away the body after a death, `FloatingCombatText` shows up to ten numbers unless the scenario has `BlockFCT`, and `DecalTime` leaves marks on walls. Each of these takes places in the queue or gives them back, which can change the order of recordings and projectiles (C-107) | as the game sets them at first (`DefaultUserSettings.json`): no bodies and no numbers. Marks on walls are left out on purpose, although a new installation has them for 5 s (`DecalTime`, 0x141088900): every player can change that, so no scenario depends on it. The same holds for all other settings of the player, such as `SubtickMouseInput` |
| Old maps with `MapScale` 0 | a spawn point or a target without `position` stands 3340 cm below all others in versions up to 2.4 (0x141119b50, 0x141119c60) | it stands with all others at one point. No installed scenario has that |
| Cut blocks | the game joins no corners (0x1409d8f60). An index of -1 stays as it is, and what the engine does with it is not known | corners closer than 0.01 cm are one, and -1 is the first corner |
| Last digits of KovaaKs | the recoil of a charged shot (0x141097810, 0x140d0ced0), its share while crouching and aiming (0x141093e80), the curve by which it comes (0x142bdb4d0) and the misses of bots (0x141028aa0) are worked out in another order of steps, with 32 bits after each | the same formulas, but another order. Nothing is known that this decides |
| The clock that weapons and zones of KovaaKs ask | it goes on since the level was loaded, with 32 bits (0x142d51f10), so its last digits differ in each run | it begins at 0 with the run |
| An entry without a file, if the scenario has a character `Default` with a weapon | the game reads the chances of its weapons from nowhere, and probably ends (0x14102ab90) | it goes on |
| Models that the player chooses for others | his settings can give bots and himself another model, unless the scenario is a challenge with `DisableCharacterSkinOverrides` (0x141068790). That one also decides whether they leave a body as they die: one with bones does, `None` and the others made of shapes do not. A body takes places in the queue (C-107) | the models of the scenario |
| How the player opens the level | by the sandbox and by any later choice, his weapons live after his controller, so a shot goes by the view of the same frame. By a tile on the start page, they live before it, and a held trigger shoots by the view after the last frame. Then there are also no bots of free play that give their places away (C-107) | by the sandbox, the big button of the menu |
| What was out of the picture for over a second | the graphics card says what is hidden behind something, and the quality of the shadows also counts. Such a model keeps its last pose (C-111) | what is in the picture counts as drawn, also behind something |
| Several new abilities of a bot that becomes another one | their order can change, because projectiles and effects share the free places (C-107) | the order of the scenario |
| Boxes of old maps that are mirrored | their three edges make a turn by a formula that only fits edges that are not mirrored (0x1411161a0, 0x14094ba30), so the box can stand in another direction | the box as it is drawn |
| `InitialRightMovementState` and the three others like it | also take a name with that of its list and `::` before it, and `List_MAX` (0x14175b7e0) | take only the plain names |
| The camera behind a player | follows only turns of more than 0.0001 degrees (0x142af8400) | follows each turn. The check of numbers does not know constants that are written like this one |
| The score | is added up in an order that was not followed to the end (0x141297d80) | has another order, so its last digit can differ |
| Score that needs the distance to the bot that was hit last, after the last life of that bot | the bot is forgotten when the engine cleans up, which is after more than 60 real seconds and begins to count before the run (C-107) | the bot counts until the next hit |

## Planned next

In this order. The reports of testers are done (C-094 to C-099).

1. **Flying targets that helper bots push up or down** lose these pushes, in 14 scenarios. In 5 of them, a longer look for floors
   and ceilings would bring the target closer, but only a search finds how long (C-099). In TwisterTrack, the target already leaves
   its dome through the ceiling in some simulated runs.
2. **Points that a target takes on a path.** In VT Widepulse Entry, a waypoint, a teleporter and a zone make a target hurt the player.
   Its points stay lost, and the report says so (C-098).
3. **Jetpacks whose fuel only comes back on the ground**, such as in WALLHACK - Rinsphere. Their targets fly too high, because Aimbeast
   has no fuel (C-096, C-097). So do targets that can be killed, but live longer than their fuel lasts. ClusterXY loses its jetpack and flies too low.
4. **Targets that one shot kills, under the pushes of helpers** (C-010, Pasu Revosect). No file says how long a target lives, so the search must not take a number for that. It could compare both bots by the time since
   they appeared: where they are in each moment of a life, from the first frame on, instead of one distribution over a whole minute. Then the start counts as itself, however long a player lets them live. The
   heights of all runs are already there for each 0.2 s, so only the comparison changes (`core/physics/src/heights/look.rs`). It is not known yet how that changes targets that nobody can kill.

## Simplified bots that still decide something

Some settings of a new bot are found by playing it and the original many times. Both should move by the rules of their games there, because small differences add up. In one scenario, a bot that drifted
outward by 1.8 cm per second less than in the game got a wrong setting (C-084).

**Only thorough conversions do that so far**, and only where walls and distances of new Aimbeast bots are decided. A usual conversion plays both in a simpler way, because the rules of the games take too long: about 50 µs for each of the 240 frames
of a second, for the new bot and for the original. "e1se Reflex Smoothness", with a single bot, needs 19.7 s of processor time that way, and 0.7 s without. That is 27 times as long. To become the usual way, a frame has to get about ten times faster, or the choice has to need fewer of them.
The largest part, about a third of the time, goes to the question how far a body is from the corners of the blocks around it.

These places play simplified bots in all conversions, in the order in which they should be changed. This is known from reading the code. How much closer each change brings conversions was not measured.

| What is decided | What is simplified |
|---|---|
| From Aimbeast to KovaaKs: the ends of the distance that a bot keeps, also when walls ahead of it or behind it turn it around | Both bots move by the neutral rules that both games share, with 60 frames per second. |
| Which choices for walls are compared at the end, if a bot has more than six, and in which direction a slow bot begins | A quick search with 60 frames per second, in a flat outline of the room. |
| Which distances are compared at the end | A quick search without walls, with 60 frames per second. It also does not know heights. |
| The jetpack of a bot that others push up and down | Only its height is played, without its way to the sides. |
| The times between the jumps of a bot | They come from random numbers alone, without a body that jumps. |

## Simulation of Aimbeast

- **Flat feet on flat floors.** With `UseFlatBaseForFloorsChecks?`, which is off in all bots that were looked at, the bottom of the box of a bot and a floor can touch in many points at once. The
  one that the engine takes decides whether the edge of a floor still carries the bot. It moves the box against one triangle of the mesh of a block after the other, in the order of the
  tree of that mesh, and takes the point that its search for the closest points ends with (0x142b4fdc0 without the exact sweep of PhysX, then 0x180101ef0, 0x18010f390 and 0x180054210 in
  `PhysX3Common_x64`). The simulation only knows the sides of a block and not its triangles, so it takes the nearest two points that it finds.
- **Room at spawn points.** All spawn points of the installed scenarios whose bots have their files beside them were compared with the library of the game and its own meshes
  (2026-12-28, bots of the kind BOX and pictures left out). Of 83,170 points in scenarios that ask for room, 27 in 5 scenarios differ. In VAL ASCENT [A] DEFENSE STRAFE, only the game finds room at 2 of 53 points. At the others, the place is 0.3 cm away, and 3.7 cm at one of them. That comes from how
  the sides of wedges and round blocks are cut into triangles, which only the files of the game tell.
- **Bots of the kind HUMAN** are hit as capsules. The game takes 17 capsules on the bones of their mesh, which move with its animation.
- **What the score sees.** The timer that shows hits, kills, deaths and the present move to the score keeps the length of the frame in which the game has read the settings of the player (`UpdatePlayerStats`, `AB_C_Trainer` 42806 to 42858). With frames
  of another length, or with one of another length then, it comes in other frames. The simulation takes the length of its own frames, 1/240 s, and lets the timer begin with the run, so what the score sees can be one frame older or newer than in the game. The game itself does not decide that in the same way each time.
- **Timers with the same end.** Their places in the heap of the engine decide, which depend on all timers of the game, also those of its menus and sounds, and on how long its frames were. The simulation has the same heap for all timers of a run, but not
  for the others. So of two timers that end at the very same time, another one can come first.
- **Who comes first in a frame.** The engine goes through a set of all that has a step in a frame, place by place, and what is switched on takes the place that became free last (0x143077c80, 0x14306a100, 0x1409e2ec0, 0x143073960). So whether the controller of the player comes before those of the bots,
  and which of two time lines comes first, depends on what the level has switched off before, and can change from one run to the next. Here the player comes first, then the bots in the order of their list. That decides who moves and takes a step of their own first.
- **Deaths without an end.** An event `ON DESTROY` that does `DESTROY` takes the dead bot away once more, and so on as long as its chance wants that. If one always comes, or if the chances of all such events of a bot add up to more than 1, that need not come to
  an end. The engine has no limit for such calls (0x14151fbc0, 0x14150d840), so the game would run out of memory for them and close **[inferred]**. Here, one that always comes takes the dead bot away no more, and the others come as often as in the runs that the game gets through ("Events that end a life" in docs/app.md). An `ON DESTROY` that always does `END MATCH` has no end either ("Ends inside of ends" in docs/app.md).
- **Directions without an end.** With `EnableMovement/FlyDodgeCooldown` and `EnableJoinDirectionsBelowCooldown`, new directions on both level axes can bring each other forward again and again. If nothing can end that, the game closes with a full stack **[inferred]**, and here it stops ("How bots of
  Aimbeast follow their directions" in docs/app.md).
- **The last bit of a way.** A time line, a flight and a jetpack go straight to their goal once less than 0.0001 is left (0x141294639), and `EASE` curves at 0.00001 from either end (0x142d45190). Both numbers are only in the
  machine code, where the check of numbers cannot look them up, so they are left out. With an acceleration below 0, a flight leaves its goal here, but not in the game.
- **Weights below 0** for the directions of leaps and blinks only drop out in the game if they are exactly 0, so one below 0 moves the ranges of the others (`GetDirectionFromMap` 6880 to 7041). Here it drops out too, which can
  lead to another direction. The rule for it needs numbers that the check of numbers cannot look up.
- **Files that are missing.** The game does not start a scenario without a file that it needs: the map, the character, a bot, or a weapon or a movement profile that one of them uses. Nobody can play such a scenario here either, and the page says which files these are (docs/app.md, "Files that are missing"). Two things are left: a name that leads out of the folder of its kind, such as `../Maps/Room`, is not looked for, so the
  file counts as a new one, and a damaged file that the game would still open counts as a new one, if AimPort cannot read it. Conversions still take a new file for each one that is missing, and their report names it.
- **Routines** can give a scenario another time limit, kill limit and factors for the score (`Main_GI` 20116 to 22086). Only scenarios are played here.
- **A bot with an unknown `BotType`.** The game hides all parts of it and reads nothing about its size, so it keeps the kind and the sizes that the same body had in its last life (`LoadBotModel` 950 to 1239). In the first one, it has those of the class: it is of the kind HUMAN and moves as a capsule with a radius of 40 cm and a height of 180 cm (`CollisionCylinder` in the template of `AB_M_BOT`), and shots meet all parts of all kinds at once with the sizes
  of their templates, also the capsules on the bones of the human model. Where these are is not known, so this is not built. Here, such a bot is a capsule in all lives.
- **Where bots of the kind HUMAN look from.** The game begins their looks at marks on the skeleton of their model: `Left`, `Right`, `Forward`, `Back`, `Up` and `Down` of `Mesh` (`Get Wall Detection Vectors New` 432 to 3491, `Check Ceiling Clearance` 94, `Check Floor Clearance` 75). The mesh `Char_arena_rigged`
  lists none, and its skeleton is not among the files that were read, so nobody knows where they are or whether they are there at all. If one is missing, its look begins at the feet, where the model has its place **[inferred]**.
  Here, these looks begin 23 cm from the middle to the sides, ahead and back, 81 cm below it, and at the top of the head, times `HumanBodyScale` and all changes of the size. **None of this has a source in the game.** 23 cm and 162 cm are the cylinder that looks as large as the model in a conversion to KovaaKs
  (C-091), in `human_radius` and `human_height` of the constants of Aimbeast, and the head is the ball from the same place. They decide when such a bot turns away from walls, from a floor and from a ceiling, also as it flies and blinks, whether it has room for a jump, and when its jetpack starts and stops. In files
  before version 1.9, they also decide how far it looks.
- **Room of more than 10,000 cm.** The line with which the game looks for room above and below a bot is 10,000 cm long, and nothing on it counts as enough room (`Check Ceiling Clearance` 378 and 774, `Check Floor Clearance` 315 and 711). Here, the line has no end. So with a jump or a jetpack that wants
  more room than that, a wall that is farther away than 10,000 cm but closer than what the bot wants stops it only here. The check of numbers cannot look up this length.
- **Bots of the kind HUMAN do not shoot**, and balls of bots aim at the middle of the player and not at a bone of the back (`AB_Projectile` 7599 to 7717). In first person, that bone (`spine_03`) stays 44.05 cm above the middle: 129.05 cm in the first frame of `Rifle_Idle`, and the mesh is 85 cm below the middle (`AB_C_Trainer.defaults.txt` 219). In third person it is 42.10 to 45.63 cm. The number is in no text of the folder `decompiled`, so the check of numbers cannot look it up (docs/constants.md), and the simulation still aims at the middle. A ball that falls so strongly that it only reaches `R` along the ground really gets `sqrt(R² - 2 * R * 44.05)` far, such as 252 cm instead of 300.
- **`SWITCH WEAPON` in the middle of an event.** The game gives the player the other weapon at once, and one that holds the trigger can shoot before the rest of the event happens (`Execute Event` 1643 in `AI_Spawner_Manager`, `Override Weapon` 4329 in `AB_C_Trainer`). Here, all of the event still happens first if it comes from a bot
  that goes away while all move, while it grows or because the player dies, or from the begin of a run. The same goes once a shot brings the `SWITCH WEAPON` again that it comes from ("Another weapon in the middle of an event" in docs/app.md).
- **Keys that are pressed and let go between two frames.** The score of the game counts each press of a key to move in its order (`AB_C_Trainer` 1423 to 1470 and 2849 to 2888). The simulation only knows which keys are held at the
  end of a frame.
- **What rays of bots hit.** Their looks and their shots without a flight pass the capsule of the player, which only overlaps with them, and end at the boxes and capsules on the bones of the player's model (`AB_C_Trainer`,
  `CollisionCylinder` and `CharacterMesh0`). Here, the capsule stops them, so a ray that just misses the model hits.
- **Destroyed bots in the list of those that wait** (docs/app.md). If the number of bots gets smaller, the game takes each destroyed bot off that list on its own. Once the engine has cleared its memory, they are all the same empty place **[inferred]**, and then all of them go away together (`Array_RemoveItem` at 1701). When it does that depends on what the
  game did before, so nobody knows it. Here, they are always empty places. So after two such destroyed bots, one smaller number can take away more wasted tries than in the game.
- **Spawn points of a destroyed bot.** A bot that an event destroys in the middle of its end closes spawn points once more after that (`Disable Bot` 409 in `AB_M_BOT`). With `BOT LIFETIME`, the game then counts one bot too few at each point that it kept closed (`Disable Spawn` 339 to 538), so such a point stays closed for good if another bot closes it before it is open again (`AI_Spawn` 25 and 1133). Here, it closes them only once.
- **Small things about touches.** The game leaves out a step of a container of up to 0.0004 cm, which counts here. Which part or bot comes first if a ball touches several at once is not known: here it is the body before the head,
  and then the first bot of the list. A ball that begins deep inside of a bot hits it at once here. By the triangles of the bot, it would probably fly out in the game **[inferred]**.
- **A run that begins again.** The app plays what Aimbeast keeps for it (docs/app.md). These parts of it are not as in the game:
  - A bot that still lives and finds no room for another life goes on with its old one (docs/app.md). Of the new file, it only gets the body here. In the game, it also takes the angles of its places ahead and back from it, its next swap of a movement profile reads the profiles of the new file, its flying target
    begins at the height of that, and all rules that depend on the version of its file are the oldest ones, because it has no file any more (`Respawn Bot At Location & Initiate` 722 to 850 and 2669).
- **The keys to crouch.** The game lets the player hold the key or switch with it (`CrouchMethod`, `AB_C_Trainer` 16406 and 19839). That is a setting of the player and not of a scenario, and crouches in the same way. The page only knows holding.

## What was never tried in a game

The rules are checked against the code of both games: functions of KovaaKs run in an emulator, and the
Blueprints of Aimbeast in an interpreter. Neither shows whether a game accepts a file, how bodies touch
walls, or how a map looks.
