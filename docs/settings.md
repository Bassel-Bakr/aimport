# Settings

What the settings of both games are called and what they do. Each has a name in the files, which the report uses, and most
have another one in the editor of the game. A name with a heading in front of it, such as "Score per... Kill", is the label
"Kill" below the heading "Score per...". `–` means that the editor has no name for it.

## KovaaKs: Scenario

| In the files | In the game | What it does |
|---|---|---|
| `Timelimit` | Time Limit | Seconds until the run ends. They pass at the speed of "Time Scale". |
| `Timescale` | Time Scale | Speed of the whole game. 1 is normal, 0.5 is half as fast. |
| `TimeRefilledByKill` | Time Regained per Kill | Seconds that each kill adds to the clock. |
| `EndChallengeAfterKills` | End after Num Kills | Ends the run after this many kills. 0 switches it off. |
| `EndChallengeAfterDamage` | End after Damage Amount | Ends the run after this much damage. 0 switches it off. |
| `IsChallenge` | Challenge | Whether the scenario is a run with a time limit and a score. |
| `PlayerProfile` | Player Characters | The character of the player. |
| `PlayerCharacters` | Player Characters | All characters that the player can have. |
| `PlayerTeam` | – | The team of the player. |
| `PlayerMaxLives` | Player: Lives | How often the player can die before the run ends. 0 is without a limit. |
| `InvinciblePlayer` | Player: Invincible | The player loses no health. |
| `AddedBots` | Bots | The bots of the scenario, one for each place. |
| `BotCharacters` | – | The characters of all bots. The game makes this list from the bots. |
| `BotTeams` | – | The team of each bot. |
| `BotMaxLives` | – | How often each bot comes back. 0 is without a limit. |
| `InvincibleBots` | Bots: Invincible | The bots lose no health. |
| `MapName` | Map | The file of the map. |
| `MapScale` | Map Scale | Makes the whole map larger or smaller. |
| `LockFOVRange` | Lock Hipfire FOV | Keeps the field of view of the player within a range. |
| `LockedFOVMin`, `LockedFOVMax` | Locked Hipfire FOV Range | The smallest and the largest field of view for "Lock Hipfire FOV". |
| `LockedFOVScale` | FOV Measurements | How the angles of "Locked Hipfire FOV Range" are measured. |
| `OvershotProtectionTimer` | Overshot Protection Timer | Shots of an automatic weapon in this time after a kill do not count as misses. In seconds. |
| `BlockCheats` | Disable... Cheats | Switches the aimbot and the triggerbot off. |

## KovaaKs: Score

