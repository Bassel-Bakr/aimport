# Aimbeast Scenario property semantics (gameplay)

Evidence base: decompiled Blueprints in `D:\Projects\aimbeast-reverse-engineer\notes\decompiled\`
(`Main_GI.txt`, `T_HUD.txt`, `AB_C_Trainer.txt`, `End_Session.txt`, `Pause_Menu.txt`,
`Aimbeast_Functions_Lib.txt`) plus `AI_Spawner_Manager` (pakchunk102, `/Game/Aimbeast/AI/`,
decompiled with `scripts/kismet_pretty.py`; not stored in `notes/decompiled`), the class CDO in
`extracted\pakchunk111\Aimbeast\Content\Aimbeast\SGOs\Scenario.uasset`/`.uexp`, and the binary
format spec in `docs/aimbeast-scen-format.md` (types, names, ordering, writer invariants — not
repeated here).

Legend: **[code]** = directly visible in decompiled bytecode / CDO; **[infer]** = reasoned from
names or surrounding code, not directly executed or not verified end-to-end. Bytecode offsets are
given as `file:line` in the pretty listing; the numbers after the colon are offsets in the
ubergraph entry.

---

## 1. Property semantics

### 1.1 Session / flow

| Property | Type | Semantics | Evidence |
|---|---|---|---|
| `ScenarioType` | Str | `CLICKING` / `TRACKING` / `SWITCHING`. No gameplay read in the six decompiled BPs or the AI spawner; used only as display/category metadata (workshop JSON etc.). | [code] grep over all decompiled files; `Main_GI.txt` only JSON/workshop structs |
| `Difficulty` | Str | `EASY` / `MEDIUM` / `HARD` / `VERY HARD`. Metadata only (workshop/ranked JSON `"Difficulty"`). | [code] grep; `Main_GI.txt:175-339`, `Aimbeast_Functions_Lib.txt:1942-1992` |
| `GameVersion` | Float | Appended by the game; absent from `Scenario.uasset`. No runtime read found. | [code] format doc §7; grep |
| `CharacterProfile` | Str | Name of `Characters/<name>.char` SGO. Loaded with the scenario (`Main_GI.txt:641,2688`). Character fields are copied into the trainer: `MaxHealth`, `Health`, `GravityScale` (AB_C_Trainer 5232-5820), `Invincible?` (6310), `LeapBonusLR/FB` (6016/6065), etc. Character weapon/movement config comes from there, not from the scenario. | [code] |
| `TimeScale` | Float | `SetGlobalTimeDilation(self, ScenarioSGO.TimeScale)` in `T_HUD.ReloadScenario` (T_HUD:166, offset 4936). Routines can overwrite `Scenario SGO.TimeScale` (Main_GI:600, 2654). Affects world delta seconds/movement/physics. **Session timer is real-time** (`UtcNow` deadline, see `TimeLimit`), so `TimeScale` does not extend wall-clock session time. | [code] T_HUD:166; T_HUD:181-188,467-480; [infer] delta-scaled movement |
| `GravityMultiplier` | Float | `CharacterMovement.GravityScale = CharacterSGO.GravityScale * Scenario.GravityMultiplier` (AB_C_Trainer:10336 off. 10483-10551; Freeze path 618 off. 4102). `1.0` = character profile gravity. | [code] |
| `InfiniteTime?` | Bool | If true, no end timer is armed (T_HUD:168-170 off. 5023-5037 skip timer init). **Override:** `T_HUD.ReloadScenario` sets HUD `InfiniteTime? = IsChallenge? ? ScenarioSGO.InfiniteTime? : true` (T_HUD:155-157, off. 4415-4467) — outside challenge mode the value is forced to true [infer what "challenge" covers]. | [code] |
| `TimeLimit` | Float (s) | Real-time session countdown: `TimerEndTime = UtcNow + TimeLimit` (T_HUD:181-188). Pauses shift `TimerEndTime` (`UnPauseTimer`, T_HUD:487-491). When remaining ms <= 0 -> `EndSession()` (T_HUD:467-480, off. 13949). Timer resolution is a HUD timer; `Current Seconds` is `trunc(remaining)` (off. 13618-13682). | [code] |
| `KillLimit?` + `KillLimit` | Bool + Float | In `T_HUD.UpdateScoreKill` flow: `Kills++`, `On Kills Amount Changed.Broadcast(Kills)`; if `float(Kills) == KillLimit` **and** `KillLimit?` -> `Delay(0)` -> `EndSession()` (T_HUD:55-63; delay resume lands on T_HUD:6 off. 73 `EndSession`). Equality, not `>=` (exact float equality against integer-valued float). | [code]; [infer] delay resume target |
| `DistanceTraveledLimit` | Float | Only used when `ScoringSystem == "DISTANCE TRAVELED"` and limit > 0: `ResolveDistanceTraveled = FClamp(DistanceTraveled, 0, limit)` (T_HUD:2565-2575). `T_HUD` calls it when storing its `DistanceTraveled` (T_HUD:2187-2188). It does **not** end the session. | [code] |
| `EnableTimeCap?` + `TimeCap` | Bool + Float (s) | Used only by `T_HUD.TimeBonus` (T_HUD:877-906): if enabled and `TimerEndTime + bonus - UtcNow >= TimeCap`, the bonus is clipped so remaining time becomes at most `TimeCap` (`extra = min(TimeCap - remaining, bonus)`; `TimerEndTime = UtcNow + TimeCap`), else full bonus added to `Adjusted Time Limit` and `TimerEndTime`. `TimePenalty` subtracts `min(penalty, remaining)` from both and calls `EndSession()` if remaining ms <= 0 (T_HUD:907-929, off. 27710). | [code] |
| `EndGameOnMiss?` + `EndGameOnMissCount` | Bool + Float | `AB_C_Trainer.Miss`: `Misses++`, broadcast, update accuracy; if `EndGameOnMiss?` and `Misses >= trunc(EndGameOnMissCount)` and `Press_To_Start_SB` not visible -> `HUDRef.EndSession()` (AB_C_Trainer:1254-1276, off. 33805-34436). Count is truncated to int. | [code] |
| `OnPlayerDeath` | Str | `AB_C_Trainer.ReceiveAnyDamage`: if `Invincible?` return; `Health -= Damage`; if `Health <= 0`: `Deaths++`; switch on `OnPlayerDeath` (case-insensitive): `"RESPAWN"` -> respawn at random spawn point, `Health = MaxHealth`, `bot.OnBotKilledPlayer()`; `"END SESSION"` -> `HUDRef.EndSession()`, then `Health = MaxHealth` (AB_C_Trainer:2310-2334, off. 64478-65116); any other string falls into the respawn path. CDO default is `"Respawn"`; real files write `"RESPAWN"`. | [code] |
| Overlap volumes | (map actors) | `Kill_Block` overlap -> `Deaths++` + respawn; `End_Game_Block` overlap -> `EndSession()`; `Container` overlap -> `CheckEndGame(HUDRef)` / `CheckKill(self)` (AB_C_Trainer:2356-2362, off. 65590-65747). Zone semantics live in the map actors, not the Scenario. | [code] |

### 1.2 Player/trainer settings

| Property | Type | Semantics | Evidence |
|---|---|---|---|
| `DisablePlayerMovement?` | Bool | `DisablePlayerMov? = Scenario.DisablePlayerMovement?` at trainer setup (AB_C_Trainer:10295 off. 3828). Blocks movement input paths (off. 16560-16928, 29148-29846); `Player Frozen` guard stops `DistanceTraveled` accumulation (AB_C_Trainer:1627, off. 44243). | [code] |
| `DisableThirdPerson?` | Bool | `DisableThirdPerson? = Scenario.DisableThirdPerson?` (AB_C_Trainer:6351 off. 3740); if true, third-person view path is skipped (off. 1195, 6392-6420). | [code] |
| `RandomizeInitialPlayerSpawnPoint` | Bool | Used in `TPMainSpawn` (AB_C_Trainer:2397/2403/2417, off. 67008/67257/67784): selects randomized vs fixed initial player spawn point. | [code] |
| `FixedHFOVRange?`, `HFOVRangeMin`, `HFOVRangeMax` | Bool, Float, Float | `EffectiveFOV = SelectFloat(FClamp(EffectiveFOV, HFOVRangeMin, HFOVRangeMax), EffectiveFOV, FixedHFOVRange?)` (AB_C_Trainer:3636-3637 off. 1538-1637; also 74805/74842, 4249-4250). When true the effective horizontal FOV is clamped to `[HFOVRangeMin, HFOVRangeMax]`; min > max would make FClamp return min. | [code] |

### 1.3 Bot spawning (`AI_Spawner_Manager`)

General selection: `Bots`, `BotsWeight`, `BotsGroups` are parallel arrays indexed by the same bot
index `i` (`Bots.Length == BotsWeight.Length == BotsGroups.Length`; format doc §7).
`BotNumber` = target number of live spawned bots.

| Property | Type | Semantics | Evidence |
|---|---|---|---|
| `BotNumber` | Int | `Update Bots Number(New)`: if `New < BotNumber`: destroy spawned bots above the new count and trim pool; if `New > BotNumber`: `Add Bots To Pool(false, New-BotNumber)`; then `BotNumber = New`. Initialized at spawner start; changed at runtime by `UPDATE BOT AMOUNT` events. | [code] AI_Spawner `Update Bots Number` |
| `SpawningSystem` | Str | `LoadScenarioVariables`: `"NORMAL"` -> `InstantSpawning? = false` + load; `"INSTANT"` -> `InstantSpawning? = true` + load; **any other string returns early without loading any spawner variables** (all spawner fields stay at their previous/zero defaults). | [code] AI_Spawner `LoadScenarioVariables` |
| `CustomSpawnDelay?` | Bool | Enables random spawn delay when not `InstantSpawning?`. | [code] |
| `CustomSpawnDelay`, `CustomSpawnDelayMax` | Float, Float | Delay before the next spawn = `RandomFloatInRange(CustomSpawnDelay, FMax(CustomSpawnDelay, CustomSpawnDelayMax))`. So `Max` is clamped up to `Min`; `Max == 0` means fixed `Min`. Delay is applied **between** spawns (after a successful spawn `UseCustomSpawnDelay = true`, `SkipFirstSpawnDelayTemp = false`); when the delay timer fires it sets `UseCustomSpawnDelay = false` and the next 50 Hz tick spawns. With no delay, the limit is the 0.02 s spawn tick. | [code] AI_Spawner `Spawn AI`, `Spawn Delay Ended` |
| `SkipFirstSpawnDelay?` | Bool | Init: `SkipFirstSpawnDelayTemp = SkipFirstSpawnDelay?`. If true, the first spawn happens without waiting for `CustomSpawnDelay`; if false the first spawn also waits the random delay. | [code] AI_Spawner `Start Spawning AI`, `Spawn AI` |
| `Enable Spawn Bots Threshold?`, `Spawn Bots Threshold` | Bool, Float | Gate in the spawn loop uses `LessEqual(LastIndex(SpawnedBots)+1, Spawn Bots Threshold)`. Corpus has Threshold = 0 in all files, so effectively absent. Exact gating polarity/off-by-one not re-verified end-to-end. | [code] partial; **[infer]** semantics = cap on concurrent spawned bots |
| `SpawnInOrderBots?` | Bool | If cycling is off and this is true: next bot profile index `CurrentRndN++`, wrap to 0 at end of `Bots`. Otherwise weighted random. | [code] AI_Spawner `Spawn AI`, `Get Random Weight` |
| `BotsWeight` | Array<Float> | Weighted pick: if weights length <= 1 -> index 0; else prefix-sum ranges over cumulative weights in a map, `r = RandomFloatInRange(0, TotalWeight)`, first range containing `r` (inclusive both ends) gives the bot index. (Map-key ordering caveat; corpus weights are all 1.0.) | [code] `Get Random Weight` |
| `CycleBotProfiles?` | Bool | If true, selection walks a copy of `Bots`/`BotsWeight` (`CycleBotsArray`/`CycleBotsWeightsArray`, created from `Bots`/`BotsWeight` when empty). Each successful spawn removes the chosen profile from the cycle arrays. When the cycle arrays are empty, `OnBotCycleFinished` is consulted. | [code] |
| `OnBotCycleFinished` | Str | `"END SESSION"` -> `Stop AI Spawner` + `HUDRef.EndSession()`; any other value (observed `"RESET CYCLE"`) -> rebuild cycle arrays, pick a random profile, set `SelectedNextBotN? = true`. | [code] |
| `Cycle Bot Profiles Only With Events?` (class spelling, capital `W`; files mostly `with`) | Bool | With `Enable Events?`: initial profile is selected in `Init Events` and held until an event cycles bots (no per-spawn cycling). The spawner reads the class spelling. Reader must accept both spellings (format doc §7). | [code] AI_Spawner `LoadScenarioVariables`, `Init Events` |
| `BotsGroups` | Array<Int> | Per-bot spawn-point group id (1-based values in corpus): chosen bot index -> `BotsGroups[CurrentRndN]` -> `GetNextSpawnPoint(GroupID)` picks among map AISpawnPoints with that `GroupID`. | [code] |
| `SpawnInOrderID?` | Bool | Spawn-point choice: if true deterministic next point in the group's `Spawns[]` (wrap, skip `isDisabled`); else random point (skip `isDisabled`). | [code] |
| `DisableSpawnOverlapProtection?` | Bool | If true, no spawn-point protection is registered/checked (passed to bot spawn as `DisableSpawnProtection?`). | [code] |
| `SpawnOverlapProtectionDurationType` | Str | `"TIME"` -> `NextSpawn.DisableSpawn(shape, radius, boxScale, SpawnOverlapProtectionTime)`; `"BOT LIFETIME"` -> `InitDisableSpawnBotLifetime` + `bot.KeepSpawnsDisabledBotLifetime = true`. CDO default `"TIME"`. | [code] |
| `SpawnOverlapProtectionShape` | Int | 0/1; passed with radius and box vector to the bot's `DisableSpawn`. 0 = sphere/radius (uses `...Radius`), 1 = box (uses `...BoxScale` vector). | [code] pass-through; **[infer]** 0=sphere,1=box from fields |
| `SpawnOverlapProtectionRadius` | Float | Radius for shape 0 (world units). | [code] |
| `SpawnOverlapProtectionBoxScale` | Vector | Box extents for shape 1. CDO `(0,0,0)`. | [code] |
| `SpawnOverlapProtectionTime` | Float (s) | Protection lifetime when type is `"TIME"`. | [code] |
| `SpawnOverlapProtectionRefreshBeforeSpawning?` | Bool | If true, before picking the next spawn point, disable the spawns of all currently spawned bots. Then `NextSpawn.IsAnyBotInRange?` check decides. | [code] |
| `SpawnCollisionHandling` | Str | Mapped in `LoadScenarioVariables` to an int passed to bot spawn: `"ALWAYS SPAWN, IGNORE COLLISIONS"` -> 1; `"TRY TO ADJUST LOCATION,  BUT ALWAYS SPAWN"` -> 2; `"TRY TO ADJUST LOCATION,  DON'T SPAWN IF STILL COLLIDING"` -> 3; `"DO NOT SPAWN"` -> 4; unknown string falls through to 1. Note the **two spaces** after each comma. | [code] |

Spawn transform: `GroundPoint = MakeTransform(spawn.GroundPoint.XY, Z = spawn.GroundPoint.Z + CurrentBotProfile.CapsuleHeightMin, MakeRotator(0, pitch, yaw), spawn scale)`; if the bot profile has `KeySpawnHeightFromGround?` or `SpawnInAir?`, the raw spawn transform is used instead; `GroundDistance = spawn.GroundDistance` (all from the map spawn point / bot `.bot` profile) [code] AI_Spawner `Spawn AI`/`Spawn Bot From Pool`. Bot actors are `AB_M_BOT_C` spawned from the pool with `Get Config()` (`Config.cfg`); pool is created via `Add Bots To Pool` and reset by `Reset Bots Pool` [code].

### 1.4 Scoring

`T_HUD` holds `CurrentScore` (int), `ExtraScore` (int), `FinalScore` (float). `ReloadScenario`
copies the scoring fields from the Scenario SGO (T_HUD:161-165) and starts scoring timers
(T_HUD:1319-1336).

| Property | Type | Semantics | Evidence |
|---|---|---|---|
| `ScoringSystem` | Str | `"NORMAL"`, `"DISTANCE TRAVELED"`, `"MOVEMENT BASED (L/R)"`, `"MOVEMENT BASED (F/B)"`, `"CONDITIONAL (AIMER7)"`, and since version 2.2 `"MOVEMENT PENALTY (L/R)"`. Only these exact (case-insensitive `StriStri`) strings trigger the extra behaviours below; anything else behaves as `NORMAL` (CurrentScore + ExtraScore). | [code] T_HUD:803, 1320-1331 |
| `StrafeMovementSpeedThreshold` | Float | The share of `MaxWalkSpeed` that the level speed of the player must reach. Below it, the time of the current strafe is 0 and `DistanceTraveled` does not grow. So it matters for all systems but `NORMAL` and `CONDITIONAL (AIMER7)`. New in version 2.2; before, it was always 0.9999, which is also the value of a file without it. | [code] `AB_C_Trainer` ubergraph 10385, 43802-43981 |
| `ScorePerKill` | Float | `UpdateScoreKill(KilledBotTimeAlive, Multiplier)`: `add = round(ScorePerKill * Multiplier / (DivideByLifetime(ScorePerKill) ? KilledBotTimeAlive : 1))`; `CurrentScore += add` (T_HUD:514-520 off. 14722-14952). Then KillLimit check. | [code] |
| `DivideByLifetime(ScorePerKill)` | Bool | Denominator switch in the kill score formula above. | [code] T_HUD:517 |
| `ScorePerBodyHit` | Float | `UpdateScoreBody(Multiplier)`: `CurrentScore += round(ScorePerBodyHit * Multiplier)` (T_HUD:1470-1474). | [code] |
| `ScorePerHeadshot` | Float | `UpdateScoreHeadshot(Multiplier)`: `CurrentScore += round(ScorePerHeadshot * Multiplier)` (T_HUD:1479-1482). | [code] |
| `ScorePenaltyPerWeaponReload` | Float | At the start of each reload: `CurrentScore = max(CurrentScore - round(value), 0)`, if the value is above 0. New in version 2.1. | [code] T_HUD:1571-1576 |
| `PrimaryScoreMultiplier` | Str | Applied to `FinalScore` in `CalculateScore` after the base sum; see formula below. Matches: `ACCURACY`, `CRITICAL RATE`, `DAMAGE DONE`, `KILLS/DEATHS`, `TIME REMAINING`; `NONE`/unknown = no-op. | [code] T_HUD:812-841 |
| `SecondaryScoreMultiplier` | Str | Same list and same operations, applied after the primary multiplier (both may be set; they compose). | [code] T_HUD:847-875 |
| `MB_TimeRange_1..4` | Float (4 records) | Movement-based bonus tiers (seconds). | [code] T_HUD:1291-1318, 1369-1396 |
| `MB_RangeMultiplier_1..4` | Float (4 records) | Multiplier per tier: bonus = `trunc(MB_BonusPoints * MB_RangeMultiplier_i)` for the first i with `MovementTime <= MB_TimeRange_i`. | [code] |
| `MB_MinValidTime`, `MB_ValidTimeLimit` | Float, Float | Bonus applies only while `MB_MinValidTime < MovementTime < MB_ValidTimeLimit` (both bounds checked; `<= MinValid` and `>= ValidTimeLimit` skip). | [code] T_HUD:1285-1290 |
| `MB_BonusPoints` | Float | Base points per check tick, multiplied by the tier multiplier, added to `ExtraScore` (int, truncated). | [code] |
| `MB_CheckInterval` | Float (s) | Repeating timer interval for L/R and F/B scoring timers (0.05 in all corpus files -> 20 checks/s while the movement condition holds). | [code] T_HUD:1320-1329 |
| `CS_BotLeftMov`, `CS_BotRightMov`, `CS_BotForwardMov`, `CS_BotForwardLeftMov`, `CS_BotForwardRightMov`, `CS_BotBackMov`, `CS_BotBackLeftMov`, `CS_BotBackRightMov` | Str | `CONDITIONAL (AIMER7)`: per-position requirement on the bot's movement direction relative to the player, values `LEFT`, `RIGHT`, `ANY IS VALID` (and `NONE` as "no movement" in the player state machine). Timer checks `CurrentConditionalMovement != "NONE"` and `CurrentPlayerMovement != "NONE"`; `"ANY IS VALID"` always scores, otherwise requires `CurrentPlayerMovement == CurrentConditionalMovement` (case-sensitive `StrStr` compare); success adds `trunc(CS_BonusPoints)` to `ExtraScore` per tick (T_HUD:1343-1359). Exact mapping of each `CS_Bot*Mov` to the position sector is not traced. | [code] partial; **[infer]** sector mapping |
| `CS_BonusPoints` | Float | Points per successful conditional check tick. | [code] T_HUD:1350-1353 |
| `CS_CheckInterval` | Float (s) | Repeating timer interval for conditional checks (`CMCheckInterval`). | [code] T_HUD:1330-1335 |
| `MP_MinValidStrafeTime`, `MP_ValidStrafeTimeLimit` | Float (s), Float (s) | `MOVEMENT PENALTY (L/R)`, new in version 2.2: a strafe is right while `MP_MinValidStrafeTime < MovementTime < MP_ValidStrafeTimeLimit`. At or over the limit, the penalty starts at once. | [code] `T_HUD` ubergraph 48615-48815, 49612 |
| `MP_MaxTimeWithStrafeTimeBelowMinTime` | Float (s) | The penalty starts when no strafe has been longer than `MP_MinValidStrafeTime` for more than this time. | [code] `T_HUD` ubergraph 49627-49835 |
| `MP_InvalidDirectionMaxTime` | Float (s) | The penalty starts when the player holds anything but only left or only right for more than this time during a strafe that is long enough. Ahead or back together with a side counts as wrong too. | [code] `T_HUD` ubergraph 48829-49488 |
| `MP_PointsPenalty`, `MP_PointsPenaltyInterval` | Float, Float (s) | While the penalty is on, `CurrentScore = max(CurrentScore - trunc(MP_PointsPenalty), 0)` every `MP_PointsPenaltyInterval`. It ends as soon as a strafe is right again. | [code] `T_HUD` ubergraph 49998-50127, 47388-47476 |

`CalculateScore` (T_HUD:799-876):

```
FinalScore = float(CurrentScore + ExtraScore)
if ScoringSystem == "DISTANCE TRAVELED": FinalScore += DistanceTraveled   // clamped by ResolveDistanceTraveled if DistanceTraveledLimit > 0
FinalScore = FinalScore ^ 2            // MultiplyMultiply_FloatFloat(x, 2.0) is the engine's power
apply PrimaryScoreMultiplier:          // if/else-if chain, first match only
  ACCURACY       -> FinalScore *= Accuracy / 100
  CRITICAL RATE  -> FinalScore *= CriticalRate / 100
  DAMAGE DONE    -> FinalScore *= DamageDone
  KILLS/DEATHS   -> FinalScore *= K / D
  TIME REMAINING -> FinalScore *= TimeLimit - Time Elapsed
  otherwise      -> unchanged
