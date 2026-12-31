# Features and their equivalents

This page lists the features and map objects of KovaaKs and Aimbeast, what stands for each one in the other trainer, and
how well AimPort converts it. The names are those that the editors and files of the games use, and `–` means that there
is nothing on that side. A number in brackets is how many of 1,887 checked KovaaKs scenarios have a note about that
row in their report. It does not say how much of the difference you will notice.

- **Same**: converted without a known difference.
- **Close**: approximated. The row says how.
- **Searched**: approximated, with settings that an automatic search has found. The row says what it looks for.
- **Left out**: missing in the conversion. "No setting" means that no equivalent is known, and "not built" means that
  AimPort cannot do it yet.

## Session and score

| KovaaKs | Aimbeast | KovaaKs → Aimbeast | Aimbeast → KovaaKs | How |
|---|---|---|---|---|
| `Timelimit`, `Timescale` | `TimeLimit`, `TimeScale`, `InfiniteTime?` | Close | Close | The limit is turned into real seconds, and Aimbeast drops fractions of a second. KovaaKs has no endless run, so it gets a very long limit. |
| `EndChallengeAfterKills` | `KillLimit` | Same | Same | |
| `EndChallengeAfterDamage`, `TimeRefilledByKill`, `ScoreLossPerDamageTaken`, `ScoreLossPerDeath` | – | Left out | – | No setting. One case is kept: a target that nobody shoots in time and that hurts the player with its death or just before costs points. (347, with other rules for the score) |
| `PlayerMaxLives` of 1 | `OnPlayerDeath` ends the session | Same | Same | More than one life is left out, because there is no setting. |
| `BotMaxLives` | – | Close | – | If each slot has one bot that either has a single life or never dies, nobody comes back, as in the original (3). Otherwise, all lives together become a kill limit if all are limited, and the limit is left out if not. (177, with other ways to end a run) |
| Shots that explode at a wall and end the run | `EndGameOnMiss?` | Close | Close | In Aimbeast, every miss counts, wherever it goes. In KovaaKs, the weapon shoots very fast projectiles, and a miss kills the player. (11) |
| `LockFOVRange` | `FixedHFOVRange?` | Same | Same | A range that is not given as a horizontal angle still counts as one. |
| `ScorePerKill`, `ScorePerHit`, `ScorePerDamage` | `ScorePerKill`, `ScorePerBodyHit`, `ScorePerHeadshot` | Close | Close | Points for damage become points for each hit, and points that are not whole are all multiplied by one number. From Aimbeast, headshots keep their own points if these fit the damage; otherwise they count as body hits (C-090). |
| `ScorePerTime` | Score multiplier `TIME REMAINING` | Close | Close | Finished runs rank in the same order, but the numbers differ. |
| `ScoreLossPerMiss` | Event for a miss with a points penalty | Close | Close | The score of Aimbeast never falls below 0. |
| `ScoreLossPerReload` | `ScorePenaltyPerWeaponReload` | Close | Close | The score of Aimbeast never falls below 0. (44) |
| `ScoreMultAccuracy` | Score multiplier `ACCURACY` | Same | Same | One multiplier of Aimbeast is a square root, so full accuracy takes both. |
| `OvershotProtectionTimer` | – | Left out | Same | KovaaKs does not count the misses of an automatic weapon right after a kill, and Aimbeast counts all of them. New KovaaKs files count all of them too. (21) |
| `ScoreMultDamageEfficiency`, `ScoreMultKillEfficiency` | Other score multipliers, `DivideByLifetime` | Left out | Left out | No setting in either direction. |
| `ScorePerDistance`, `MBSEnable` | `ScoringSystem` for distance or movement | Close | Left out | Aimbeast only counts the time at full speed. The way back is not built. (27 for distance, 23 for strafes) |
| `HeadshotOnly` | `OnlyHeadshot?` | Close | Close | One switch counts for all bots. Bots without a head take all hits. |
| – | Other `Events`, such as time taken away or a change of the bot | – | Left out | No setting for time that is taken away. Changing through a list of bots is not built. One case is close: points that fade while a bot lives become points for the health that it has left. |
| `TargetSizeBaseMultiplier`, `TimeDilationBaseMultiplier` | The size, the times and the speeds of each bot | Same | – | All targets are larger or smaller, faster or slower, as in "MASSIVE" or "80% Speed" versions. (78) |
| `IsTargetSizeActive`, `IsTimeDilationActive` | – | Left out | – | No setting for difficulty that adapts to the player. The score then also misses the factor for the mean size or speed. (8) |