| In the files | In the game | What it does |
|---|---|---|
| `ScorePerKill` | Score per... Kill | Points for each kill. |
| `ScorePerHit` | Score per... Hit | Points for each bullet that hits. |
| `ScorePerDamage` | Score per... Damage | Points for each point of damage. |
| `EnableOverDamage` | Score per... Enable Over Damage | Damage beyond the health that a bot has left also gives points. |
| `ScorePerMidairDirect` | Score per... Midair Direct | Points for a projectile that hits a bot in the air. |
| `ScorePerAnyDirect` | Score per... Any Direct | Points for a projectile that hits a bot. |
| `ScorePerTime` | Score per... Time Left | Points for each second that is left when the run ends early. |
| `ScorePerDistance` | Score per... Distance Traveled | Points for the way that the player moves. |
| `MaxDistanceTraveledScore` | Score per... Distance Score Max | The most points that "Distance Traveled" can give. 0 is without a limit. |
| `DistanceScoreCondition` | Score per... Distance Condition | Which way of moving counts for "Distance Traveled", for example only strafes against those of the target. |
| `ScoreLossPerDamageTaken` | Score loss per... Damage Taken | Points lost for each point of damage that the player takes. |
| `ScoreLossPerDeath` | Score loss per... Death | Points lost when the player dies. |
| `ScoreLossPerMiss` | Score loss per... Miss | Points lost for each miss. |
| `ScoreLossPerReload` | Score loss per... Reload | Points lost for each reload. |
| `ScoreLossPerMidairDirected` | Score loss per... Midair Directed | Points lost when a projectile hits the player in the air. |
| `ScoreLossPerAnyDirected` | Score loss per... Any Directed | Points lost when a projectile hits the player. |
| `ScoreMultAccuracy` | Final Score Multipliers: Accuracy | Multiplies the score by the share of shots that hit. |
| `MultSqrtAcc` | Final Score Multipliers: Square Root Accuracy | Multiplies the score by the square root of the accuracy, so misses cost less. |
| `ScoreMultDamageEfficiency` | Final Score Multipliers: Damage Efficiency | Multiplies the score by the share of the possible damage. |
| `MultSqrtDamageEff` | Final Score Multipliers: Square Root Dmg Efficiency | Multiplies the score by the square root of the damage efficiency. |
| `ScoreMultKillEfficiency` | Final Score Multipliers: Kill Efficiency | Multiplies the score by the share of kills among kills and own deaths. |
| `ScoreToWin` | Score to Win | A score to reach. Runs do not end at it. |
| `MBSEnable` | MBS Enable | Movement-based scoring: gives points for strafes from one side to the other in a rhythm. |
| `MBSTime1`, `MBSTime2`, `MBSTime3` | MBS Time | The lengths of a strafe, in seconds, at which the next factor of "MBS Mult" begins. |
| `MBSTime1Mult`, `MBSTime2Mult`, `MBSTime3Mult` | MBS Mult | The factors for the points of a strafe. Its length decides which one counts. |
| `MBSFBInstead` | MBS Forward/Back Instead | Counts moves ahead and back instead of left and right. |
| `MBSRequireEnemyAlive` | MBS Req Enemy Alive | Strafes only count while a bot is alive. |
| `MaxMBSScore` | MBS Score Max | The most points that movement-based scoring can give. |

## KovaaKs: Adaptive difficulty

| In the files | In the game | What it does |
|---|---|---|
| `IsTargetSizeActive` | – | Makes the targets smaller when the player does well, and larger when not. |
| `IsTimeDilationActive` | – | Makes the targets faster when the player does well, and slower when not. |
| `TargetSizeBaseMultiplier` | – | The factor for the size of the targets at the start. |
| `MinTargetSizeMultiplier`, `MaxTargetSizeMultiplier` | – | The smallest and the largest factor for the size. |
| `TimeDilationBaseMultiplier` | – | The factor for the speed of the targets at the start. |
| `MinTargetSpeedMultiplier`, `MaxTargetSpeedMultiplier` | – | The smallest and the largest factor for the speed. |
| `TimeDilationType` | – | What becomes faster or slower. Known scenarios only have the targets here. |
| `PerformanceMetricType` | – | What counts as doing well: accuracy, kills per second or damage efficiency. |
| `PerformanceTarget` | – | The value that the game compares the player with. |
| `AdjustmentRate` | – | How much a factor changes at once. |
| `AdjustmentInterval` | – | How often the factors change. |
| `IsHeightLocked` | – | Belongs to the adaptive difficulty. What it locks is not confirmed. |

## KovaaKs: Display

| In the files | In the game | What it does |
|---|---|---|
| `BlockProjectilePredictors` | Disable... Projectile Predictors | Hides the marks for where to aim with projectiles. |
| `BlockHealthbars` | Disable... Health Bars | Hides the health bars of the bots. |
| `BlockHitMarkers` | Disable... Hit Markers | Hides the marks at the crosshair for a hit. |
| `BlockHitSounds` | Disable... Hit Sounds | Hits make no sound. |
| `BlockMissSounds` | Disable... Miss Sounds | Misses make no sound. |
| `BlockFCT` | Disable... Floating Combat Text | Hides the numbers for the damage. |

## KovaaKs: Description

