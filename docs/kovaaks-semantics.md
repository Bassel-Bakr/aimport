# KovaaK's `.sce` gameplay semantics (probe)

Targeted, time-boxed probe of the installed KovaaK's game files to ground the `.sce` -> Aimbeast
mapping. Evidence tags: **[V]** verified from a game file or tool output (source cited), **[I]**
inferred from names / docs / observed usage, **[U]** unknown.

## 1. What was accessible

**Install path correction.** The pak is at
`C:\Program Files (x86)\Steam\steamapps\common\FPSAimTrainer\FPSAimTrainer\Content\Paks\FPSAimTrainer-WindowsNoEditor.pak`
(note the doubled `FPSAimTrainer` folder). `repak list` over it returns 70,297 entries and is fast
(<1 min); the pak is plain UE4 cooked data (ObjectVersion 522, i.e. 4.27), unencrypted.

**Tools that worked.**
- `repak get <pak> <path>` piped through bash redirection (PowerShell `>` corrupts binary to UTF-16).
- `scripts/uasset_dump.ps1` (name tables / imports / exports) in
  `D:\Projects\aimbeast-reverse-engineer\scripts`.
- `UAssetGUI.exe tojson <in.uasset> <out.json> VER_UE4_27` only after setting
  `DOTNET_ROLL_FORWARD=LatestMajor` (the exe targets .NET 8; only .NET 9/10 are installed). With
  that env var it converts cleanly. `UAssetGUI.exe --help` opens GUI windows (kill them); the CLI
  takes subcommands (`tojson`, `fromjson`).
- `notes/kovaaks-exe-strings.txt` (315k lines, extracted earlier) contains the exe's FName pool. The
  **complete native UStruct field lists and enum value blocks in declaration order** live there as
  contiguous runs (lines ~236860–237620 and enum blocks at 236466, 237206–237335, 248333, 249184, 249644).

**Key finding: scenario logic is native C++, not Blueprint.** Imports of the scenario assets point at
`/Script/KovaaKProfileModels`, `/Script/KovaaKCoreModels`, `/Script/GameSkillsTrainer`. The pak
contains only data structs/tables for scenarios plus two thin Blueprints (`FirstPersonGameMode`,
`KovGameState`) whose logic is not about `.sce` fields. So **no Blueprint bytecode decompilation**
was useful/needed; UAssetGUI + `kismet_pretty.py` is available if ever needed, but the gameplay code
is in the shipping exe.

**Assets extracted and read (to `%TEMP%\kov-probe`, deleted).**

| asset | export | content |
|---|---|---|
| `FirstPersonBP/Blueprints/Scenarios/ChallengeProfile.uasset` | `UserDefinedStruct` | 30 props; mirrors `.sce` ChallengeProfile; nested `ScoringProfile`, `AdaptiveDifficultyProfile`; **CDO defaults** |
| `.../ScoringProfile.uasset` | `UserDefinedStruct` | 32 props (all score/time/MBS/distance fields) + **CDO defaults** |
| `.../Score.uasset` | `UserDefinedStruct` | 23 props: run-result record (`Score`, `DamageDone`, `KillCount`, `Mids...`, `Accuracy`, `MBS`, `DistanceTraveled`, `StatFile`, ...) |
| `.../CachedWorkshopData.uasset` | `UserDefinedStruct` | `ScenarioTags`, `ScenarioIsChallenge`, `Hash`, `OtherValidHashes` |
| `.../ScenarioTags.uasset` | `UserDefinedStruct` | metadata tags (Game/WeaponHero/Difficulty/Authors/Description) |
| `.../TopLeaderboardScenarios.uasset` | `DataTable` | 1045 rows `KnownScenario { PublishedFileID u64, SteamAuthorID u64, ScenarioName str }` |
| `Application/Experiments/Experiments.uasset` | `StringTable` | 12 rows, each a JSON experiment definition (`name`, `scenario`, JSON path) |
| `Application/Experiments/KovaakExperimentScenarios.uasset` | `StringTable` | 13.7 MB string table; not expanded (experiments only, not scenario keys) |
| `FirstPersonBP/Blueprints/FirstPersonGameMode.uasset`, `KovGameState.uasset` | Blueprint classes | no `.sce` gameplay defaults; parents are native classes |
| game install `Saved/SaveGames/Scenarios/*.sce` | 413 text files | corpus, `GameVersion` 1.0.0 .. 3.9.10, used for key set / ranges / enum values |

**Native struct layouts recovered from the exe [V].** In registration order (fields precede the
struct-name marker in the FName pool):
- `ChallengeProfileNative`: `TimeLimit PlayerProfile AddedBots PlayerMaxLives BotMaxLives PlayerTeam
  BotTeams ScoringProfile MapScale MapData BlockProjectilePredictors BlockCheats InvulnerablePlayers
  InvulnerableBots Timescale BlockHealthbars TimeRefilledByKill BlockHitMarkers BlockHitSounds
  BlockMissSounds BlockFCT LockFOVRange LockedFOVMin LockedFOVMax LockedFOVScalar
  EndChallengeAfterKills EndChallengeAfterDamage bForceParticleEffectsOn`
- `AdaptiveDifficultyProfile`: `IsTimeDilationActive IsTargetSizeActive IsHeightLocked
  PerformanceMetricType TimeDilationType Max/MinTargetSizeMultiplier Max/MinTargetSpeedMultiplier
  PerformanceTarget PerformanceThreshold TimeDilationBaseMultiplier TargetSizeBaseMultiplier
  AdjustmentRate AdjustmentInterval`
- `ScoreNative` / `ScoringProfileNative`: `ScoreToWin ScorePerDamage ScorePerHit ScorePerKill
  ScorePerMidairDirect ScorePerAnyDirect ScoreLossPerDamageTaken ScoreLossPerDeath
  ScoreLossPerMidairDirected ScoreLossPerAnyDirected MultAccuracy MultDamageEff MultKillEff
  ScorePerTimeRemaining ScorePerDistanceTraveled MBSEnable MBSTime1..3 MBSTime1Mult..3Mult
  MBSFBInstead MBSRequireEnemyAlive MaxDistanceTraveledScore MaxMBSScore DistanceScoreCondition
  DistScoreCondAcceptTime ScoreLossPerMiss ScoreLossPerReload MultSqrtAcc MultSqrtDamageEff
  EnableOverDamage`