apply SecondaryScoreMultiplier the same way
FinalScore = sqrt(FinalScore)
UpdateCurrentScoreFormulas()
```

Notes: (a) `ExtraScore` (MB_*/CS_* ticks, and any other extra) is included in the base and is
therefore also squared and multiplied. (b) `UpdateScoreBonus(amount)` from events does
`CurrentScore += amount`; `UpdateScorePenalty(amount)` does `CurrentScore = max(CurrentScore - amount, 0)`
(T_HUD:51-54, 1514-1518). (c) `Accuracy = Hits/(Hits+Misses)*100` (AB_C_Trainer:1773-1785);
`CriticalRate = Headshots/Hits*100` (AB_C_Trainer:1302-1307).

### 1.5 Events (`Enable Events?`, `Events Amount`, `Events`, `Cycle Bot Profiles Only with Events?`)

Event struct fields (format doc §8): `EventTrigger`, `EventChance` (0..1), `SessionTime`,
`BotsCount`, `KillsRequired`, `IntervalMin`, `IntervalMax`, `EventTriggeredAmount`,
`EventsTriggered[]` (`EventTriggered`, `Weapon`, `WhitelistedBots`, `BotsCycleBehaviour`,
`BotsCycleIndex`, `NewBotAmount`, `PointsBonusAmount`, `PointsPenaltyAmount`).

- `Enable Events?` gates `Init Events`. `Events Amount` = number of event entries activated:
  the spawner loops `i = 0 .. Events Amount-1` (the array usually holds 10 entries but
  `Events Amount` is 1 or 2 in the corpus — later entries are ignored). [code] AI_Spawner `Init Events`
- Triggers:
  - `ON START` -> `Execute Event(i)` immediately during init.
  - `TIMER` -> repeating timer `Event_Timer_{i+1}` with a fresh `RandomFloatInRange(IntervalMin, IntervalMax)` delay each firing.
  - `SESSION TIME` -> fires when session seconds (`Main_GI` broadcast `NewTime`) `== SessionTime` (int).
  - `KILL COUNT` -> fires when `NewKills == KillsRequired` (int, exact equality).
  - `BOT COUNT` -> fires when spawned bot count (`NewBots`) `== BotsCount` (int, exact equality).
  - `ON KILL` -> every kill; `ON MISS` -> every miss. [code]
- On firing: roll `RandomBoolWithWeight(EventChance)`; on success loop
  `0 .. EventTriggeredAmount-1` over the first entries of `EventsTriggered` [infer: first N,
  not random pick]. Each triggered entry applies one effect: [code]
  - `SWITCH WEAPON`: `Weapon` looked up in the scenario's AdditionalWeapons map -> `player.Override Weapon`.
  - `DESTROY BOTS`: for each spawned bot, if its bot-name index `k` matches `WhitelistedBots` (compared as string; `k+1` per decompile, comma-split list) -> `bot.DisableSpawn()` + `bot.DisableBot(true, true)`.
  - `CYCLE BOTS`: only when `CycleBotProfiles?` is false. `FORWARD` (`+1 mod len`), `BACK` (`-1 mod len`), `RANDOM`, `INDEX` (`CurrentRndN = BotsCycleIndex-1`, valid 1..len); sets `SelectedNextBotN? = true` and `CurrentBotProfile`.
  - `UPDATE BOT AMOUNT`: `Update Bots Number(NewBotAmount)`.
  - `POINTS BONUS`: `HUDRef.UpdateScoreBonus(PointsBonusAmount)` (`CurrentScore += amount`).
  - `POINTS PENALTY`: `HUDRef.UpdateScorePenalty(PointsPenaltyAmount)` (`CurrentScore = max(CurrentScore - amount, 0)`).
- `Stop AI Spawner` clears event timers/dispatchers and the cycle gate/arrays [code].

---

## 2. Defaults when a property is absent

The class default object `Default__Scenario_C` was parsed sequentially out of
`Scenario.uexp` (export at offset 4156; tagged-property list ends at 18274). It contains
**only four** serialized (non-default) properties:

| CDO property | Default value |
|---|---|
| `SpawnOverlapProtectionDurationType` | `"TIME"` |
| `SpawnOverlapProtectionBoxScale` | `(0.0, 0.0, 0.0)` (Vector) |
| `OnPlayerDeath` | `"Respawn"` |
| `Events` | `Array<Scenario_Event_Entry_Struct>`, 10 default entries (tag size 13,953 bytes) |
| `StrafeMovementSpeedThreshold` (2.2) | `0.9999` |
| `MP_MinValidStrafeTime` (2.2) | `0.2` |
| `MP_ValidStrafeTimeLimit` (2.2) | `1.0` |
| `MP_MaxTimeWithStrafeTimeBelowMinTime` (2.2) | `0.75` |
| `MP_InvalidDirectionMaxTime` (2.2) | `0.25` |
| `MP_PointsPenalty` (2.2) | `5.0` |
| `MP_PointsPenaltyInterval` (2.2) | `0.1` |

Every other Scenario property is absent from the CDO, i.e. its engine default is zero/empty:
Int `0`, Float `0.0`, Bool `false`, Str `""`, Array empty. [code] CDO dump.

Consequences for the writer:

- A `.scen` record that is missing is **not** magically a "sensible" value. In particular
  `TimeScale` defaults to `0.0`, and `SetGlobalTimeDilation(0)` freezes the world — always write
  `TimeScale` (1.0 unless intentionally scaled). Likewise `TimeLimit` defaults to 0, `BotNumber`
  to 0, `Bots`/`BotsWeight`/`BotsGroups` to empty, `InfiniteTime?` to false (and then the
  real-time timer ends immediately once `UtcNow >= TimerEndTime`), `SpawningSystem` to `""`
  (which makes the spawner's `LoadScenarioVariables` return early without loading any spawner
  fields).
- Do not confuse "absent record" with "record present with zero value": the corpus files
  tag all their properties even when zero; a reader should apply the CDO default only when the
  record is truly absent.
- `OnPlayerDeath`: CDO is `"Respawn"`; corpus files write `"RESPAWN"`. Write `"RESPAWN"` for
  corpus compatibility; comparisons observed use case-insensitive `EqualEqual_StriStri`.
- Scenarios without the optional trailing `Events`/`Events Amount`/`Enable Events?` group simply
  have events disabled (`Enable Events?` default false, `Events Amount` 0).
- `SpawnOverlapProtectionDurationType` default `"TIME"`; the optional
  `SpawnOverlapProtectionShape`/`BoxScale`/`RefreshBeforeSpawning?` records default to 0 and are
  only present in newer-format files (format doc §7 variant table).

---

## 3. Enum behaviour

All enum-like fields are plain `Str` (or `Int` for `SpawnOverlapProtectionShape`); comparisons are
mostly `EqualEqual_StriStri` (case-insensitive), with a few `StrStr` (case-sensitive) sites
(e.g. `CurrentConditionalMovement` compare at T_HUD:1344) — preserve the documented casing.

| Field | Values / behaviour |
|---|---|
| `ScenarioType` | `CLICKING`, `TRACKING`, `SWITCHING` — metadata only. |
| `Difficulty` | `EASY`, `MEDIUM`, `HARD`, `VERY HARD` — metadata only. |
| `SpawningSystem` | `NORMAL` (not instant), `INSTANT` (instant). **Any other string** aborts spawner variable loading (fields keep prior/default values). |
| `OnBotCycleFinished` | `END SESSION` -> stop + end session; `RESET CYCLE` (or any other string) -> rebuild cycle and continue. |
| `SpawnOverlapProtectionDurationType` | `TIME` -> timed protection using `SpawnOverlapProtectionTime`; `BOT LIFETIME` -> protection lives while the spawned bot lives. Default `TIME`. |
| `SpawnOverlapProtectionShape` | `0` = radius shape (`SpawnOverlapProtectionRadius`); `1` = box (`SpawnOverlapProtectionBoxScale`). [infer] |
| `SpawnCollisionHandling` | `ALWAYS SPAWN, IGNORE COLLISIONS` -> 1; `TRY TO ADJUST LOCATION,  BUT ALWAYS SPAWN` -> 2; `TRY TO ADJUST LOCATION,  DON'T SPAWN IF STILL COLLIDING` -> 3; `DO NOT SPAWN` -> 4; unknown -> 1. Double spaces after commas are part of the strings. |
| `OnPlayerDeath` | `RESPAWN` -> respawn + `bot.OnBotKilledPlayer()`; `END SESSION` -> `EndSession()`; any other -> respawn path. CDO `"Respawn"`. |
| `ScoringSystem` | `NORMAL`; `DISTANCE TRAVELED`; `MOVEMENT BASED (L/R)`; `MOVEMENT BASED (F/B)`; `CONDITIONAL (AIMER7)`; unknown behaves like `NORMAL` (no extras). |
| `PrimaryScoreMultiplier`, `SecondaryScoreMultiplier` | `NONE`, `ACCURACY`, `CRITICAL RATE`, `DAMAGE DONE`, `KILLS/DEATHS`, `TIME REMAINING`; unknown = no-op. Both applied in order if set. |
| `CS_Bot*Mov` | `LEFT`, `RIGHT`, `ANY IS VALID` (player/bot movement states also include `NONE`, `FORWARD`, `BACKWARD`). |
| `EventTrigger` | `ON START`, `SESSION TIME`, `BOT COUNT`, `KILL COUNT`, `ON KILL`, `TIMER`, `ON MISS`. |
| `EventTriggered` | `SWITCH WEAPON`, `DESTROY BOTS`, `CYCLE BOTS`, `UPDATE BOT AMOUNT`, `POINTS BONUS`, `POINTS PENALTY`. |
| `BotsCycleBehaviour` | `FORWARD`, `BACK`, `RANDOM`, `INDEX` (`BotsCycleIndex` is 1-based). |
| `WhitelistedBots` | Comma-separated bot indices as strings; empty string in the whole corpus (meaning of empty = unknown, see §7). |