| In the files | In the game | What it does |
|---|---|---|
| `Name` | Scenario Name | The name of the scenario. |
| `Description` | Description | What the creator says about the scenario. |
| `DifficultyTag` | Difficulty | How hard the creator finds it, from 1 to 5. |
| `AimTypeTag` | Aim Type | The kind of aiming for the search, such as clicking or tracking. |
| `AimSubTypeTag` | Aim Sub Type | A closer description of the aim type, such as static or smoothness. |
| `AimTypeFlicking` | Flicking | Marks a scenario for flicks. |
| `AimTypeProjectile` | – | Marks a scenario with projectiles. |
| `AimTypePlayerMovement` | – | Marks a scenario in which the player moves. |
| `SearchTags` | Tags | Words for the search. |
| `GameTag` | – | The game that the scenario is meant for. |
| `WeaponHeroTag` | – | The weapon or hero that the scenario is meant for. |
| `AuthorsTag` | – | Who made the scenario. |
| `GameVersion` | – | The version of the game that saved the scenario. |
| `ScenarioVersion` | – | The version of the file format. |

## KovaaKs: Character

| In the files | In the game | What it does |
|---|---|---|
| `MaxHealth` | Health | The health at the start of a life. |
| `HealthRegenPerSec` | Health Regen Per Sec | Health that comes back each second. A negative number takes it away. |
| `HeadshotOnly` | Headshot Only | Only hits on the head do damage. |
| `MainBBType` | Main Bounding Box: Bounding Box Type | The shape of the body that shots hit: a cylinder, a ball or a box. |
| `MainBBHeight`, `MainBBRadius` | Main Bounding Box: Proportions | The height and the radius of the body. |
| `MainBBHasHead` | Main Bounding Box: Has Head | Whether the body has a head. |
| `MainBBHeadRadius` | Main Bounding Box: Proportions | The radius of the head. |
| `ProjBBType` | Bounding Box Type | The shape of the body that projectiles hit. |
| `MinRespawnDelay` | Min Respawn Delay | The shortest time until the character is back after its death, in seconds. |
| `MaxRespawnDelay` | Max Respawn Delay | The longest time until the character is back after its death, in seconds. |
| `BlockedSpawnRadius` | Blocked Self Spawn Radius | The character avoids spawn points with others this close to them. |
| `BlockSpawnFOV` | Block Other Spawn FOV | Bots avoid spawn points that the player aims at, within this angle. |
| `WeaponProfileNames` | Weapon 1 to Weapon 8 | The weapons of the character. |
| `MaxSpeed` | Run Speed | How fast the character runs. |
| `Acceleration` | Walking Acceleration | How fast the character gets to its speed. |
| `MaxCrouchSpeed` | Crouch Speed | How fast the character is while it crouches. |
| `StrafeSpeedMult` | Strafe Speed Multiplier | A factor for the speed to the left and to the right. |
| `BackSpeedMult` | Back Speed Multiplier | A factor for the speed back. |
| `AerialFriction` | Aerial Friction | How fast the character slows down to its run speed in the air. |
| `Gravity` | Gravity Scale | How strongly the character is pulled down. 1 is normal. |
| `JumpVelocity` | Jump Velocity | How fast the character leaves the ground when it jumps. |
| `TerminalVelocity` | Terminal Velocity | The highest speed of the character, also while it falls. |
| `BounceOffWalls` | Bounce Off Walls | The character bounces off walls instead of stopping at them. |
| `EnableQuakeMovement` | Enable Quake/Source Movement | Moves the character by the rules of Quake. |

## KovaaKs: Bot

| In the files | In the game | What it does |
|---|---|---|
| `CharacterProfile` | Character Profile | The character of the bot: its body, health and speed. |
| `DodgeProfileNames` | Dodge Profile | The movements of the bot. |
| `DodgeProfileWeights` | – | How often each movement is chosen, compared with the others. |
| `DodgeProfileMinChangeTime`, `DodgeProfileMaxChangeTime` | Change Dodge Profile Time | How long a movement lasts, in seconds. |
| `StandStillUntilHurt` | Stand Still Until Hurt | The bot does not move before its first hit. |
| `SpawnGroup` | Spawn Group | Bots with the same number, above 1, only come back when all of them are dead. |
| `DisableScoring` | Disable Scoring | Shots, hits and kills on this bot do not count for the score. |
| `NoAiming` | No Aiming/Shooting | The bot neither aims nor shoots. |

## KovaaKs: Dodge profile