- profile structs (order matched against corpus section keys): `CharacterProfileNative`,
  `BotProfileNative` (`Health RespawnDelay BoundingBoxType Headshottable HeadshotOnly HeadRadius
  HeadOffset DamageKnockbackFactor MovementProfileName DodgeProfileNames DodgeProfileWeights
  DodgeProfileMax/MinChangeTime WeaponsProfileNames WeaponProfileWeights AimingProfileNames
  WeaponSwitchTime UseWeapons CharacterProfile SeeThroughWalls NoDodging StandStillUntilHurt
  NoAiming AbilityUseTimer UseAbilityFrequency UseAbilityFreqMin/MaxTime ShowLaser LaserRgb
  LaserAlpha RandomizeDodgeProfiles RepeatDodgeProfileEntries UseMinimumRespawnTime DisableScoring
  RestartDodgeProfileTimerOnRespawn Untargetable`), `BotRotationProfileNative` (`ProfileNames
  ProfileWeights Randomized AllowRepeatEntries`), `AIAimProfileNative`, `DodgeProfileNative`,
  `WeaponProfileNative`, `MovementAbilityNative`, `MeleeAbilityNative`, `RecallAbilityNative`,
  `SprintAbilityNative`, `WeaponAbilityNative`.

**Enums recovered from the exe [V].**
- `EFovScaleTarget`: `ClampedHorizontal` (used by UDS) and `Battlefield PUBG Paladins Halo Rust MAX`
  (main list truncated in the strings file; `.sce` text uses display string `Clamped Horizontal`).
- `EDistanceScoreConditions`: `None LooseAntiMirror LooseMirror StrictAntiMirror StrictMirror`.
- `EAdaptivePerformanceMetricType`: `Accuracy DamageEfficiency KillsPerSecond`.
- `EAdaptiveDifficultyTimeDilationType`: `TargetDilation WorldDilation`.
- `EDifficultyAdjustmentDirection`: `DecreaseDifficulty MaintainDifficulty IncreaseDifficulty`.
- `EDynamicAdjustmentProperty`: `None TimeDilation TargetScale`; `EInterpolationFunction`: `Step Linear`.
- `EBoundingBox`: `Cylindrical Cuboid Spheroid MAX`; `EAimingStyle`: `Original Sniper Simple`.
- `EWeaponCategoryType`: `FullyAuto SemiAuto SemiAutoNoPrehold Burst Charge`; `EWeaponTypeNative`:
  `Hitscan Projectile Ability`; `EWeaponCooldownTypeNative`: `InfiniteUse ReloadableAmmo
  TimedCooldownNoCharge Charges`; `EWeaponAnimationNative`: `Primary Secondary Charging None`;
  `EProjectileGraphicType`: `Ball Rocket Plasma Arrow Orb Shuriken`.
- `ELOSReactType`: `None ReturnToSpawn HaltMovement`; `EAiWaypointLogicType`: `Ignore
  FollowUntilCombat FollowAimAtTarget FollowAimAtWaypoint`; `ETargetStrafeOverrideType`: `Ignore
  Mimic Oppose TargetShootingSoon`.
- `EResetStrafeBehavior`: `InitialSpawn EverySpawn SwapDodgeProfile`;
  `EInitialRightMovementState`: `Right Left Random`; `EInitialForwardMovementState`: `Forward Back Random`;
  `EPlaybackPositionMode`: `Input AbsolutePosition`; `ESensitivity`: `Off Static Random_Step Random_Smooth`;
  `EHitPitchModifier`: `Off IncreaseSlow IncreaseFast Random`.
- `ESubProfileType`: `Weapon Bot Aim Character Dodge BotRotation MovementAbility WeaponAbility
  MeleeAbility RecallAbility SprintAbility`; `EScenarioFeatureVersion`: `Invalid Initial`.
- `EBotLocomotionId`: `Flying Stationary Flying_ZeroG Flying_Pitch`; `EBotBodyTypeId`: `Endo Meso
  Ecto`; `EBotAbilityId`: `Rolling Running UsingCover ChangeOfDirection` (+ more in exe);
  `EBotSpawnMode`: unclear (exe block near `SpawnBots OutLockedFovMin OutLockedFovMax Infinite
  Limited`; values likely `Infinite`/`Limited`, not used by `.sce`).

## 2. Key semantics

`.sce` is an INI-like text file: a top-level header of `Key=Value` lines followed by sections
`[Aim Profile]`, `[Bot Profile]`, `[Bot Rotation Profile]`, `[Character Profile]`, `[Dodge Profile]`,
`[Weapon Profile]`, `[Weapon/Movement/Melee/Sprint Ability Profile]`, `[Map Data]` (JSON map).
Header key names are the **flattened** `ChallengeProfileNative` + embedded `ScoreNative` +
scenario-metadata fields; only these are listed here. **CDO defaults** are from the `UserDefinedStruct`
exports (`ChallengeProfile.json`, `ScoringProfile.json`), which is the best available "blank struct"
default; where the `.sce` corpus disagrees the corpus value is shown. Corpus numbers are from 413
installed `.sce` files (mostly third-party Workshop scenarios, not built-in ones).

### 2.1 Session, timing, metadata