---

## 4. Gameplay loop details

**Startup.** `Main_GI.LoadScenario` loads Scenario/Map/Character/Weapon/Bots SGOs
(`Main_GI.txt:641, 2688`), spawns map content (objects, invisible walls, AISpawnPoints and
PSpawnPoints with `SpawnID`/`GroupID`, jump pads, teleporters, containers), then calls
`AI Spawner Manager.Initiate Spawner Manager(0, ScenarioSGO, Bots, AdditionalWeapons, false)`.
`T_HUD.ReloadScenario` copies scenario timing/scoring fields, applies `SetGlobalTimeDilation`,
and (when not `InfiniteTime?`) sets `TimerEndTime = UtcNow + TimeLimit`.
Spawner start (`Start Spawning AI`): stop old spawner; `Reset Bots Pool(false)`;
`Update Bots Number(BotNumber)`; reset spawn protections; `CurrentRndN = -1`,
`SelectedNextBotN? = false`, `LastSpawnIndex = -1`, `UseCustomSpawnDelay = true`,
`SkipFirstSpawnDelayTemp = SkipFirstSpawnDelay?`; `Init Events()`; repeating timer `"Spawn AI"`
every `0.02 s` (50 Hz). [code]

**Spawn tick (50 Hz).** `Check Game Focus`: if the game window is not foreground, `OpenPauseMenu()`.
While `LastIndex(SpawnedBots) < BotNumber - 1` (i.e. fewer than `BotNumber` alive):
if `Enable Spawn Bots Threshold?` gate passes (`LessEqual(LastIndex(SpawnedBots)+1, Spawn Bots Threshold)`),
and if count `>= BotNumber` destroy the excess last spawned bots and remove them from
`SpawnedBots`; otherwise:
1. If `!SelectedNextBotN?`, choose next profile: cycling (`CycleBotProfiles?` + cycle arrays, or
   skipped while `Cycle Bot Profiles Only With Events?` is active) -> in-order
   (`SpawnInOrderBots?`) -> weighted random (`Get Random Weight`). Sets `CurrentRndN`,
   `CurrentBotProfile`, `SelectedNextBotN? = true`.