| In the files | In the game | What it does |
|---|---|---|
| `MinLRTimeChange`, `MaxLRTimeChange` | Toggle L/R Time | How long the bot moves to one side before it turns, in seconds. |
| `MinFBTimeChange`, `MaxFBTimeChange` | Toggle F/B Time | How long the bot moves ahead or back before it turns, in seconds. |
| `LeftStrafeTimeMult`, `RightStrafeTimeMult` | Strafe Time Multiplier | A factor for the times to the left and to the right. |
| `StrafeSwapMinPause`, `StrafeSwapMaxPause` | Strafe Swap Pause | How long the bot stops when it turns, in seconds. |
| `InitialRightMovementState` | Initial Strafe | The first direction: left, right or random. |
| `MinTargetDistance`, `MaxTargetDistance` | Target Distance | Outside of these distances from the player, the bot moves ahead or back to return. |
| `TargetStrafeOverride` | Target Strafe Reaction | What the bot does when the player strafes: nothing, the same or the opposite. |
| `DamageReactionChangesDirection` | Damage Reaction: Taking Damage Toggles L/R | A hit makes the bot strafe to the other side. |
| `BlockedMovementPercent` | Blocked Movement Checks: Speed Percent | Below this share of its speed, for example at a wall, the bot turns. |
| `LOSReactKillBot` | Line of Sight Reactions: LOS Reaction Kill Bot | The bot dies after it sees the player. |
| `JumpFrequency` | Jump Frequency | The share of the time in which the bot holds the jump key. |
| `CrouchOnGroundFrequency` | Crouching Frequency | The share of the time in which the bot crouches on the ground. |
| `PlaybackProfile` | Dodge Playback | A recorded movement that the bot repeats. |

## KovaaKs: Weapon

| In the files | In the game | What it does |
|---|---|---|
| `Type` | Type | Hitscan hits at once. A projectile needs time to arrive. |
| `Category` | Category | Whether a held key shoots on, shoots once, or charges a shot. |
| `DamagePerShot` | Damage Per Shot | The damage of each bullet. |
| `HeadshotMultiplier` | Headshot Factor | A factor for the damage of a hit on the head. |
| `ShotsPerClick` | Bullets Per Click | How many bullets a shot has. |
| `TimeBetweenShots` | Time Between Shots | The shortest time from one shot to the next, in seconds. |
| `MaxHitscanRange` | Max Hitscan Range | How far shots reach. |
| `Pierces` | Piercing | Shots go through a bot and can hit the next one. |
| `MagazineMax` | Magazine Max | How many shots fit into the magazine. |
| `ReloadTimeFromEmpty` | Empty Reload Time | How long it takes to reload an empty magazine, in seconds. |
| `AmmoReloadedOnKill` | Ammo Reloaded Per Kill | Shots that a kill puts back into the magazine. |
| `MinRecoilUp` | Vertical Recoil | The smallest angle that a shot moves the view up. |
| `UsePerShotRecoil` | Use Per Shot Recoil | The recoil follows a pattern, with its own angle for each shot. |
| `UsePerBulletSpread` | Use Per Bullet Spread | Each bullet of a shot goes to a fixed place around the crosshair. |
| `CanAimDownSight` | Can Aim Down Sight | The player can zoom in. |
| `AlsoShoot` | Weapon Profiles | Other weapons that shoot together with this one. |
| `TaggingDuration` | Tagging Duration | How long a hit slows the bot down, in seconds. |
| `StunDuration` | Stun Duration | How long a hit stops the bot from doing anything, in seconds. |
| `BounceOffWorld` | Bounce Off World | Projectiles bounce off walls. |
| `HomingProjectileAcceleration` | Homing Acceleration | How strongly projectiles fly toward a target. 0 is not at all. |

## Aimbeast: Scenario