| `.sce` key | type | UDS default | corpus values (n) | meaning / evidence |
|---|---|---|---|---|
| `Timelimit` | Float (s) | `60.0` | 15..200000; `60.0`×315, `30.0`×14, `51..57`..; >1000 only 2 scenarios (100000/200000 = "endless", e.g. Piano Tiles, Geometry Dash) | Run clock [V field name `TimeLimit` in exe/UDS; note `.sce` spells `Timelimit`]. Scaled by `Timescale`: real run duration = `Timelimit / Timescale` [V decompiled, kovaaks-decompiled.md §9.1]. |
| `Timescale` | Float | `1.0` | 0.25..2.0; `1.0`×348, `0.85`×19, `0.9`×8 | Global game-speed multiplier [V field name; semantic = name]. Aimbeast `TimeScale`. |
| `TimeRefilledByKill` | Float (s) | `0.0` | `0.0`×411, `0.125`×1, `0.27`×1 | Seconds added to remaining time per kill [V exe field; empirically confirmed in mechanics.md: run length = Timelimit/(1−refill·killrate), Speed Build: 20 + 143×0.27 = 58.6 s; native `AddChallengeTime` adds raw real seconds unscaled, kill→refill wiring not in native code — unresolved, all nonzero-refill files have `Timescale=1`, see kovaaks-decompiled.md §9.2]. |
| `ScoreToWin` | Float | `0.0` | `1000.0`×153, `1.0`×134, `0.0`×86, `100000`×9, `1e10`×7 | Target score that ends the run (`0` = not used) [I from name + corpus pairing with `ScorePerKill=1`/`ScoreToWin=1`; mechanics.md: "ScoreToWin=1.0" appears as nearly-no-op threshold]. |
| `EndChallengeAfterKills` | Float | `0.0` | `0.0`×338, `5.0`×12, `1.0`×1 | End run on reaching N kills (`0` = off) [I from name + usage; not present in 4.27-era UDS but in exe? key exists in 3.2.3+ corpus]. |
| `EndChallengeAfterDamage` | Float | `0.0` | `0.0`×344, `50000.0`×6, `5000.0`×1 | End run on cumulative damage dealt (`0` = off) [I from name]. |
| `IsChallenge` | Bool | (not in UDS; in `ScenarioProfile`) | `true`×413 | Marks a challenge/leaderboard run (not a gameplay knob). Exe has `IsChallenge`, `IsChallengeBlockingCheats`, `ScenarioIsChallenge`; `CachedWorkshopData.ScenarioIsChallenge`. |
| `GameVersion` | Str | — | `1.0.0`..`3.9.10` (65 values) | Written by the builder/game version, e.g. `3.9.9` [V corpus]. |
| `Name`, `Description`, `AuthorsTag`, `GameTag`, `WeaponHeroTag`, `SearchTags`, `AimTypeTag`, `AimSubTypeTag`, `AimTypeFlicking/PlayerMovement/Projectile`, `DifficultyTag` | Str/Bool/Int | — | `AimTypeTag`: Clicking 116, Tracking 178, Target Switching 48, Other 4; `DifficultyTag` 1..5 | Purely descriptive metadata (browser tags). `DifficultyTag` could feed Aimbeast `Difficulty` [I]. |
| `ScenarioVersion` | Str | — | `Initial`×360 | Serializer feature version (enum `EScenarioFeatureVersion`: Invalid, Initial) [V exe enum]. |

### 2.2 Scoring (`ScoreNative` / `ScoringProfile`)

All `ScorePer*`/`ScoreLoss*` are Floats added/subtracted per event. UDS defaults are `0` except
`EnableOverDamage=true`. Corpus usage confirms they are additive (`ScorePerKill=1` with
`ScoreToWin=1000` etc.).

| `.sce` key | UDS default | corpus | meaning / evidence |
|---|---|---|---|
| `ScorePerKill` | 0 | `0.0`×251, `1.0`×80, `10.0`×56, `100.0`×13, `1000.0` | Points per kill. `ScorePerKill=0` + `ScorePerDamage=1` + `EnableOverDamage=false` is the "HP as score" pattern [V mechanics.md confirmed in game; field name exe]. |
| `ScorePerDamage` | 0 | `0.0`×253, `1.0`×76, `3.0`×31, `0.01`..`666` | Points per point of damage dealt. `EnableOverDamage` (default `true`; corpus 167 true / 128 false): whether damage beyond remaining health counts [V UDS default; semantics from mechanics.md confirmed recipe]. |
| `ScorePerHit` | 0 | only in 3.1.5+ (245 files): `0.0`×145, `1.0`×82, `0.2`×9, `0.5`×8, `0.1`×1 | Points per bullet hit (in addition to/instead of kill score). Single field; no separate body/head score key in `.sce` [V key presence; headshots governed by Bot Profile `Headshottable`/`HeadshotOnly` and Weapon `HeadDamage`/`BodyDamage`]. |
| `ScorePerMidairDirect`, `ScorePerAnyDirect` | 0 | MidairDirect 0/10/50; AnyDirect all 0 | Projectile direct-hit bonuses (midair vs any direct) [V exe fields; gameplay detail not exercised in corpus]. |
| `ScoreLossPerDamageTaken`, `ScoreLossPerDeath`, `ScoreLossPerMidairDirected`, `ScoreLossPerAnyDirected`, `ScoreLossPerMiss`, `ScoreLossPerReload` | 0 | DamageTaken 0..50; Death 0/1000; Midair/AnyDirected all 0; Miss 0..1000 (9 scenarios); Reload all 0 | Penalties per event [V exe fields]. `ScoreLossPerMiss` in 3.1.5+ corpus (n=360). |
| `ScoreMultAccuracy` | false | 56 true | Multiply final score by accuracy [V exe `MultAccuracy`; name]. |
| `MultSqrtAcc` | false | 81 true | Multiply by sqrt(accuracy) [V exe field + 81 scenarios; mechanics.md `MultSqrtAcc`]. |
| `ScoreMultDamageEfficiency` | false (UDS name `MultDamageEff`) | 3 true | Multiply by damage efficiency (DamageDone/DamagePossible) [V exe name + .sce]. |
| `ScoreMultKillEfficiency` | false (UDS name `MultKillEff`) | 6 true | Multiply by kill efficiency [V exe name + .sce]. |
| `MultSqrtDamageEff` | false | 1 file | sqrt(damage efficiency) multiplier [V exe field]. |
| `ScorePerTime` | 0 (`ScoreNative` name: `ScorePerTimeRemaining`) | 402×0; `1.0`×9, `14.3`, `0.1` | Points per second remaining on the clock [V exe field `ScorePerTimeRemaining`; `.sce` key shortened to `ScorePerTime`, matches `ScenarioProfile` field list]. |
| `ScorePerDistance` | 0 (`ScorePerDistanceTraveled`) | 393×0; `0.2`×5, `0.05`, `0.1`, `0.025`, `0.0292` | Points per distance unit moved [V exe name `ScorePerDistanceTraveled`]. Unit (map units vs metres) [U]; use only with `DistanceScoreCondition` in corpus (see 2.3). |