## Player movement

| KovaaKs | Aimbeast | KovaaKs → Aimbeast | Aimbeast → KovaaKs | How |
|---|---|---|---|---|
| Speed, `MaxCrouchSpeed`, acceleration, friction, step height, `Gravity` | `MovSpeed`, `CrouchMovSpeed`, `GravityScale` and similar | Same | Close | KovaaKs has no `BrakingFriction`, so players from Aimbeast mostly stop a little later there. The gravity gets another number, because 1 pulls with 800 cm/s² in KovaaKs and with 1350 cm/s² in Aimbeast. So jumps are as high and as long as before. |
| Player who cannot walk | `DisablePlayerMovement?`, `MovSpeed` | Same | Same | The eyes are at the same place. Who can jump on the spot still can. |
| Eye height of a player who cannot walk | – | Close | – | Every Aimbeast player is 170 cm high. If the eyes would be too high, the player stands in a pit in the floor (45). You can untick that before you convert. Round and slanted floors stay closed. |
| Size and eye height of a player who can walk | – | Left out | Same | No setting: every Aimbeast player is 170 cm high. (413, with flight, speeds and a second weapon) |
| `JumpVelocity` | `JumpVelocity` | Close | Same | A random height becomes the highest one. The key must be pressed again for each jump. If a recording lets the player jump in place, a launch pad throws them up, each time to another height. |
| Pushes by bots, `BounceOffWalls` with a recording that moves the player | – | Close | – | Launch pads. They throw the player back at the walls, about as fast (4), or a bit to the side at a jump pad (1). A push away in one direction is left out (6). |
| Air jumps, flight, jetpack, `TerminalVelocity`, `StrafeSpeedMult`, `BackSpeedMult` | – | Left out | – | No setting for the player, who is equally fast in every direction. |
| Movement rules of older games, such as `EnableQuakeMovement`, and gliding by explosions | – | Close | – | The rules become a steady acceleration (2). Gliding becomes a steady speed that launch pads along the way give (2). |
| Steepest slope, always 44.8° | `MaxWalkableAngle` | Same | Left out | KovaaKs has no setting for it. |
| `MaxHealth`, `InvinciblePlayer` | `Health`, `Invincible?` | Same | Same | Health that comes back by itself or for hits and kills is left out: no setting. (1) |
| Recorded movement of the player, `PlaybackOnSpawn` | Possession, `EnablePossession?` | Close | Close | Aimbeast plays parts of the recording in a random order, and KovaaKs plays it the same way in each run. Walls only turn the player around in Aimbeast. Jumps come as often as in the recording, but at other moments, and all are equally high. (6 and 5) |
| – | `EnableLeap?` | – | Left out | Not built. |

## Weapons