| In the files | In the game | What it does |
|---|---|---|
| `ScenarioType` | Scenario Type | Clicking, tracking or switching, for the lists of the game. |
| `Difficulty` | Difficulty | How hard the creator finds it, for the lists of the game. |
| `GameVersion` | – | The version of the game that saved the scenario. |
| `CharacterProfile` | Character Profile | The character of the player. |
| `TimeLimit` | Time Limit | Real seconds until the run ends, whatever "Time Scale" is. |
| `InfiniteTime?` | Infinite Time | The run has no time limit. |
| `TimeScale` | Time Scale | Speed of the whole game. 1 is normal, 0.5 is half as fast. |
| `GravityMultiplier` | Gravity Multiplier | A factor for the gravity of the player. |
| `KillLimit?`, `KillLimit` | Kill Limit | Ends the run after this many kills. |
| `EndGameOnMiss?` | End Game on Miss | Ends the run after some misses. |
| `OnPlayerDeath` | On Player Death | What happens when the player dies: a new life or the end of the run. |
| `OnlyHeadshot?` | Only Headshot | Only hits on the head do damage. |
| `DisablePlayerMovement?` | Disable Player Movement | The player cannot move. |
| `DisableThirdPerson?` | Disable Third Person | The player cannot see the own character from behind. |
| `RandomizeInitialPlayerSpawnPoint` | Randomize Initial Player Spawn Point | The player starts at a random spawn point. |
| `FixedHFOVRange?`, `HFOVRangeMin`, `HFOVRangeMax` | Fixed HFOV Range | Keeps the horizontal field of view of the player within a range. |
| `Map` | Map | The map of the scenario. |
| `Events` | Events | Things that happen after a time, a kill, a hit or a miss, such as extra points. |

## Aimbeast: Score

| In the files | In the game | What it does |
|---|---|---|
| `ScoringSystem` | Scoring System | What gives points besides hits and kills, such as the way that the player moves. |
| `ScorePerKill` | Score per Kill | Points for each kill. |
| `DivideByLifetime` | Divide by Lifetime (Score per Kill) | Divides the points for a kill by the time that the bot was alive. |
| `ScorePerBodyHit` | Score per Body Hit | Points for each hit on the body. |
| `ScorePerHeadshot` | Score per Headshot | Points for each hit on the head. |
| `PrimaryScoreMultiplier` | Primary Score Multiplier | What the score is multiplied by at the end, such as the accuracy. |
| `SecondaryScoreMultiplier` | Secondary Score Multiplier | A second multiplier, on top of the primary one. |

## Aimbeast: Spawns

| In the files | In the game | What it does |
|---|---|---|
| `Bots` | Bot Profiles | The kinds of bots of the scenario. |
| `BotsWeight` | Bot Profiles: Weight | How often each kind is chosen, compared with the others. |
| `BotsGroups` | Bot Profiles: ID | Which spawn points each kind uses. |
| `BotNumber` | Bot Number | How many bots are there at once. |
| `SpawningSystem` | Spawning System | Whether bots come one after the other or all at once. |
| `CustomSpawnDelay?`, `CustomSpawnDelay`, `CustomSpawnDelayMax` | Spawn Delay (Min / Max) | The time until the next bot appears, in seconds. All bots share it. |
| `SkipFirstSpawnDelay?` | Skip First Spawn Delay | The first bot appears without a delay. |
| `Enable Spawn Bots Threshold?` | Spawn Bots Threshold | New bots only appear when no more than this many are left. |
| `SpawnInOrderID?` | Spawn in Order (Spawn ID) | Bots use the spawn points in their order instead of at random. |
| `SpawnInOrderBots?` | Spawn in Order (Bot Profiles) | The kinds of bots appear in their order instead of at random. |
| `CycleBotProfiles?` | Cycle Bot Profiles | Each kind of bot appears once before one repeats. |
| `OnBotCycleFinished` | On Bot Cycle Finished | What happens when each kind was there once: the next round or the end of the run. |
| `SpawnCollisionHandling` | Spawn Collision Handling | What happens when something is in the way of a new bot. |
| `DisableSpawnOverlapProtection?` | Disable Spawn Overlap Protection | Bots may appear where another one is or has just been. |
| `SpawnOverlapProtectionTime` | Protection Time | How long a spawn point stays blocked after it was used, in seconds. |
| `SpawnOverlapProtectionRadius` | Protection Sphere Radius | How far around a used spawn point others are blocked. |

## Aimbeast: Characters and bots