### 2.3 Movement scoring: MBS and DistanceScoreCondition

KovaaK's has no single "scoring system" enum key; the scoring mode is composed from
`MBSEnable` + `DistanceScoreCondition` + the score fields above.

| `.sce` key | UDS default | corpus | meaning / evidence |
|---|---|---|---|
| `MBSEnable` | false | 11 true / 385 false | Enables movement bonus score [V field name; name]. |
| `MBSTime1`, `MBSTime2`, `MBSTime3` | `0.5`, `1.0`, `1.5` | 365 files use `0.25/0.5/0.75`; others `0.01/0.08/1.3`, `0.01/0.08/2.5`, `0.1/0.08/1.0` | Three time thresholds of the movement-bonus tiers (seconds of valid movement) [V defaults; exact formula I]. Note corpus conventions differ from UDS defaults. |
| `MBSTime1Mult`, `MBSTime2Mult`, `MBSTime3Mult` | `1.0`, `2.0`, `3.0` | `1/2/3`×~379; `0.1/40/100`; `0.01/1/4.94`; `0.1/20/45` | Multipliers for the three time tiers (bonus grows with sustained valid movement) [I from name + VT/Quake scenario values; UDS defaults]. |
| `MBSFBInstead` | false | 396 present, all false | Use forward/back movement instead of left/right for MBS [I from name; maps to Aimbeast `MOVEMENT BASED (F/B)` vs `(L/R)`]. |
| `MBSRequireEnemyAlive` | false | 396 present, all false | Only accrue MBS while an enemy bot is alive [I from name]. |
| `MaxMBSScore` | 0 | `0.0`×344, `5000`×6, `10000`×3, `4000`×2, `200`×2, `1e8`×1 | Cap on MBS score (`0` = no cap?) [I from name]. |
| `DistanceScoreCondition` | `None` | 360 present: None×357, LooseAntiMirror×2, LooseMirror×1 | Enum (exe): `None LooseAntiMirror LooseMirror StrictAntiMirror StrictMirror` — condition on player movement relative to bot movement (mirror/anti-mirror strafing), strict vs loose tolerance [V enum values; I semantics from names + scenario names "Close Mid Strafes Dodge Anti-Mirror", "VT PatStrafe"]. Used with `ScorePerDistance` (0.2 / 0.0292) and `MaxDistanceTraveledScore` (0 / 1000). |
| `DistScoreCondAcceptTime` | `0.2` | `0.2`×?; `0.0, 0.05, 0.1, 0.5` | Acceptance window (seconds) for the distance score condition [I from name]. |
| `MaxDistanceTraveledScore` | 0 | 360 present: `0`×?, `1000`, `3000`, `1e10` | Cap on distance-travel score (`0` = no cap?) [I from name]. |

### 2.4 Player / bot lifecycle, teams, spawning

| `.sce` key | UDS default | corpus | meaning / evidence |
|---|---|---|---|
| `PlayerProfile` | Str (empty) | 46 distinct names | Player character profile name (`Characters/<name>.char` analog; corpus values like `Player`, `survivor`, `A_air_pistol_frozen`) [V corpus + skill docs]. |
| `PlayerCharacters` | (ScenarioProfile meta) | `AddedBots` independent; e.g. `survivor` | List of player character names used (1 per scenario in corpus) [V corpus; skill doc: top-section data]. |
| `AddedBots` | Array\<Str\> (empty) | 413 files, per-slot list separated by `;` | One entry per bot slot: `name.bot` (Bot Profile) or `name.rot` (Bot Rotation Profile) [V skill mechanics.md; exe field `AddedBots`]. There are **no per-slot weights here** (weights live in `[Bot Rotation Profile] ProfileWeights`). |
| `BotCharacters` | (ScenarioProfile meta) | de-duplicated set of `.bot` names, then `.rot` names | Used for validation/editor; not a spawn list [V skill mechanics.md `.sce anatomy`]. |
| `BotMaxLives` | Array\<Int\> (empty) | parallel to `AddedBots`: all `0` (180+ variants) or e.g. `5`×13, `1`×4, `9`, `8`, `21`, `1;1;1;0` | Per-bot-slot life count; `0` = unlimited lives [V decompiled §9.3: counter starts 0, decremented per death, 0 never triggers the lives-exhausted end, HUD shows `∞`; `.sce` length equals `AddedBots` length]. |
| `PlayerMaxLives` | Int `0` | `0`×403, `1`×10 | Player lives; `0` = unlimited lives (no lives-exhaustion end, HUD shows `∞`), `1` = one life (decremented on death, run ends at 0) [V decompiled §9.3; corpus: all `1` cases are "NeverMiss"/"flick pressure" one-mistake scenarios]. |
| `PlayerTeam`, `BotTeams` | Int 0 / Array\<Int\> | PlayerTeam 1×383, 2×30; BotTeams per-slot `2`, `2;2;...`, `0;0;...` | Team ids per participant (bot list parallel to `AddedBots`) [V exe fields; team-based friendly-fire/opponent grouping I]. |
| `InvinciblePlayer`, `InvincibleBots` | Bool false/false (UDS names `InvulnerablePlayers/Bots`) | InvinciblePlayer true 256 / false 157; InvincibleBots true 100 / false 313 | Whether player/bots can take damage/be killed [V exe + UDS defaults; name]. |
| `LockFOVRange`, `LockedFOVMin`, `LockedFOVMax`, `LockedFOVScale` | false, `60.0`, `120.0`, `ClampedHorizontal` | LockFOVRange true 306/false 81; Min 103×282, 60×81, 70..100; Max 140×108, 120×89, 103×52, 160/170..; Scale always `Clamped Horizontal` | Clamp the player's effective FOV to a range, in horizontal degrees (`LockedFOVScale` enum `EFovScaleTarget`, display `Clamped Horizontal` = clamp using horizontal FOV semantics) [V UDS defaults + exe enum; unit confirmed by corpus pairs 103/179.9 and enum name]. |
| `MapName`, `MapScale` | Str empty, Float 0 | 30 MapScale values: 4.0×154, 6.0×52, 3.8125×34, 3.15×30, 10.0×20 | Map file name and world scale; `[Map Data]` section carries the JSON map itself (`MapData` field) [V exe fields + skill docs]. |
| `BlockCheats` | true | true 410 / false 3 (`Spherical Centering I/II/III 90/180/270`) | Blocks "cheat" features (aim assist / illegal assists) so the run is clean; exe has `IsChallengeBlockingCheats` [I from name + exe string]. No Aimbeast scenario field. |
| `BlockProjectilePredictors`, `BlockHealthbars`, `BlockHitMarkers`, `BlockHitSounds`, `BlockMissSounds`, `BlockFCT` | false, false, false, false, false, false | true counts: 363 / 165 / 17 / 10 / 250 / 114 | HUD/hit-feedback visibility switches (projectile predictor, enemy health bars, hit markers, hit/miss sounds, floating combat text) [V names; UDS defaults]. |
| `OvershotProtectionTimer` | (not in UDS; `ScenarioProfile` only) | present in 3.2.3+ (228 files): `0.25`×134, `0.0`×85, `0.251`×5, `1.5`×2, `0.24`×2 | Protection window (seconds) against "overshot" flicks, added in 3.2.3 [V key/history]; exact behavior [U] (name only; likely allows a shot that crosses the target to still count within this time — not verified). |