| KovaaKs | Aimbeast | KovaaKs → Aimbeast | Aimbeast → KovaaKs | How |
|---|---|---|---|---|
| `Category`, `TimeBetweenShots`, `DamagePerShot`, `HeadshotMultiplier` | `WeaponCategory`, `FireRate`, `BodyDamage`, `HeadDamage` | Same | Same | Weapons that must be charged shoot at once. Bursts are left out: not built. |
| `ShotsPerClick` | `BulletsPerShot` | Close | Same | An automatic weapon with several bullets shoots one with all the damage. |
| `MaxHitscanRange`, less damage far away, `Pierces`, `BounceCount` | – | Left out | – | No setting: bullets go on forever and do the same damage everywhere (123). A shot stops at the first bot, and projectiles do not bounce. `BounceOffWorld` and `HomingProjectileAcceleration` do nothing in KovaaKs either. |
| `MagazineMax`, reload time | `AmmoCount`, `ReloadTime` | Same | Close | A random reload time becomes its mean. |
| `AmmoReloadedOnKill` | `RefillAmmoOnKill?`, `RefillAmmoOnHit?` | Close | Close | Aimbeast only puts back whole bullets, and KovaaKs only for kills. |
| Spread and random recoil, such as `MinRecoilUp` | `Spread`, `SpreadMoving`, `MinRecoilVerticalStrength` and similar | Close | Close | The spread is always as large as after many shots, a circle instead of a square, and the same while crouching. The recoil of each shot has the same range, but the view can move at another speed. |
| `UsePerShotRecoil`, `UsePerBulletSpread` | `RecoilType` with a pattern | Close | Left out | The view follows all or half of a pattern, without random recoil. The way back is not built. (8 with recoil patterns, 22 with either) |
| `CanAimDownSight` | Speed, spread and recoil in the sights | Close | Left out | The spread in the sights can differ. The way back is not built. |
| Several weapons, `AlsoShoot` | – | Left out | – | No setting: an Aimbeast player has one weapon. Two that always shoot together become one if that changes little. |
| Projectiles: speed, gravity, size | `ProjectileVelocity`, `ProjectileGravityScale` | Close | Same | A random speed becomes its mean. The gravity gets another number, like that of players. |
| Explosions of projectiles | `ProjectileSplashRange` | Close | Close | The same damage at any distance, and none to the player who shoots. (5 lose explosions that matter) |
| Aim assistance | – | Left out | – | Not built. |
| Knockback, `TaggingDuration`, `StunDuration` | `GroundKnockback`, `AirKnockback`, `SlowEnemyOnHit?` | Close | Close | Aimbeast pushes along the shot, equally hard for all bots. If a push would do more harm than none, hits do not push. After a slowdown, the speed comes back at once in Aimbeast and evenly in KovaaKs. |

## Bots: body and health

| KovaaKs | Aimbeast | KovaaKs → Aimbeast | Aimbeast → KovaaKs | How |
|---|---|---|---|---|
| Body `Spheroid` | Body `SPHERE` | Same | Same | |
| Body `Cuboid` | Body `BOX` | Same | Close | KovaaKs has one size for length and width. |
| Body `Cylindrical` | Body `CAPSULE`, `HUMAN` | Close | Close | Both have round ends, but the sides are round in Aimbeast, and eight flat ones in KovaaKs. A human body becomes a cylinder with a ball as its head, which look about as large (C-091). (568) |
| `MainBBHasHead` | Head of a capsule | Close | Close | Every body with a head becomes a capsule in Aimbeast. |
| `ProjBBType` and similar | – | Left out | – | No setting: projectiles and bullets hit the same body. |
| `MaxHealth`, `InvincibleBots`, negative `HealthRegenPerSec` | `Health`, `Invincible?`, `LifeTime` | Same | Same | Creators use health that runs out as a timer, so it becomes a life time. |
| Positive `HealthRegenPerSec` | `EnableHealthRegen?` | Close | Close | In Aimbeast, each hit stops it for 0.25 seconds. |
| Bots that kill themselves with an ability, `LOSReactKillBot` | – | Close | – | They get a life time from when they appear (2 with abilities that only take health, 2 with bots that die after they see the player). |
| Targets that fly at the player | `EnableSizeShifting?` | Searched | Left out | An invisible launch pad throws the target at the player if all targets fly straight and alike. Otherwise, the target grows in its place. The search looks for sizes and times that look about as large at each moment. The way back is not built. (28) |
| `DisableScoring` | Score multipliers of a bot, all 0 | Same | Same | Other factors for single bots are left out: not built. |

## Bots: movement