2. Spawn delay (see §1.3): if `CustomSpawnDelay? && !InstantSpawning? && UseCustomSpawnDelay &&
   !SkipFirstSpawnDelayTemp` start timer with random `[Min, Max]` and return; on timer end
   `UseCustomSpawnDelay = false`.
3. Spawn point: group `BotsGroups[CurrentRndN]`; order (`SpawnInOrderID?`) or random; skip
   disabled points. If `SpawnOverlapProtectionRefreshBeforeSpawning?`, disable all current bots'
   spawns first; check `NextSpawn.IsAnyBotInRange?`.
4. Compute `GroundPoint` transform / `GroundDistance` (see §1.3), register overlap protection
   (unless `DisableSpawnOverlapProtection?`) according to duration type/shape/radius/box/time.
5. `Spawn Bot From Pool`: pop a random available bot actor from the pool and
   `Respawn Bot At Location & Initiate(BotsNames[CurrentRndN], GroundPoint, NextSpawn,
   ProtectTime, Shape, Radius, BoxScale, GroundDistance, DisableProtection?, DebugBots?,
   SpawnCollisionHandling(int), Bot Scale Multiplier 1, CurrentBotProfile)`. On success:
   `SpawnedBots.Add`, remove from pool, bind `OnBotDisabled`, remove from cycle arrays if
   cycling; `SelectedNextBotN? = false`; `SpawningBot? = false`; after a successful spawn
   `UseCustomSpawnDelay = true`, `SkipFirstSpawnDelayTemp = false`.