### 2.5 Adaptive difficulty (added by 3.6.5; `AdaptiveDifficultyProfile`)

Present in 186 corpus files; all installed scenarios have `IsTimeDilationActive=false`,
`IsTargetSizeActive=false`, `IsHeightLocked` false 137 / true 49. Fields [V exe list]:
`IsTimeDilationActive`, `IsTargetSizeActive` (Bool), `IsHeightLocked` (Bool),
`PerformanceMetricType` (enum Accuracy 127 / KillsPerSecond 59 / DamageEfficiency),
`PerformanceTarget` (Float, all `0.5`), `PerformanceThreshold` (Float, `0.0`/`0.01`),
`TimeDilationType` (enum `TargetDilation` all; `WorldDilation` also defined),
`TimeDilationBaseMultiplier` (0.75..1.5), `TargetSizeBaseMultiplier` (0.6..2.0),
`Max/MinTargetSizeMultiplier` (0.1..4), `Max/MinTargetSpeedMultiplier` (0.1..5),
`AdjustmentRate` (0.017/0.05), `AdjustmentInterval` (1.5/3.0). No Aimbeast equivalent.

### 2.6 Profile sections

Section ↔ native struct, and section keys in the corpus (key names = native field names, with a few
case/version variants) [V]:
- `[Aim Profile]` ↔ `AIAimProfileNative` (34 distinct keys; e.g. `MinReactionTime`, `MaxReactionTime`,
  `FlickSpeed`, `FlickError`, `TrackSpeed`, `TrackError`, `MaxTurnAngleFromPadCenter`,
  `MinReCenterTime`/`MinRecenterTime`, `OptimalAimFov`/`OptimalAimFOV`, `ShootFov`/`ShootFOV`,
  `FlickFov`/`FlickFOV`, `VerticalAimOffset`, `MaxTolerableSpread`, `MinTolerableSpread`,
  `TolerableSpreadDist`(ance), `MaxSpreadDistFactor`, `AimingStyle`, `ScanSpeedMultiplier`,
  `MaxSeekPitch`, `MaxSeekYaw`, `AimingSpeed`, `MinShootDelay`, `MaxShootDelay`).
- `[Bot Profile]` ↔ `BotProfileNative` (`Health`, `RespawnDelay`, `BoundingBoxType`, `Headshottable`,
  `HeadshotOnly`, `HeadRadius`, `HeadOffset`, `DamageKnockbackFactor`, `MovementProfileName`,
  `DodgeProfileNames/Weights/Max/MinChangeTime`, `WeaponsProfileNames/Weights`,
  `AimingProfileNames`, `WeaponSwitchTime`, `UseWeapons`, `CharacterProfile`, `SeeThroughWalls`,
  `NoDodging`, `StandStillUntilHurt`, `NoAiming`, `AbilityUseTimer`, `UseAbilityFrequency`,
  `UseAbilityFreqMin/MaxTime`, `ShowLaser`, `LaserRgb`, `LaserAlpha`, `RandomizeDodgeProfiles`,
  `RepeatDodgeProfileEntries`, `UseMinimumRespawnTime`, `DisableScoring`,
  `RestartDodgeProfileTimerOnRespawn`, `Untargetable` + nested `AIAimProfileNative`, `JetpackNative`,
  `AIAbilityUseNative`, `BoundingBoxNative`).
- `[Bot Rotation Profile]` ↔ `BotRotationProfileNative` (`ProfileNames`, `ProfileWeights`,
  `Randomized`, `AllowRepeatEntries`; 74 files, 111 sections).
- `[Character Profile]` ↔ `CharacterProfileNative` (health, bounding box `MainBB*`, movement physics,
  `BlockSpawnFOV`, `HealthRegenPerSec`, `Min/MaxRespawnDelay`, `MainBBType` Spheroid/Cylindrical/Cuboid,
  `BlockedSpawnRadius`, jump/leap/jetpack blocks, ...).
- `[Dodge Profile]` ↔ `DodgeProfileNative` (`Max/MinTargetDistance`, `ToggleLeftRight/ForwardBackward`,
  `JumpFrequency`, `CrouchInAirFrequency`, `CrouchOnGroundFrequency`, `TargetStrafeOverride`,
  `Min/MaxProfileChangeTime`, `BlockedMovementPercent` + reaction times, `WaypointLogic`,
  `LOSReactType`..., `PlaybackProfile`, `InitialForward/RightMovementState`,
  `CounterStrafeOnCollision`, `Initial...ResetBehavior`).
- `[Weapon Profile]` ↔ `WeaponProfileNative` (fire rate, damage, spread/recoil blocks, `WeaponType`,
  `CooldownType`, aim-assist block, etc.).