| KovaaKs | Aimbeast | KovaaKs → Aimbeast | Aimbeast → KovaaKs | How |
|---|---|---|---|---|
| Strafe times and pauses, such as `MinLRTimeChange` | Times and pauses for left, right, ahead and back | Same | Close | The same away from walls. In KovaaKs, directions always alternate, and there is no pause between ahead and back. Stops by chance, `CanIdle?`, are left out: not built. |
| First direction, such as `InitialRightMovementState` | Weights of the directions | Close | Close | The first direction of the first life can be random instead of fixed. (447) |
| Speed, acceleration, friction, `NoAiming` | `MovementSpeed` and similar, `LockRotationOnSpawn?` | Same | Close | KovaaKs has no `BrakingFriction`, so bots from Aimbeast mostly stop a little later there. (239, with players) |
| Another speed in each direction | – | Close | – | The bot gets one speed for all directions, so some are faster or slower than before. (72) |
| `DodgeProfileNames` with weights and times | Movement profiles, at most 10 | Close | Close | In Aimbeast, all profiles of a bot share flight, jumps and distance (130). The cooldown of a profile becomes a lower weight (1). |
| `AerialFriction` of players and bots | – | Close | – | More control in the air or a stronger acceleration, so that they turn around about as fast. Nothing slows down a character without a key. (338) |
| `TerminalVelocity`, `DragCoefficient` | `LimitTerminalVelocity?`, `MovementSpeed` | Close | Close | In KovaaKs, they brake a bot that is too fast in any direction, and in Aimbeast there is only a limit for falls. So an Aimbeast bot gets the speeds that it reaches in KovaaKs, but keeps its speed to the sides while it jumps or falls fast. (337) |
| `MinTargetDistance`, `MaxTargetDistance` | `DistanceFromPlayerMin`, `DistanceFromPlayerMax` | Searched | Searched | The search looks for both ends, and for the pauses in Aimbeast or the times ahead and back in KovaaKs, so that the bot is as often at each distance as before. (998) |
| Turns at walls, `BlockedMovementPercent` | `Wall Detection Range` | Searched | Close | AimPort tries how far from a wall the bot turns around. It mostly turns just before a wall in Aimbeast, and at the wall in KovaaKs. (1,063) |
| `BounceOffWalls` | – | Searched | – | Walls only stop the bot. AimPort tries wall ranges and more control in the air, so that it leaves walls about as fast. Where slanted walls throw the bot up, it turns around as soon as it touches a wall, and its jumps and its gravity are chosen so that it gets about as high. (122) |
| Helper bots that push a target up or down | Jetpack | Searched | – | The search looks for a jetpack that keeps the target at the same heights and speeds. The helper bots are gone. (211, with other jetpacks) A target that flies has no jetpack and loses these pushes. (14) |
| Helper bots that push a target to the side | `Wall Detection Range` | Searched | – | The helper bots become a look for walls: AimPort tries wall ranges and higher speeds, so that the target moves about as with the pushes. Some targets move more like before without a look for walls. (53) |
| Other bots that push bots, melee hits, shots of abilities | – | Left out | – | No setting. (123 with pushes, 9 with melee hits, 10 with shots) |
| Jumps, `JumpFrequency` | `JumpTimer`, `JumpChance` | Close | Close | About as many jumps, but at other moments. They are as high as before, also if each has a random height. An Aimbeast bot has either jumps in the air or a jetpack, but it can also jump off the ground beside a jetpack. Several jumps in a row are not built for KovaaKs. (111) |
| Jetpack, flight up and down, also along a slope | Jetpack, flight up and down | Close | Close | A flying bot rests between up and down for as long as in KovaaKs on average, and has its whole speed to the sides then. A jetpack is as strong and as fast, and it is on and off for as long on average, but at other times (211, with pushed targets). It never runs out of fuel in Aimbeast, so the jetpack of a target that nothing kills is on less often instead (21). Other targets can still fly higher than in KovaaKs. A jetpack without fuel is left out. In flight, an Aimbeast bot turns around before it reaches the floor or the ceiling. |
| Crouching, `CrouchOnGroundFrequency` | `CrouchChance` | Close | Close | As often and as long on average. Some bots get the mean of both speeds instead. (489) |
| Dashes, also at hits | `EnableBlink?`, `BlinkOnHit?` | Close | Close | All dashes are equally long and fast. At hits, they come at once and without a cooldown. (82, and 10 at hits) A second kind of dash is left out: no setting. (5) |
| Pushes up by a timer, pushes of a floating bot at hits | Event for a jump, or a leap | Close | Close | About as many pushes, at other moments. A floating bot drifts to the sides at hits, but not up or down (3). Other single pushes (about 6 play differently) and leaps of Aimbeast bots are left out: not built. |
| Stops, sprints and speeds that change by a timer | Events that stop a bot, or make it faster or slower | Close | Close | Each stop lasts for the mean time. Sprints and other changes become a steady speed that is as fast on average. (14 with sprints) |
| `StandStillUntilHurt` | Events for the speed at the start and at a hit | Close | Close | The bot may already jump or fly before the first hit. |
| `DamageReactionChangesDirection` | Event for a hit that changes the direction | Close | Close | Hits turn the bot around equally often, but at random and without a delay. (305, with other reactions to hits) |
| `TargetStrafeOverride`, going back to the spawn point at the sight of the player | – | Left out | – | No setting: the bot keeps its own strafes instead of following those of the player (21), and does not go back (3). |
| Path between two waypoints | `Containers`, an invisible block that moves | Same | – | A bot that nobody can kill stands on an invisible block that glides from one end of the line to the other, in step with the original at every frame rate. If somebody can kill it, it moves to and fro by itself, with a small curve at each end. (11) |
| Round path of three or more waypoints | `Containers`, an invisible block that moves | Close | – | The bot stands on an invisible block that moves along its path, at the same pace at every frame rate (7). It moves on ten times a second and rests a moment in between. If its bot appears inside of a wall, invisible launch pads at the bends carry it instead (1). If you kill a bot on a block, the next one waits at the start until the block comes by again. |
| Several spawn points with a straight path each | several bots with a direction each | Close | – | There is a bot for each direction, exactly as many as the paths have (10). It stays on its path for as long as it lives. In 3 of them, two targets may appear inside each other for a moment, because Aimbeast would else keep a new one waiting until another one is shot. |
| Paths that take turns or do not come back, waits at waypoints | – | Left out | – | No setting. (4 with such paths, 4 maps with waits) |
| Recorded movement, `PlaybackProfile` | Recorded movement | Close | Close | In Aimbeast, recordings that stop the bot are converted, and those that start when the bot appears (`PlaybackOnSpawn`): it plays their parts in a random order, without jumps. Others are left out. In KovaaKs, the bot moves at random with similar times. With the option "Use recordings", it repeats the same parts in another order, but does not turn around at walls, and the scenario has a second file, `.bin`, which belongs next to it. The option does nothing for a bot that keeps a distance. |
| Bots that shoot at the player | `CanShoot?` | Close | Left out | The bot shoots at once, and hits always or with a guessed chance of 35% (3). Shots at other bots are left out (16). The way back is not built. |