6. `OnBotDisabled(bot)` (bot killed/disabled): return to pool, remove from `SpawnedBots`,
   broadcast `On Bots Count Changed(SpawnedBots.Length)`. [code]

**Hits / headshots / kills.** `AB_C_Trainer.Hit`:
- If `OnlyHeadshot?` and neither `HitBoneName == "head"` nor `HitComponent == target.c_head`:
  the hit is rejected (no `Hits++`, no damage, no score) (AB_C_Trainer:1279-1286). Whether the
  rejected hit also counts as a miss is not shown in the traced region.
- Otherwise `Hits++`; headshot = bone `"head"` OR component `c_head`; if headshot `Headshots++`,
  `CriticalRate = Headshots / Hits * 100`; `CalculateHit(isHeadshot, Body Hit Score Multiplier,
  Headshot Score Multiplier)` -> `UpdateScoreHeadshot(mult)` or `UpdateScoreBody(mult)`
  (AB_C_Trainer:1302-1321, 1767-1772); damage = `SelectFloat(HeadDamage, BodyDamage, headshot)`
  from the bot profile; `ApplyDamage`; `DamageDone += damage`; `UpdateAccuracy()`. [code]
- `Miss`: see `EndGameOnMiss?` above. Accuracy = `Hits / (Hits + Misses) * 100`; if no shots yet,
  accuracy is left unchanged (AB_C_Trainer:1773-1785). [code]