- `[Weapon/Movement/Melee/Recall/Sprint Ability Profile]` ↔ `*AbilityNative` (same pattern).

The `.sce` header keys are the flattened challenge/scoring fields; gameplay behavior of bots/targets
is in these profile sections, not in the header.

## 3. Scoring / timing / bot-spawn logic (what the data proves)

- **Timing**: run duration is `Timelimit` game seconds at the current `Timescale`, i.e.
  `Timelimit / Timescale` real seconds [V decompiled §9.1: timer stores `Timelimit / Timescale` and compares a
  QPC wall-clock deadline; `Timelimit=60, Timescale=2` ends after 30 real s; HUD marks scaled limits with `*`],
  extended per kill by `TimeRefilledByKill` seconds (confirmed by mechanics.md Speed Build measurement:
  143 kills × 0.27 = 58.6 s vs 58.3 s observed; native `AddChallengeTime` adds raw real seconds unscaled, the
  kill→refill wiring is not native and a `Timescale` factor is unresolved — all nonzero-refill corpus files
  have `Timescale=1`, §9.2). Both `ScoreToWin` and `EndChallengeAfterKills`/`EndChallengeAfterDamage` are
  alternative end conditions; `0` means disabled [I]. `Timescale` scales game speed globally (engine time
  dilation) [V decompiled §9.1, mechanism inferred].
- **Scoring model**: score = sum of event rewards (`ScorePerKill`, `ScorePerDamage`, `ScorePerHit`,
  direct-hit bonuses, `ScorePerTime`, `ScorePerDistance`) − penalties (`ScoreLoss*`) with optional
  multiplicative factors (accuracy, sqrt accuracy, damage efficiency, kill efficiency) and optional
  movement bonuses (MBS tiers / distance condition). The `.sce` keys are literally the `ScoreNative`
  struct fields, and the UDS `Score` result struct mirrors the same categories (`Score`, `DamageDone`,
  `KillCount`, `Midaired/DirectedCount`, `ShotsHit/Fired`, `Accuracy`, `DamageEfficiency`,
  `KillEfficiency`, `TimeRemaining`, `MBS`, `DistanceTraveled`, `MultAverageTimeDilationModifier`,
  `MultAverageTargetSizeModifier`).
- **Bot spawning**: the header only defines the slot table (`AddedBots` order, `BotMaxLives`,
  `BotTeams`). Spawn positions/volumes come from the map JSON (`[Map Data]`: `SpawnPoint`,
  `SpawnVolume`, `AIPawnPoints`, etc.), and movement/spawn timing from `BotProfileNative`
  (`RespawnDelay`, `DodgeProfile*`, `MovementProfileName`) and `CharacterProfileNative`
  (`Min/MaxRespawnDelay`, `BlockedSpawnRadius`, `BlockSpawnFOV`). Rotation among bot profiles is a
  `.rot` entry with `ProfileWeights`/`Randomized`/`AllowRepeatEntries`.
- **No clamp values are stored in the data**; defaults exist only as UDS blank-struct values and any
  clamping/sanitisation lives in native code. Corpus ranges above are observed, not clamps.

## 4. Porting implications to Aimbeast (SGO fields, see `docs/aimbeast-scen-format.md`)