## Spawning

Notes about where and when bots appear are in the reports of 902 scenarios.

| KovaaKs | Aimbeast | KovaaKs → Aimbeast | Aimbeast → KovaaKs | How |
|---|---|---|---|---|
| `SpawnPoint` | Spawn points of the player and the bots | Close | Close | Aimbeast uses one point for the player, and all points for bots are equally likely. Points inside a block are moved for KovaaKs. |
| `SpawnVolume` | – | Close | – | A grid of spawn points in the same area. |
| `PermittedCharacterProfiles` | Groups of spawn points | Same | Same | Each kind of bot keeps its own points. |
| `MinRespawnDelay`, `MaxRespawnDelay`, `UseMinimumRespawnTime`, `RespawnAnimationDuration` | `CustomSpawnDelay` | Close | Close | All Aimbeast bots share one delay, wait one after the other, and always come back. The time in which a bot of KovaaKs is still hidden is part of it if there is one bot at a time. |
| `BlockedSpawnRadius`, `BlockSpawnFOV` | `SpawnOverlapProtection` settings | Close | Close | Aimbeast has one radius for all bots. New bots keep away from where the last one died, not from where the player looks. With `InvertBlockedSpawn`, bots that never die appear in front of the player as in KovaaKs, and others appear anywhere. Only the narrowest side of the box of Aimbeast is kept for KovaaKs. |
| Bot slots and `Bot Rotation Profile` | `Bots`, `BotsWeight`, `SpawnInOrderBots?` | Close | Close | If each place has a bot of its own, whoever you shoot comes back there as the same kind, for up to 4 kinds and a player who cannot walk. Hidden spawn points and an event do that. Otherwise, Aimbeast chooses a bot for every spawn, so the number of each kind varies. If each place has a list of targets in order, each still goes through its own list, whatever you hit first, as long as the targets stand still and only differ in size. Hidden teleporters above the map do that, so do not delete them in the editor. If you only restart a run, the lists go on where the last run ended. To begin them anew, go to the main menu and start the scenario from there. All places wait for the mean of the respawn delays. |
| `SpawnGroup` | `Enable Spawn Bots Threshold?` | Close | Close | Bots come back together if all share one group (3), also in KovaaKs if Aimbeast waits until none is left. Several groups are left out: no setting (2). |