- `CalculateKill(KilledBotTimeAlive, Multiplier)` (invoked as a custom event with bot-supplied
  parameters): `HUDRef.UpdateScoreKill(KilledBotTimeAlive, Multiplier)`,
  `Kills++`, `SetKillTime()` (AB_C_Trainer:1760-1766). `CalculateKillTTK`: if
  `ConsecutiveTargetHits > 1` then `LastTTK = GameTime - FirstHitTime` else 0;
  `TimeBetweenKills = GameTime - LastKillTime` (AB_C_Trainer:1654-1698, 1760-1772). [code]
  Note `T_HUD.Kills` (kill-limit counter, incremented inside the HUD ubergraph) and
  `AB_C_Trainer.Kills` (stats counter) are two separate counters. [code]

**Death.** See `OnPlayerDeath` in §1.1/§3. `Invincible?` (bot/character profile) blocks damage.
`Kill_Block` / `End_Game_Block` / `Container` overlaps are handled in `AB_C_Trainer:2356-2362`. [code]

**Movement-time stats.** Each tick: `CurrentMovementTime += GetWorldDeltaSeconds()`; if
`VSizeXY(Velocity) < MaxWalkSpeed * StrafeMovementSpeedThreshold` (always `0.99989998` before version 2.2) ->
`CurrentMovementTime = 0`. `DistanceTraveled += GetWorldDeltaSeconds() * 20.0` while
`Player Frozen` is false (AB_C_Trainer:1619-1635, off. 43971-44403). Because
`GetWorldDeltaSeconds` is time-dilated, `TimeScale` scales both traversal distance and
`MovementTime` [infer from UE semantics]. [code]

**Movement-time bonuses from character profile (not scenario).** `LeapBonusLR`/`LeapBonusFB` come
from `CharacterSGO` (AB_C_Trainer:3733-3734). When the player performs a leap/blink, the trainer
awards `HUDRef.UpdateScoreBonus(trunc(LeapBonusLR))` or `trunc(LeapBonusFB)` depending on the
left/right and forward/back movement state combination (AB_C_Trainer:725-753, 820-840). Not a
Scenario property; listed so ports do not mistake it for one. [code]

**End conditions** (all call `T_HUD.EndSession` -> `CalculateScore`, stop timers/scoring timers,
`ClearSpawning(false)`, pause, show end screen, save stats; T_HUD:325-370):
1. Real-time timer expiry (`TimeLimit`, unless `InfiniteTime?` true / forced true outside challenge).
2. `KillLimit?` true and `Kills == KillLimit`.
3. `EndGameOnMiss?` and `Misses >= trunc(EndGameOnMissCount)` (after start overlay hidden).
4. `OnPlayerDeath == "END SESSION"` on player death.
5. `OnBotCycleFinished == "END SESSION"` when a cycling profile pool is exhausted.
6. Overlap of `End_Game_Block`.
7. `TimePenalty` reducing remaining time to <= 0 (only if something calls `TimeBonus`/`TimePenalty`; no caller found in the six decompiled BPs — see §7).

**Win/lose.** There is no explicit "win" flag in the Scenario: a session ends by one of the
conditions above and `End_Session` shows the score; ranked/verified checks happen in
`End_Session` (`Gamemode`, `IsRanked?`, etc.). [code] T_HUD 325-370; End_Session.

**Map / transform / scale.** `Map` is resolved to `Maps/<Map>.map` and its actors placed by
`Main_GI` (objects, walls, spawn points with `SpawnID`/`GroupID`, jump pads, teleporters,
containers). `MapScale` is not read by any of the six decompiled BPs or the spawner; no runtime
effect could be evidenced (see §7). [code] grep; `Main_GI` loading block.

---

## 5. Save/load invariants from Blueprint load/save code

Full binary/container details are in `docs/aimbeast-scen-format.md` (§§2-12). What the Blueprint
code adds:

- Load: `Main_GI` uses `RamaFileIO_GetFiles(Folder, ..., ".scen")` ->
  `RamaSave_LoadStaticDataFromFile` -> `Cast<Scenario_C>`; the object is addressed by property
  name via the RamaSaveSystem tagged-property stream. No validation of enum strings or ranges
  happens in the decompiled load path; unknown strings degrade as listed in §3. [code]