| KovaaK's `.sce` | Aimbeast SGO field(s) | notes / pitfalls |
|---|---|---|
| `Timelimit` | `TimeLimit` (+ `InfiniteTime?`) | Both seconds. KvK "infinite" is encoded as a huge `Timelimit` (100000/200000); map that to `InfiniteTime?=1` (or a large TimeLimit) rather than literal seconds. |
| `Timescale` | `TimeScale` | Direct. |
| `ScorePerKill` | `ScorePerKill` + `DivideByLifetime(ScorePerKill)=0` | Direct; KvK has no divide-by-lifetime variant, so leave the flag 0. |
| `ScorePerDamage` (+ `EnableOverDamage`) | none in Aimbeast Scenario | Aimbeast's scenario schema has **no per-damage score and no over-damage switch** (only `ScorePerKill`, `ScorePerBodyHit`, `ScorePerHeadshot`). The KvK "HP as score" pattern (`ScorePerKill=0`, `ScorePerDamage=1`, `EnableOverDamage=false`; 128 scenarios set `EnableOverDamage=false`) is lossy: approximate with `ScorePerBodyHit`/`ScorePerHeadshot` = `ScorePerDamage` when each hit deals 1 HP, else fall back to `ScorePerKill` and record a warning. |
| `ScorePerHit` | `ScorePerBodyHit` + `ScorePerHeadshot` | KvK has a single per-hit score and no headshot score key (`ScorePerHeadshot` has no KvK counterpart); headshots only exist in KvK via Bot Profile `Headshottable`/`HeadshotOnly` and Weapon `HeadDamage`/`BodyDamage`. Set both `ScorePerBodyHit` and `ScorePerHeadshot` equal to `ScorePerHit`. |
| `MultSqrtAcc`, `ScoreMultAccuracy`, `ScoreMultDamageEfficiency`, `ScoreMultKillEfficiency`, `MultSqrtDamageEff` | `PrimaryScoreMultiplier`, `SecondaryScoreMultiplier` (Str, sample `NONE`) | Aimbeast has two string multiplier slots; decompiled T_HUD reads `ACCURACY`, `CRITICAL RATE`, `DAMAGE DONE`, `KILLS/DEATHS`, `TIME REMAINING`, `NONE`. String mapping inferred from names (verify against T_HUD): `ScoreMultAccuracy`->`ACCURACY`. `ScoreMultDamageEfficiency` and `ScoreMultKillEfficiency` have no Aimbeast equivalent — do NOT map them to `DAMAGE DONE`/`KILLS/DEATHS`; drop with a warning. **Lossy**: Aimbeast's schema has no `MultSqrtAcc`/`MultSqrtDamageEff` booleans (81 corpus scenarios use `MultSqrtAcc=true`), so sqrt multipliers can only be dropped or approximated by the plain multiplier with a warning. |
| `ScorePerTime` | none (closest: `PrimaryScoreMultiplier`/`SecondaryScoreMultiplier` = `TIME REMAINING`) | Aimbeast has no per-second score field; `TIME REMAINING` is a final-score multiplier, not an accrual. 402/413 scenarios are 0; only 9 nonzero. Drop or approximate with a warning. |
| `MBSEnable` + `MBSTime1..3` + `MBSTime1..3Mult` + `MBSFBInstead` + `MaxMBSScore` | `ScoringSystem` = `MOVEMENT BASED (L/R)` or `(F/B)` (values from T_HUD decompile; only `NORMAL` observed in sample files); `MB_TimeRange_1..4`, `MB_RangeMultiplier_1..4`, `MB_MinValidTime`, `MB_ValidTimeLimit`, `MB_BonusPoints`, `MB_CheckInterval` | **Pitfall**: KvK has 3 tiers, Aimbeast 4 tiers plus min/valid time, bonus points and check interval. Map `MBSTime1..3`/`MBSTime1..3Mult` to `MB_TimeRange_1..3`/`MB_RangeMultiplier_1..3`; make tier 4 inert (`MB_TimeRange_4` large, `MB_RangeMultiplier_4=0`). Choose `MB_MinValidTime`/`MB_ValidTimeLimit`/`MB_BonusPoints`/`MB_CheckInterval` defaults (Aimbeast sample: 0.1 / 1.0 / 10.0 / 0.05). `MBSFBInstead=true` -> `(F/B)`, else `(L/R)`. `MBSRequireEnemyAlive` and `MaxMBSScore` have no Aimbeast fields (drop or approximate via bonus/interval). Only 11 corpus scenarios enable MBS. |
| `DistanceScoreCondition` + `ScorePerDistance` + `MaxDistanceTraveledScore` + `DistScoreCondAcceptTime` | `ScoringSystem="CONDITIONAL (AIMER7)"`, `CS_Bot*Mov`, `CS_BonusPoints`, `CS_CheckInterval`, `DistanceTraveledLimit` (sample 0) | **Pitfall**: semantics differ. KvK expresses a mirror/anti-mirror relation between player and bot movement; Aimbeast expresses a required player direction (`LEFT/RIGHT/ANY IS VALID`) per bot movement direction on 8 axes. Convert Mirror -> player same direction, AntiMirror -> opposite, filling all 8 `CS_Bot*Mov`; strict/loose has no Aimbeast parameter. |
| `EndChallengeAfterKills` | `KillLimit?=1` + `KillLimit` | `EndChallengeAfterKills=N` -> `KillLimit?=1`, `KillLimit=N` (corpus: 12 scenarios use 5.0). `ScoreToWin` is a score target, not a kill limit, and has no Aimbeast equivalent — drop with a warning (do NOT convert it to `KillLimit`). `EnableTimeCap?`/`TimeCap` is a session-time cap, not a score target. `EndChallengeAfterDamage` has no Aimbeast equivalent (7 scenarios). |
| `TimeRefilledByKill` | none | Aimbeast has no time-refill-on-kill; drop (2 installed-corpus scenarios nonzero; all nonzero-refill files have `Timescale=1`; native kill→refill wiring unresolved, kovaaks-decompiled.md §9.2). `EnableTimeCap?`/`TimeCap` is unrelated (cap on total session time). |
| `PlayerMaxLives`, `BotMaxLives`, `BotTeams`, `PlayerTeam` | `OnPlayerDeath` (Str, only `RESPAWN` observed), `BotsGroups` (Array\<Int\>, group id per bot profile, observed 1..23), `EndGameOnMiss?`/`EndGameOnMissCount` | Aimbeast scenario has no per-bot lives, no team ids and no player-life count. `PlayerMaxLives=0` and per-slot `BotMaxLives=0` mean unlimited lives [V decompiled §9.3]; `PlayerMaxLives=1` (10 scenarios, one-mistake) is closest to `EndGameOnMiss?=1`/`EndGameOnMissCount=1`; `OnPlayerDeath` only has `RESPAWN` observed. `BotMaxLives` per-slot lives have no Aimbeast Scenario field (lives would have to be pushed into `.bot` profiles, if at all). `BotTeams` could map to `BotsGroups` id per bot profile [I]; `PlayerTeam` has no counterpart. |
| `InvinciblePlayer`, `InvincibleBots` | none in Aimbeast Scenario schema | Aimbeast has `Invincible?` only in the Character profile (`.char`, §9), not in the Scenario SGO. Scenario-level flags (256 / 100 corpus scenarios) are dropped or mapped to converted character profiles. |
| `LockFOVRange`, `LockedFOVMin/Max`, `LockedFOVScale` | `FixedHFOVRange?`, `HFOVRangeMin`, `HFOVRangeMax` | Direct for `Clamped Horizontal` (<-> HFOV degrees). Reject/normalize other `EFovScaleTarget` values (Battlefield/PUBG/... scaling curves have no Aimbeast equivalent). |
| `MapName`, `MapScale` (`[Map Data]` JSON) | `Map`, `MapScale` | Name -> name; map geometry (JSON in KvK) must be converted to Aimbeast `.map` independently. |
| `AddedBots`, `BotCharacters` (`.bot` and `.rot` entries) | `Bots`, `BotsWeight`, `BotNumber`, `BotsGroups` | **Pitfall**: KvK `AddedBots` is one entry per *slot* (length = number of simultaneous targets, e.g. `Dumbbell.bot;Wstatic.bot`), while Aimbeast splits profile list `Bots` (`['SPHERE FRENZY L']`) from count `BotNumber` (sample 3) with parallel `BotsWeight`/`BotsGroups`. Map `BotNumber = len(AddedBots)`, `Bots` = distinct `.bot` profile names, `BotsWeight` = slot share or rotation `ProfileWeights`, `BotsGroups` from `BotTeams` [I]. `.rot` entries have no Aimbeast direct equivalent — approximate via `Bots`+`BotsWeight`. Aimbeast `SpawningSystem`, `CustomSpawnDelay*`, `SpawnOverlapProtection*`, `SpawnCollisionHandling`, `SpawnInOrder*`, `CycleBotProfiles?`, `Enable Spawn Bots Threshold?` have no KvK header equivalent (KvK spawn timing is in map JSON + bot/character profiles). |
| `PlayerProfile`, `PlayerCharacters` | `CharacterProfile`, `PlayerProfile` | Map the player character profile name to Aimbeast `CharacterProfile` (and `PlayerProfile` if kept). |
| `BlockCheats`, `BlockProjectilePredictors`, `BlockHealthbars`, `BlockHitMarkers`, `BlockHitSounds`, `BlockMissSounds`, `BlockFCT`, `OvershotProtectionTimer`, `ScenarioVersion`, tags/`GameVersion` | none | Visual/anti-cheat/metadata; drop with a recorded warning. Note `BlockCheats` defaults true and is false only in 3 Spherical Centering scenarios. |
| `AimTypeTag` / `DifficultyTag` | `ScenarioType` / `Difficulty` (strings) | Metadata mapping only: e.g. `Clicking` -> `CLICKING`; `DifficultyTag` 1..5 -> `EASY`..`HARD` (Aimbeast sample `MEDIUM`). Not gameplay. |
| Adaptive difficulty block (`IsTimeDilationActive`, `IsTargetSizeActive`, ...) | none | No Aimbeast equivalent; inactive in all installed scenarios. |