| In the files | In the game | What it does |
|---|---|---|
| `Health` | Health | The health at the start of a life. |
| `Invincible?` | Invincible | It loses no health. |
| `LifeTime` | Life Time | The bot disappears after this many seconds. |
| `EnableHealthRegen?` | Enable Health Regen | The bot gets health back over time. |
| `MovSpeed` | Movement Speed | How fast the player runs. |
| `CrouchMovSpeed` | Crouch Movement Speed | How fast the player is while crouching. |
| `MovementSpeed` | Movement Speed | How fast the bot moves. |
| `JumpVelocity` | Jump Velocity | The speed of a jump. |
| `GravityScale` | Gravity Scale | How strong the pull down is. 1 is normal. |
| `MaxWalkableAngle` | Max Walkable Floor Angle | The steepest floor to walk on, in degrees. |
| `LimitTerminalVelocity?` | Limit Terminal Velocity | Limits how fast the bot falls. |
| `EnableLeap?` | Enable Leap / Blink Ability | The player can leap or blink. |
| `EnablePossession?` | Enable Possession | Switches the possession ability of the player on. |
| `BotType` | Bot Type | The shape of the bot: a ball, a box, a capsule or a human. |
| `EnableSizeShifting?` | Enable Size Shifting | The bot changes its size while it lives. |
| `DistanceFromPlayerMin`, `DistanceFromPlayerMax` | Keep Distance From Player (MIN/MAX) | The bot stays between these distances from the player. |
| `LockRotationOnSpawn?` | Lock Rotation On Spawn | The bot does not turn to the player. |
| `Wall Detection Range` | Wall Detection Range | How far from a wall the bot turns around. Each direction has its own range. |
| `EnableBlink?` | Enable Blink | The bot can dash. |
| `BlinkOnHit?` | Blink on Hit | The bot dashes when it is hit. |
| `CanShoot?` | Can Shoot | The bot shoots. |

## Aimbeast: Movement profile

| In the files | In the game | What it does |
|---|---|---|
| `CanIdle?` | Can Idle | The bot sometimes stands still. |
| `JumpTimer` | Jump Timer | The time between two chances to jump, in seconds. |
| `JumpChance` | Jump Chance | How likely each chance becomes a jump. |
| `CrouchChance` | Crouch Chance | How likely the bot crouches each time "Crouch Timer" ends. |

## Aimbeast: Weapon

| In the files | In the game | What it does |
|---|---|---|
| `WeaponType` | Weapon Type | Hitscan hits at once. A projectile needs time to arrive. |
| `WeaponCategory` | Weapon Category | Whether a held key shoots on or only once. |
| `FireRate` | Fire Rate (RPM) | Shots per minute. |
| `BulletsPerShot` | Bullets Per Shot | How many bullets a shot has. |
| `BodyDamage` | Body Damage | The damage of a hit on the body. |
| `HeadDamage` | Head Damage | The damage of a hit on the head. |
| `AmmoCount` | Ammo Count | How many shots fit into the magazine. |
| `ReloadTime` | Reload Time (MIN/MAX) | How long it takes to reload, in seconds. |
| `RefillAmmoOnKill?` | Refill Full Ammo on Kill | A kill fills the magazine. |
| `RefillAmmoOnHit?` | Refill Full Ammo on Hit | A hit fills the magazine. |
| `Spread` | Spread | How far bullets can miss the crosshair while the player stands. |
| `SpreadMoving` | Spread (Moving) | How far bullets can miss the crosshair while the player moves. |
| `RecoilType` | Recoil Type | Whether the recoil is random or follows a pattern. |
| `MinRecoilVerticalStrength` | Vertical Strength (MIN/MAX) | The smallest random recoil up. |
| `ProjectileVelocity` | Projectile Velocity | How fast projectiles fly. |
| `ProjectileGravityScale` | Projectile Gravity Scale | How strongly projectiles are pulled down. 0 is not at all. |
| `ProjectileSplashRange` | Projectile Splash Range | How far around a projectile its explosion does damage. |
| `GroundKnockback` | Ground Knockback | How hard a hit pushes a bot on the ground. |
| `AirKnockback` | Air Knockback | How hard a hit pushes a bot in the air. |
| `SlowEnemyOnHit?` | Slow Enemy on Hit | A hit slows the bot down for a while. |