- The class descriptor in `Scenario.uasset` spells record 80 `Cycle Bot Profiles Only With
  Events?` (capital `W`; the spawner reads that spelling), while 17 corpus files store lowercase
  `with` and 3 store capital `With` (format doc §7). A reader must accept both; a writer must
  preserve the record name exactly as read. [code] `LoadScenarioVariables`; format doc §7.
- Canonical 81-record order; all files are order-preserving subsequences (format doc §7).
  Missing optional groups (`Events`, `Events Amount`, `Enable Events?`,
  `Cycle Bot Profiles Only with Events?`, `DistanceTraveledLimit`, `CustomSpawnDelayMax`,
  threshold fields, overlap shape fields, etc.) are valid older-format files; §2 gives the
  effective defaults.
- CDO has only the 4 tagged props listed in §2, and since version 2.2 the 7 new ones; everything else serializes as zero/empty
  defaults, so a writer that omits a property changes gameplay (notably `TimeScale = 0`).
- `GameVersion` is appended by the game and absent from `Scenario.uasset`; preserve it and do
  not interpret it.
- `Events`: `Events Amount` (1 or 2 in real files) is the active count, independent of the
  array's fixed 10 entries; trailing entries are ignored at runtime. `EventsTriggered` entries
  come in a 6-tag required form and an 8-tag form adding `PointsBonusAmount` +
  `PointsPenaltyAmount` (format doc §8) — keep whichever form the file had.
- Writer invariants (head/name table, GUIDs, sizes, `P = value_end - 4`, zlib chunk framing,
  record header) are in `docs/aimbeast-scen-format.md` §12; nothing in the Blueprint code
  contradicts them, and the decompiled save path (`RamaSave_SaveOnlyStaticToFile`) round-trips
  whatever tagged properties the object carries.

---

## 6. Porting implications (KovaaKs -> Aimbeast)

- **Time.** `TimeLimit` is wall-clock seconds (`UtcNow`), while `TimeScale` changes simulation
  speed (`SetGlobalTimeDilation`). Effective simulated time = `TimeLimit * TimeScale` (plus
  movement; `DistanceTraveled`/`MovementTime` are delta-scaled). If a KovaaKs scenario models
  "time limit at speed X", keep `TimeScale` and shorten `TimeLimit` by the same factor rather
  than expecting the timer to dilate. `InfiniteTime?` is forced true outside challenge mode
  (T_HUD:155-157) — a finite timer is only honoured when `IsChallenge?` is true.
- **Units.** `TimeLimit`, `TimeCap`, spawn delays, overlap protection time, intervals are
  seconds (floats); distances/radii/box extents are world units; angles/FOV are degrees;
  `ScorePer*`, `MB_*`, `CS_*`, `Points*` are in score points (floats truncated/rounded per
  formula). `TimeScale` is a multiplier (1.0 = stock speed; 2.5 observed).
- **Zero defaults are dangerous.** Always write `TimeScale` >= 1.0 (CDO default 0 freezes the
  world), `SpawningSystem` (`"NORMAL"` or `"INSTANT"` — any unknown string silently skips
  loading all spawner variables), `Bots`/`BotsWeight`/`BotsGroups` (equal lengths, non-empty),
  `BotNumber` > 0, `Map`, `CharacterProfile`, `ScorePer*` and `ScoringSystem = "NORMAL"`, plus
  `KillLimit? = false` or `KillLimit` consistent, and `InfiniteTime?` appropriate for your mode.
- **Kill limit.** `KillLimit` is compared as float equality against the integer kill count and
  only when `KillLimit?` is true; write an integer-valued float and set `KillLimit? = true`.
- **Spawn delays.** `CustomSpawnDelay` is the minimum and `CustomSpawnDelayMax` the maximum, but
  the code uses `FMax(CustomSpawnDelay, CustomSpawnDelayMax)` — a `Max` of 0 or below `Min`
  means a fixed minimum delay. The delay applies between spawns, and before the first spawn
  unless `SkipFirstSpawnDelay? = true`. Minimum spawn interval is otherwise the 50 Hz tick
  (0.02 s). To get instant refills use `SpawningSystem = "INSTANT"` and/or
  `DisableSpawnOverlapProtection? = true`.
- **1-based vs 0-based.**
  - `BotsGroups` ids are 1-based group ids matching map AISpawnPoints `GroupID`.
  - `BotsCycleIndex` in `CYCLE BOTS`/`INDEX` is 1-based (`CurrentRndN = BotsCycleIndex - 1`,
    valid range 1..len).
  - `WhitelistedBots` uses 1-based bot numbers as decimal strings (comma-separated); the
    decompile compares against `k+1` where `k` is the 0-based index into `Bots`.
  - `Events Amount` counts active events starting from index 0 (first N entries only).
  - `EventTriggeredAmount` counts the first N entries of `EventsTriggered` (observed 1 of 4).
  - `KillLimit`/`SessionTime`/`KillsRequired`/`BotsCount` fire on **exact equality** with the
    integer counter — a trigger value of 0 for `BOT COUNT` fires when the count is 0, etc.
  - `SpawnInOrderBots?`/`SpawnInOrderID?` advance and wrap; `SpawnOverlapProtectionShape` is an
    int enum 0/1, not a string.
- **String enums are exact.** `SpawnCollisionHandling` values contain two spaces after each
  comma; write the exact strings from §3. Comparisons in the hot paths are case-insensitive
  `StriStri`, but `CONDITIONAL (AIMER7)` uses case-sensitive `StrStr` in the timer — keep the
  documented casing exactly.
- **Scoring.** The score is `sqrt((CurrentScore + ExtraScore)^2 * primary * secondary)`, so without
  multipliers it is the sum itself. One ACCURACY multiplies it by the square root of the accuracy,
  and ACCURACY twice by the accuracy itself. The same holds for the other multipliers. `KILLS/DEATHS` multiplies by `Kills/Deaths` (0 deaths = inf/huge
  -> avoid `KILLS/DEATHS` unless the scenario guarantees deaths, e.g. `OnPlayerDeath = "END SESSION"`
  or high `EndGameOnMissCount`). `TIME REMAINING` multiplies by `TimeLimit - Time Elapsed`
  (can go negative if time is extended; prefer finite-time sessions). Movement-based
  (`MB_*`/`CS_*`) points go into `ExtraScore` per check tick (20/s at 0.05 s), so they are
  squared and multiplied too; keep `MB_CheckInterval` / `CS_CheckInterval` > 0 (0 would be a
  degenerate timer).
- **Score per hit** uses bot-profile multipliers (`Body Hit Score Multiplier`,
  `Headshot Score Multiplier`) supplied by the target bot; with `0` in `ScorePerBodyHit` /
  `ScorePerHeadshot` those terms vanish. `OnlyHeadshot? = true` + `ScorePerHeadshot > 0` gives a
  pure headshot mode; remember rejected body hits may still count misses (verify in-game).