**General pitfalls**
- `.sce` uses a few historical spellings that differ from the native/UDS names: `Timelimit`
  (native `TimeLimit`), `LockedFOVScale` (native `LockedFOVScalar`), `InvinciblePlayer/Bots` (native
  `InvulnerablePlayers/Bots`), `ScoreMultDamageEfficiency` (native `MultDamageEff`),
  `ScorePerTime` (native `ScorePerTimeRemaining`), `ScorePerDistance` (native
  `ScorePerDistanceTraveled`), `LockedFOVScale` value `Clamped Horizontal` (enum
  `EFovScaleTarget::ClampedHorizontal`). Read/write `.sce` keys verbatim and map by meaning, not by
  assuming native names.
- Key sets are version-gated: MBS keys absent before ~1.0.8; `ScorePerHit`/`ScoreLossPerMiss` from
  3.1.5; `OvershotProtectionTimer` from 3.2.3; 15 adaptive-difficulty keys from 3.6.5 (74 -> 89
  header keys). Defaults in UDS are blank-struct defaults, not necessarily what the builder writes —
  e.g. corpus `MBSTime1..3` are usually 0.25/0.5/0.75 while UDS defaults are 0.5/1.0/1.5;
  `LockedFOVMin/Max` typical 103/140-179.9 vs UDS 60/120. Prefer explicit corpus-derived defaults
  when a key is missing.
- Aimbeast `MB_*`/`CS_*` semantics were read from `notes/decompiled/T_HUD.txt` (Aimbeast Blueprint):
  MB bonus = `trunc(MB_BonusPoints * MB_RangeMultiplier_i)` for `MovementTime <= MB_TimeRange_i`
  (4 tiers, gated by `MB_MinValidTime`/`MB_ValidTimeLimit`, timer at `MB_CheckInterval`); CS = per-axis
  bot/player movement requirement every `CS_CheckInterval`. KvK's own formula is native and was not
  decompiled in this probe, so treat MBS/CS conversions as best-effort.

## 5. Unknowns and deeper RE recommendation

**Unknown / unverified**
1. Exact gameplay formulas: MBS tier mechanics, `OvershotProtectionTimer` behavior, `ScoreToWin` and
   `EndChallengeAfterDamage` end-of-run timing, `ScorePerTime` (seconds remaining at end vs accrual),
   `ScorePerDistance` unit and `DistanceScoreCondition` strict/loose tolerance, `MBSRequireEnemyAlive`.
   (Resolved since first pass, see kovaaks-decompiled.md §9: `PlayerMaxLives=0`/`BotMaxLives=0` = unlimited
   lives; `Timelimit` is `Timescale`-scaled game time, real duration = `Timelimit / Timescale`.)
2. How `TimeRefilledByKill` interacts with `Timescale`: native `AddChallengeTime` adds raw real seconds and
   the kill→refill wiring is not in native code; all nonzero-refill corpus files have `Timescale=1` (§9.2).
3. Clamp/sanitise ranges: none stored in assets; only observed corpus ranges (section 2).
4. Whether headshot hits differ in scoring (`ScorePerHit` vs Aimbeast body/head split); head damage is
   in Weapon Profile (`BodyDamage`/`HeadDamage`) and Bot Profile (`Headshottable`/`HeadshotOnly`).
5. Defaults for keys omitted from older `.sce` files (the UDS default `MBSTime1=0.5` vs corpus 0.25
   suggests the game's serializer/legacy loader fills different values; not verified).
6. `EBotSpawnMode` values and their connection to `AddedBots`/lives; not exercised by `.sce` header.
7. `KovaakExperimentScenarios` (13.7 MB string table) was not expanded; experiments are separate from
   user scenarios and unlikely to affect scenario-key semantics.

**Is deeper RE worth it?** Yes, but at the native level, not Blueprint: the scenario/scoring logic is
C++ in the exe, so a UE4 Blueprint decompiler would not help (the existing UAssetGUI + `kismet_pretty.py`
pipeline is enough for the few Blueprints). Ghidra 12.1.4 is already installed and an analyzed project
exists at `D:\Projects\aimbeast-reverse-engineer\ghidra\KovaaKs` with helper scripts
`scripts/ghidra/DecompRefs.java` and `DecompFn.java` (headless invocation documented at the top of
`DecompRefs.java`). A focused follow-up (~1–2 h) could:
- locate the `.sce` save/load functions (`LoadProfilesToGUINative` / `SaveProfileToFileNative` are
  named in the exe strings) to confirm defaults/fill logic and version migrations;
- decompile `ScenarioManager` tick / challenge completion / scoring paths (e.g. score accumulation
  and MBS/CS timers) to settle the formulae in section 5.1–5.2.
Alternatively, semantics can be pinned empirically with the existing CDP control (`Execute
InitializeScenario` / `PlayCurrentScenario`, `scripts/cdp_control.py`) plus Stats CSVs (e.g. vary
`TimeRefilledByKill`, `ScorePerHit`, `ScoreToWin`) without any binary analysis.