## Map shapes

Notes about invisible walls, walls that only stop shots, and round shapes are in the reports of 698 scenarios.

| KovaaKs | Aimbeast | KovaaKs → Aimbeast | Aimbeast → KovaaKs | How |
|---|---|---|---|---|
| `Cube` | Cubes, walls and platforms | Same | Same | |
| Ramps, wedges, corners, pyramids, straight stairs | Angle blocks | Same | Same | Built from triangular blocks, cut cubes or boxes. |
| `Cylinder`, `Sphere`, `Cone`, `Concave` and curved ramps | Cylinders, spheres, cones and rounded platforms | Same | Same | |
| `Tube`, `Pipe`, `Torus`, `Dome`, spiral stairs, drawings, bodies with many corners | Tubes and rings | Close | Close | Built from simpler shapes or thin boxes that differ a little. |
| `Clip`, `FullClip` | Invisible blocks | Close | Same | Shots pass invisible blocks in Aimbeast. Only boxes can be invisible, so other shapes are built from several. |
| `WeaponClip` | – | Left out | – | No setting for walls that only stop shots. |
| `DefaultNoCollision` | – | Close | – | Everything visible in Aimbeast is solid. The object becomes a wall, or is left out where it would stop shots at bots. |
| – | Containers, unknown blocks and mirrored angle blocks | – | Left out | Not built. Mirrored boxes and round blocks are the same as others. |

## Props and decorations

| KovaaKs | Aimbeast | KovaaKs → Aimbeast | Aimbeast → KovaaKs | How |
|---|---|---|---|---|
| Props, such as crates, columns, fences, trees and rocks | – | Close | – | Built from simple shapes (93, with bent pipes, spiral stairs and large bodies). Props that stop nothing are solid in Aimbeast. At the player and close in front of bots, they are left out (8). |
| `TextLabel` | – | Left out | – | No equivalent. (1) |
| Wall | `Image Planes` | – | Close | A picture becomes a plain wall, because it is solid in Aimbeast. |

## Zones and special objects

| KovaaKs | Aimbeast | KovaaKs → Aimbeast | Aimbeast → KovaaKs | How |
|---|---|---|---|---|
| `JumpPad` | Launch pads | Close | Close | An Aimbeast pad cannot aim at a point, so several smaller ones share the place. A KovaaKs pad has no random speed and must throw up. |
| `Teleporter` without a delay | Teleporters | Same | Close | In KovaaKs, only the first way out is used, and whoever leaves it stands still. |
| `Teleporter` with a delay, `Hurt` that only takes some health of the player | – | Left out | – | No setting. (11, with shared launch pads) |
| `Hurt` that kills the player | `Kill_Block`, `End_Game_Block` | Close | Left out | The zone is visible in Aimbeast. If the player only has one life, it ends the run. The way back is not built. |
| Bots that throw the player into a teleporter | A container that is gone at a number of kills | Close | – | The player stands on an invisible trapdoor above a teleporter, and falls at the kill before. It only works if a single bot is there at a time, all come in order, and the player is locked in at that place. (1) |
| `Hurt` that kills bots | – | Close | – | The bots die after the time in which the zone would kill them on average, wherever they are. |
| `Water` | – | Close | – | A block without waves. (4) |