- **Events vs. direct fields.** `Events` only run with `Enable Events? = true`; only the first
  `Events Amount` entries are live. `OnBotCycleFinished = "END SESSION"` combined with
  `CycleBotProfiles?` is a clean "kill N bot profiles then end" mode. `Cycle Bot Profiles Only
  With Events?` requires events to cycle bots — without events the spawner holds the initial
  profile forever.
- **Map content.** `Map` is a name reference to a `.map` asset; maps carry spawn points
  (`GroupID`, `SpawnID`), colliders, zones and transforms. `MapScale` is not evidence-backed at
  runtime — do not rely on scaling via it. Anything KovaaKs-specific that Aimbeast has no
  equivalent for (e.g. arbitrary per-target movement scripts, dynamic map geometry) must be
  approximated by map actors/bot profiles; scenario properties alone cannot express it.
- **Metadata-only fields.** `ScenarioType`, `Difficulty`, `GameVersion` do not affect gameplay;
  set them for catalogue consistency but do not expect engine behaviour.
- **Diagnostics.** `TimeBudget`: `TimeBonus`/`TimePenalty` exist in the HUD but no caller among
  the decompiled BPs was found; treat `EnableTimeCap?`/`TimeCap` as inert unless a gameplay
  path (maybe map container/event) calls them. `DistanceTraveledLimit` only clamps in
  `DISTANCE TRAVELED` mode; it is not a session-end condition.

---

### 6.1 Limits that matter for ports

Each limit names where it comes from. Those of AimPort are its own choices, not limits of the game.

| Limit | Value | Source |
|---|---|---|
| Checks of the spawner whether a bot has to appear | 50 a second | spawn tick, §4 [code] |
| Fastest way for a bot to appear somewhere else again and again | a life just under 0.04 s, so 25 times a second | `LifeTime` ends with `Disable Bot`, the next check spawns it (`AB_M_BOT.txt` L2548-2550) [code] |
| Spawn points used in order | all points of the map, whatever their group, wrapping around | `SpawnInOrderID?`, docs/aimbeast-decompiled-gaps.md [code] |
| Movement profiles of a bot | 10 (`MovementProfile01` to `MovementProfile10`), in order with own times if `CycleMovementProfiles?` | bot SGO [code] |
| Flight up and down | one setting per bot (`FlyUp*`, `FlyDown*`), for all its movement profiles | bot SGO [code] |
| Events of a bot | 5 slots (`EventTrigger_1` to `EventTrigger_5`) | bot SGO [files] |
| Events of a scenario | 10 entries in every known file | scenario SGO [files] |
| Recorded movement (`.tds`) | level directions only: Idle, Forward, Back, Left, Right and the four diagonals, played in parts of 6 steps from random places. One with 7 entries always plays the same 6 steps | `UpdateMovementTDS`, `AB_M_BOT.txt` L855-900 [code] |
| Paths or waypoints | none, in bots and maps | docs/porting-profiles.md [files] |
| Launch pads | fire once when a body begins to touch them, and replace its whole speed; how many a map can have is not known | `launch_pads.tsv`, C-041 and C-052 [code] |
| Scoring systems | one per scenario | `ScoringSystem`, §1.4 [code] |
| Spawn points for bots that AimPort writes | 2,000 if places are areas that it divides into points (the largest known map has 1,887), 5,000 if all places are single points or would get fewer than 8 points each (C-073 in porting-followup.md) | AimPort |

## 7. Unknowns (not fabricated)

1. **`MapScale`** — no reference in the six decompiled BPs or the AI spawner; runtime effect
   unknown (likely editor-only or applied in map SGO loading not covered here). Do not port a
   KovaaKs scale factor onto it without testing.
2. **`ScenarioType` / `Difficulty`** — metadata/UI only in all inspected code.
3. **Bot-side code not decompiled** (`AB_M_BOT` / `AB_M_BOT_C`, `c_head` component, bot
   health/damage, `Headshot Score Multiplier` / `Body Hit Score Multiplier`,
   `KilledBotTimeAlive`, `OnBotKilledPlayer`, `KeySpawnHeightFromGround?`, `SpawnInAir?`,
   `CapsuleHeightMin`, `DisableBot`, `Get Config()` / `Config.cfg`): the `Multiplier` passed into
   `CalculateKill` and how `KilledBotTimeAlive` is measured come from bot code not inspected.
   Bot movement/AI target selection is likewise outside these files.
4. **Spawn threshold gate** — exact polarity/off-by-one of `LessEqual(LastIndex(SpawnedBots)+1,
   Spawn Bots Threshold)` and whether the threshold counts live bots or spawn index; all corpus
   files have `Spawn Bots Threshold = 0`.
5. **`WhitelistedBots`** — numbering is 1-based-in-string per decompile, comma-split; all real
   files store the empty string, so what empty means for `DESTROY BOTS` (all bots vs. none) is
   not verified.
6. **`Update Bots Number` shrink off-by-one** — decompile shows destroying from index `New+1`
   onward; not re-verified in game. `Update Bots Number` also interacts with the pool size
   (`Add Bots To Pool(false, delta)`).
7. **`TimeBonus` / `TimePenalty`** — implemented in `T_HUD` (including `TimeCap` clipping and
   `EndSession` at <= 0) but no caller found in the decompiled BPs; which actor/event invokes
   them is unknown.
8. **`CS_*` conditional scoring** — timer logic and `"ANY IS VALID"` path read; the mapping of
   the eight `CS_Bot*Mov` fields to player/bot relative sectors and the full `CurrentPlayerMovement`
   state machine were not traced. `CS_CheckInterval` timer is armed alongside a second timer
   (`CMCheckTimer`) whose exact update relationship is not fully traced.
9. **`IsChallenge?` semantics** — which modes make it true (and thus when
   `InfiniteTime? = false` is honoured) was not verified; `ReloadScenario` forces `InfiniteTime?`
   true when it is false.
10. **RamaSave loader strictness** — whether unknown/extra tagged records or duplicate names are
    ignored/rejected by `RamaSave_LoadStaticDataFromFile` is not in the decompiled Blueprint
    code (native RamaSaveSystem plugin).
11. **Default `Events` contents** — the CDO's 10-entry default `Events` array was skipped by
    size (13,953 bytes); its field values were not decoded.
12. **`MultiplyMultiply_FloatFloat`** — solved: it is the engine's `Power (float)`, so `x ^ 2` at both
    sites (T_HUD:807 and GetScore T_HUD:2305). The text of the formula in the game shows a square too.
13. **`SpawnOverlapProtectionShape` 0/1** — inferred sphere/box from the radius vs. box fields
    passed to the bot's `DisableSpawn`; the bot-side shape implementation was not inspected.
14. **Game-build differences** (4.26.1 vs 4.27.2 files, missing optional records) — runtime
    behaviour of older files relies on CDO/zero defaults as described in §2; not tested in game.
15. **Engine/time-scaling detail** — `DistanceTraveled`/`MovementTime` use
    `GetWorldDeltaSeconds`, so they should scale with `TimeScale`; not directly verified in game.
16. **Kill vs. miss classification** for a rejected body hit under `OnlyHeadshot?` and the
    exact ordering of `Miss()` relative to `Hit()` in the trainer event graph were not fully
    traced.