## Looks and light

| KovaaKs | Aimbeast | KovaaKs → Aimbeast | Aimbeast → KovaaKs | How |
|---|---|---|---|---|
| Materials and colours of the map, colours and models of bots, weapon models | The same | Left out | Left out | Not built. The new map has plain materials. |
| Light, sky, effects, sounds, hit markers | – | Left out | – | Not built. |

## What is searched, and why

Most settings are calculated. For some movements, no formula gives a good result, because the two games work in
different ways and many settings act on each other. There, AimPort tries many settings, works out how the bot moves with
each of them, and keeps those that come closest to the original. Three kinds of search do this.

**A genetic search.** It keeps a group of candidates, each with its own settings. A new candidate is mixed from one of
the group, one of the best ones and the difference between two others, and only a part of its numbers changes. It takes
the place of the old one if it is better. This method is called differential evolution. It always starts from the same
random numbers, so the same scenario gives the same result. Three parts use it:

- **Targets that helper bots push up and down.** Aimbeast has no such pushes, so one jetpack must do the work of the
  jetpack and the pushes. The search changes up to 14 settings, such as the force, the times on and off, the gravity
  and the distance to the floor and the ceiling. It compares how often the target is at each height and speed, how long
  and how far it moves up and down, and how much time it spends near the floor and the ceiling.
- **The distance that a bot keeps to the player.** An Aimbeast bot that has once left its distance goes from one end to
  the other, whatever its own times are. The search changes both ends and the pauses. It compares where the bot is, how
  fast it moves, how far it goes and how long it stays near the ends. If a wall is in the way, it searches again in the room of
  the bot. The other way round, a KovaaKs bot turns around by its times, so the search changes both ends and these times.
- **Launch pads along a path.** The bot must stay on its path with a low frame rate and with a high one. If it leaves the
  path at 60, 144 or 240 frames per second, the search changes how early the pads stand before a bend, and how far
  inward they push.

**A fixed list of tries.** This is used for turns at walls, for bots that walls throw back, and for pushes to the side.
AimPort plays every combination from a list of wall ranges, speeds and amounts of control in the air. It compares how
long the bot goes each way and where it is. The best ones are played again with other random numbers, and then once more
in the whole map as the player sees it: how often the bot turns, and how far and how fast it moves across the view. This
is not a genetic search, because nothing is mixed.

**A search in small steps.** This is used for targets that fly at the player. Aimbeast bots can grow, so the target
grows instead. AimPort changes one size or time after the other in smaller and smaller steps, until the target looks about
as large as the original at each moment. This is not a genetic search either.

If a search finds nothing better, the settings from the formula stay. A bot then keeps its usual wall range or does not
turn around at walls. A path that works neither with a block that moves nor with launch pads is left out,
and the report says so. The quick level skips the searches for jetpacks, distances and walls. The thorough level tries
more settings, and plays both bots by all rules of their games when it chooses how a new Aimbeast bot turns around at walls and keeps
its distance. That can take a minute or more, and was only compared with the originals in part.

A search only finds what it measures. A bot can have the right speeds and distances and still feel different.

## What no table can show

- **How exact a row is was judged without playing.** The statuses come from the files and the code of the games, and from
  simulations of both. If a rule was read wrongly, the table is wrong too.
- **Most conversions were never played in the games.** Only a few were. Whether a game accepts a file, how bodies touch
  walls and how a map looks can only be seen there.
- **Small differences add up.** A scenario with five close rows can feel less like the original than one with a single
  row left out. All but 44 of the 1,888 KovaaKs scenarios have at least one approximation.
- **Aimbeast to KovaaKs is checked less.** Only 42 scenarios from the Steam Workshop were available for it.

The report of each conversion names what was approximated or left out in that scenario. It says more about a single
scenario than this page.
