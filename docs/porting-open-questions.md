# Porting open questions: decompiled answers

Answers to twelve open questions about KovaaKs and Aimbeast, derived from the decompiled game
code, extracted Blueprint assets, format documents and corpus checks. Questions 1-8 concern
Aimbeast; questions 9-12 concern KovaaKs (question 12 compares KovaaKs FOV locking with
Aimbeast's HFOV range fields). This document complements `docs/porting-profiles.md`.

Every answer carries one of three tags, with its source named next to the claim:

- **[confirmed]** - directly verified from a decompiled native function, a decompiled
  Blueprint statement (dump line / bytecode offset), an extracted game asset, a format
  document, or a reproducible corpus/script measurement.
- **[inferred]** - derived from confirmed facts plus the stated assumption; not directly
  executed or validated in the running game.
- **[unresolved]** - cannot be decided from the available evidence; the missing evidence is
  named next to it.

Companion validation scripts added for these answers: `scripts/check_aimbeast_openq.py`
(Aimbeast `.map`/`.bot` corpus measurements) and `scripts/openq_corpus.py` (KovaaKs `.sce`
corpus statistics).

## Aimbeast

Evidence key used below (all temp paths live outside the repo):

- BP dumps: `kismet_pretty` text dumps of the game Blueprints, e.g. `AB_M_BOT.txt` (lines cited as "dump L####"), `AI_Spawner_Manager.txt`, `AI_Spawn.txt`, `AB_C_Trainer.txt`, `P_Spawn.txt`, plus the decompiled sources in `D:\Projects\aimbeast-reverse-engineer\notes\decompiled\` (`Aimbeast_Functions_Lib.txt`, `Main_GI.txt`, `AB_C_Trainer.txt`, `Pause_Menu.txt`). Bytecode offsets ("bc N") are the offsets printed in the same dumps; named functions that are 18-byte thunks forward into `ExecuteUbergraph_AB_M_BOT`, whose entries are printed at the top of `AB_M_BOT.txt` (dump L42-4546).
- Corpus checker: `scripts/check_aimbeast_openq.py` (new, run `python scripts/check_aimbeast_openq.py --json <tmp>/openq_report.json`; output 206 lines, exit 0). Corpus: 78 `.bot` files (3 game origin, 75 workshop) under the installed `Trainer/Bots` folders plus workshop folders, and 44 `.map` files (3 game, 41 workshop), parsed with `scripts/porting_map_scale.py` / `scripts/check_aimbeast_sgo.py` helpers.
- Native code: `Aimbeast-Win64-Shipping.exe`, static addresses from the unpacked image; asm excerpts in `<tmp>\openq\dec\*.asm`.

---

### 1. Folder / lookup order for .bot, .char, .weap, .map, .lmp, .tds

**[confirmed]** (decompiled Blueprint code; one sub-point **[inferred]**).

**Root directories**

- Installed root = `GetProjectDirectory()` (`KismetSystemLibrary.GetProjectDirectory`, i.e. `FPaths::ProjectDir`; typically `.../steamapps/common/Aimbeast/Aimbeast/`).
- Workshop cache root = `Aimbeast_Functions_Lib.Get Steam Cache Folder` (Aimbeast_Functions_Lib.txt L1216-1223, bc 0/28/123): `Replace(GetProjectDirectory(), "/common/Aimbeast/Aimbeast/", "/workshop/content/1100990/", 1)` -> `.../steamapps/workshop/content/1100990/`. **[inferred]** If the install path does not contain that exact substring the Replace is a no-op and the cache folder equals the project directory (standard UE `FString::Replace` semantics; not observed on the shipped Steam layout).

**Folder scenario path** - `Aimbeast_Functions_Lib.Load Scenario Data From Folder(Folder, ...)` (Aimbeast_Functions_Lib.txt L1-420, bytecode 16726):

| Asset | Path expression | bc |
|---|---|---|
| Scenario | first `*.scen` found by `RamaFileIO_GetFiles(Folder, ..., false, ".scen")`, `Array_Get(0)` (not joined by name) | 41/87/268 |
| Map | `Folder + "/" + <Map> + ".map"` | 808-959 |
| Character | `Folder + "/" + <CharacterProfile> + ".char"` | 1766-1918 |
| Character weapon | `Folder + "/" + <Character.Weapon> + ".weap"` | 2054-2206 |
| Possession TDS | `Folder + "/" + <PossessionMovProfile> + ".tds"` (only if EnablePossession?) | 2374-2525 |
| Event weapons | `Folder + "/" + <Weapon> + ".weap"` | 6267-6555 |
| Bots | `Folder + "/" + <Bot> + ".bot"` | 8184-8394 |
| Bot weapon | `Folder + "/" + <Bot.Weapon> + ".weap"` | 8566-8718 |
| TDS profile slots | `Folder + "/" + <MovementProfileNN> + ".tds"` | 9168-9713 |
| LMP profile slots | `Folder + "/" + <MovementProfileNN> + ".lmp"` | 12416-13030 |

There is no directory scan for these dependencies and no sub-folder per type: the workshop item folder is flat; every dependency is `<Folder>/<name><ext>`.

**Installed scenario path** - `Aimbeast_Functions_Lib.Load Scenario Data From Custom(Scenario, Load From Cache?, Workshop ID, ...)` (Aimbeast_Functions_Lib.txt L421-859, bytecode 17409):

- `Load From Cache? == true`: `Folder = Get Steam Cache Folder() + WorkshopID`, then `Load Scenario Data From Folder(Folder, ...)` (bc 412-499). `WorkshopID` is the numeric folder name (e.g. `2795104393`).
- `Load From Cache? == false`: everything under `GetProjectDirectory()`:
  - scenario `Trainer/Scenarios/<Scenario>.scen` (bc 100-275)
  - map `Trainer/Maps/<Scenario.Map>.map` (bc 1104-1295)
  - character `Trainer/Characters/<Scenario.CharacterProfile>.char` (bc 2102-2300)
  - character weapon `Trainer/Weapons/<Character.Weapon>.weap` (bc 2436-2631)
  - possession TDS `Trainer/Bots/TDS/<Character.PossessionMovProfile>.tds` if EnablePossession? (bc 2799-2994)
  - event weapons `Trainer/Weapons/<Weapon>.weap` (bc 6736-7067)
  - bots `Trainer/Bots/<BotName>.bot` (bc 8696-8946)
  - bot weapon `Trainer/Weapons/<Bot.Weapon>.weap` (bc 9118-9313)
  - TDS profile slots `Trainer/Bots/TDS/<MovementProfileNN>.tds` (bc 9763-10352)
  - LMP profile slots `Trainer/Bots/LMP/<MovementProfileNN>.lmp` (bc 10746-11335)
  - slots run 1..MovementProfilesCount; profile type (TDS vs LEGACY) selects which folder/extension is used.

**Bot-side lookups** - `AB_M_BOT.Load Data From Profile` (dump L5658-5764, bytecode 3625):

- Bot file:
  - TrainingBot? true -> `GetProjectDirectory() + "Trainer/Bots/TDS/Bots/" + ProfileName + ".bot"` (bc 525-730)
  - else OverrideProfilePath empty -> `GetProjectDirectory() + "Trainer/Bots/" + ProfileName + ".bot"` (bc 249/439/586)
  - else -> `GetProjectDirectory() + OverrideProfilePath + ProfileName + ".bot"` (bc 301/482)
  - load failure -> PrintString "Error loading: bot" (bc 1300)
- Movement profiles (slots 0..9 from `LocalBot.MovementProfile01..10`): type `"TDS"` -> `MovType = 0`, `GetProjectDirectory() + "Trainer/Bots/TDS/" + <Profile> + ".tds"`; type `"LEGACY"` -> `MovType = 1`, `GetProjectDirectory() + "Trainer/Bots/LMP/" + <Profile> + ".lmp"` (bc 1373-2689). Type string compare is `EqualEqual_StriStri` (case-insensitive).
- Weapon (if CanShoot?): `GetProjectDirectory() + "Trainer/Weapons/" + LocalBot.Weapon + ".weap"` (bc 2726-2921).

**Scenario list discovery (not file lookup)**

- Installed: `RamaFileIO_GetFiles(GetProjectDirectory() + "Trainer/Scenarios/", ..., ".scen")` (`Main_GI.Filter Unavailable Scenario In Routine`, Main_GI.txt L5715+; also `Pause_Menu.Get Scenario Data`).
- Workshop: `JoyFileIO_GetFilesInRootAndAllSubFolders(Get Steam Cache Folder(), ".scen")` (Main_GI.txt L5850-5866, bc 5217-5544), matched to a workshop entry by `GetPath(file) EndsWith WorkshopID` (Main_GI.txt ~L5897-5984). The workshop catalogue is cached in `GetProjectDirectory() + "Trainer/workshop_cache.wspc"` (`Main_GI.Cache Workshop List` / `Get Cached Workshop List`, Workshop_Cache object).
- Raw-byte scan of the paks: `"1100990"` occurs in pakchunk0 `Aimbeast_Functions_Lib.uexp` and in pakchunk113 UI assets (Menu, Scenarios_Library, Invite_Player, Player_Info, Report_Bug, Send_Feedback, Customize/Report_Score).

**Search order / overrides / by-name** (answer)

- Lookup is by direct path construction only. There is no directory listing and no search across a list of folders for `.bot/.char/.weap/.map/.lmp/.tds` files inside a scenario load. Failure is reported through `Has Errors?` / "Invalid Map: {Name}" style messages in `Load Scenario Data From Folder` (e.g. bc 808-959); neither loader retries in the other root.
- Workshop items are self-contained flat folders (`workshop/content/1100990/<WorkshopID>/...`) and installed scenarios use the installed `Trainer/...` layout; a workshop scenario therefore never overrides an installed file by filename, and an installed scenario never reads a workshop folder. "By name": installed scenario = `Trainer/Scenarios/<Scenario>.scen`; workshop scenario = selected by folder = WorkshopID (first `.scen` inside), or by a scenario-list row carrying that WorkshopID. The workshop only extends the scenario list; it does not shadow installed content.
- The bot-side `Trainer/Bots/TDS/Bots/` sub-folder is used only when `TrainingBot?` is set (the `Bots/IDLE` and `Bots/SPHERE FRENZY L` test bots); all shipped scenario bots live in `Trainer/Bots/<name>.bot`.

---

### 2. What MapScale scales

**[confirmed]** only UI/schema references exist; **[unresolved]** whether any native code reads the property.

- Raw-byte scan (ASCII + UTF-16LE, keys `MapScale`, `Map_Scale`, `mapScale`, `MapScaleMultiplier`) of all 22 extracted paks: 7776 files, 5974 `.uasset/.uexp`, including pakchunk 108 (1379 files) and pakchunk 114 (177 files) which the earlier notes had not scanned. Exactly 3 files hit:
  - `SGOs/Scenario.uasset` (pakchunk 111) - schema property definition
  - `UI/Secondary/Play/Custom/New_Scenario.uasset` (pakchunk 113)
  - `UI/Secondary/Play/Custom/Scenario_Settings.uasset` (pakchunk 113)
- `Aimbeast-Win64-Shipping.exe`: ASCII `MapScale` 0 hits. UTF-16LE `MapScale` 1 hit at file offset 0x43a84e2, inside the engine property-name string blob (neighbours `LightMapScale` @0x43a84d8, `LightMapAdd` @0x43a84f8 and other UE engine names) - not game code; `Scenario_Settings` 0 hits.
- Decompiled UI: `docs/aimbeast-decompiled-gaps.md` lines 224-225 - `Scenario_Settings` reads `Scenario_SGO.MapScale` into `Map_Scale_Spin` (ubergraph bc 19227) and writes it back (bc 11276 / 25018); `New_Scenario` initialises it from the default scenario (bc 12594). Zero hits in AI_Spawner_Manager, AB_M_BOT, AB_C_Trainer and the other gameplay BPs.
- Corpus: all 461 installed `.scen` files, and the 43 from before, have `MapScale = 1.0` (`docs/porting-profiles.md` lines 212-214, 1042).
- Runtime consumers that exist are unrelated: bot size uses `Main_GI.Routine Scale Multiplier`; map geometry uses per-actor `Scale3D`, not MapScale (`docs/aimbeast-semantics.md` line 78; `docs/aimbeast-decompiled-gaps.md` §2.6).

**Answer**: MapScale is a scenario-SGO field edited in the Scenario Settings UI and round-tripped by New_Scenario. No BP and no string-referenced native code consumes it, and every shipped scenario leaves it at 1.0, so it has no observable runtime effect on shipped content. **[unresolved]** whether native C++ reads the field by struct offset without a string reference: missing evidence is full native disassembly/dataflow on `Scenario_C` instances, or an in-game memory-watch changing MapScale and observing any transform.

---

### 3. How the player is placed at P_Spawn

**[confirmed]** (code); **[inferred]** (engine depenetration after placement).

**Code path** - `AB_C_Trainer.RespawnAtRandomSpawnPoint` (decompiled `AB_C_Trainer.txt` entry L2422 -> bc 67960 -> goto 65734; body 65734-66802) and `AB_C_Trainer.TPMainSpawn` (entry 66803-67959):

1. `GetAllActorsOfClass(P_Spawn_C)`; pick random index, or index 0 when `Scenario.RandomizeInitialPlayerSpawnPoint?` is false.
2. `ClearCharacterFloor(self)` (bc 65973 / 67081). Native thunk `0x140b721b0` resolves BP self and calls impl `0x140b71080`: `xor eax,eax; r9b=1; [rsp+8]=0; edx=0; rax=[rcx]; r8=0; jmp [rax+0x768]` - a virtual call on the character vtable slot +0x768 with args `(0, 0, true, 0.0)` (likely a CharacterMovement floor/velocity reset). **[unresolved]** exact semantics of the native slot +0x768 callee (no symbol, no readable string); evidence missing: the vtable target of `AB_C_Trainer` at +0x768 and its disassembly.
3. `P_Spawn.GetTransform()` -> BreakTransform -> `self.K2_SetActorLocationAndRotation(Location, Rotation, false, Hit, true)` (bc 66240 / 67387): `bSweep = false`, `bTeleport = true`.
4. Then Health = MaxHealth, RefreshHPBarHealth, `Velocity = (0,0,0)` (bc 66344), `SetControlRotation(spawn rotation)` (bc 66679 / 67914), `StopMovementImmediately` (bc 66724), ResetRecoilState, `LaunchpadFix` (bc 66788 / 67491; AB_C_Trainer.txt L5319, 689 bytes: `GetOverlappingActors(..., LaunchPad_C)` -> `Force Check Overlap()`, which does not change the Z/transform). `TPMainSpawn` additionally resets `IsSlowed? = false` and conditionally `ResetCameraRestart?`. The `P_Spawn` Blueprint itself (P_Spawn.txt, 4.6 KiB) contains no player placement logic.

**Player capsule** - CDO of `AB_C_Trainer` (default export 163 -> CapsuleComponent export 169): `CapsuleHalfHeight = 85.0`, `CapsuleRadius = 26.0`, relative location `(0,0,0)`. The actor origin therefore equals the capsule centre.

**Answer**: The player's capsule centre is placed exactly at the P_Spawn actor's world `Location` (feet at `P_Spawn.Z - 85`, top at `P_Spawn.Z + 85`), with the P_Spawn rotation, teleported without sweep, after `ClearCharacterFloor`. There is no feet offset, no Z adjustment and no floor trace/drop in the BP: the actor origin is the capsule centre and the authored maps rely on the engine to resolve any overlap/gravity on the first movement tick.

**Empirical cross-check** (`scripts/check_aimbeast_openq.py`, 44/44 maps parsed, exactly 1 P_Spawn per map; floor = highest block bounding-box top at the marker XY):

- Delta `P_Spawn.Z - floorTop` (n=43 with a floor below): min 24.97, p10 50.00, median 50.00, mean 148.70, p90 425.00, max 925.00. Counts: 50.0 x23, 75.0 x5, 25.0 x3, 425.0 x3, 62.0 x2, 925.0 x2, 100.0 x1, 110.0 x1, 525.0 x1, 60.0 x1, 750.0 x1.
- Feet delta `P_Spawn.Z - 85 - floorTop` (n=43): min -60.03, p10 -35, median -35, mean 63.70, p90 340, max +840. Counts: -35 x23, -10 x5, -60 x3, +340 x3, -23 x2, +840 x2, -25, +15, +25, +440, +665. 0/43 at floor+85; 34/43 have the capsule centre below floor+85 (i.e. feet 10-60 cm inside the floor top: capsule centre 25-75 cm above the top); 9/43 have feet above the top by +15..+840 cm.
- One map has no floor block below P_Spawn: `3664522835/1W1T FAR.map` (P_Spawn z = 3525.0).
- Examples: `Maps/template.map` P_Spawn z=150 top=100 delta=50 (SM_Platform_4x4); `Gridshot` 150/100 delta 50; `AIR JETPACK` 225/200 delta 25; `SIXSHOT` 210/100 delta 110; `AIR BEGINNER`/`AIR KVAKA` delta 62; `SPHERE FRENZY MAP` 690/640 delta 50 (Invisible_Block).
- Interpretation: the modal authored placement is "centre 50 cm above the floor top", which matches the P_Spawn editor sphere radius of 50 cm (marker centre sits on top of the floor volume + 50). It is not a feet-relative placement: only 0/43 maps place the capsule centre at floor+85. **[inferred]**: because bSweep=false + bTeleport=true, UE does not adjust Z at teleport time; the CharacterMovement tick then depenetrates the 10-60 cm floor overlap and/or applies gravity. Evidence missing for the exact first-tick behaviour: an in-game reading of actor Z after the first movement tick.

---

### 4. KeepSpawnHeightFromGround? / SpawnInAir? - spawn height and hover

**[confirmed]**.

**Spawn pipeline**

- `AI_Spawner_Manager.GetNextSpawnPoint` (AI_Spawner_Manager.txt L631+, bytecode 2055):
  - bc 1111-1649: `LocalCurrentBotProfile = CurrentBotProfile.Bot`; `NextSpawn.GetTransform()` -> BreakTransform (Location, Rotation, Scale); `MakeRotator(0, pitch, yaw)`; `GroundPoint` vector from the AI_Spawn instance -> `Z + LocalCurrentBotProfile.CapsuleHeightMin` (bc 1526) -> `Conv_VectorToTransform(MakeVector(X, Y, GroundZ + CapsuleHeightMin))` (bc 1649).
  - bc 1686-1768: select transform = `switch(KeepSpawnHeightFromGround?) { false: switch(SpawnInAir?) { false: groundPointT; true: rawLocationT }; true: groundPointT }` where `rawLocationT = Conv_VectorToTransform(NextSpawn.K2_GetActorLocation())`.
  - bc 1902: `GroundPoint = MakeTransform(chosen.Location, MakeRotator(0,pitch,yaw), chosen.Scale)`; bc 1984 `GroundDistance = NextSpawn.GroundDistance`; `out Choosed Spawner = NextSpawn`.
  - `AI_Spawn` BP (`AI_Spawn.txt`, `UpdateGroundPoint` bc 546-832): line trace from the AI_Spawn actor downward -> on hit `GroundPoint = ImpactPoint`, `GroundDistance = HitResult.Distance` (= `AI_Spawn.Z - hitZ`); on miss `GroundPoint = AI_Spawn location`, `GroundDistance = 0`.
- `AB_M_BOT.Respawn Bot At Location & Initiate` (dump L5455, bytecode 4550): stores `InitialSpawnTransform = GroundPoint` (bc 384), `Spawn Point Ground Distance = GroundDistance` (bc 538), `SpawnCollisionHandling` (bc 607). Calls `AdvancedActorTeleport(self, InitialSpawnTransform.Location, InitialSpawnTransform.Rotation, SpawnCollisionHandling, 2, CapsuleComponent.CapsuleHalfHeight, Bot_SGO.SpawnInAir?)` at bc 922 and bc 1514. The transform's Scale is broken out and never used - the bot keeps its own scale.
- `AdvancedActorTeleport` (native, decompiled to `aat_impl.asm`): enum mapping 0 Undefined, 1 AlwaysSpawn, 2 AdjustIfPossibleButAlwaysSpawn, 3 AdjustIfPossibleButDontSpawnIfColliding, 4 DontSpawnIfColliding. arg7 = SpawnInAir?, arg6 = CapsuleHalfHeight. If `SpawnInAir? == 0` -> `NewLocation.Z += CapsuleHalfHeight`; enums 0/1 raw; 2/3 adjust via `0x142d53320`; 4 test via `0x142d51200`; final `SetActorLocationAndRotation` `0x142a497a0`.
- `SpawnCollisionHandling` source: `AI_Spawner_Manager` (dump L711-793) maps the spawn-setting string and the bot's `self.SpawnCollisionHandling` (bc 1124 of AI_Spawner_Manager): `"ALWAYS SPAWN, IGNORE COLLISIONS"` -> 1; `"TRY TO ADJUST LOCATION,  BUT ALWAYS SPAWN"` -> 2; `"TRY TO ADJUST LOCATION,  DON'T SPAWN IF STILL COLLIDING"` -> 3; `"DO NOT SPAWN"` -> 4; unknown -> 1 (note the double space after the commas).
- `AB_M_BOT.LoadBotModel` (dump L6479+, bytecode 14865): `HeightFromGround` is a relative Z offset of the target components, not of the actor. Those components are also the target's hitboxes (see "Does the bot hover or fall?" below):
  - KeepSpawnHeightFromGround? true -> `HeightFromGround = Spawn Point Ground Distance` (= AI_Spawn.Z - floor hit Z) (bc 380, 2951).
  - false -> `RandomHeightFromGround? ? RandomFloatInRange(HeightFromGroundMin, HeightFromGroundMax) : HeightFromGroundMin` (bc 2998-3214).
  - Applied as relative Z of `c_middle_c` (whose children are `c_top`, `c_bottom_c` and, through `c_top`, `c_head`), `box_c`, `sphere_c` (bc 4429-4533) and `Mesh` (`HeightFromGround - GetScaledCapsuleHalfHeight()`, bc 4729-4775); it never changes the actor Location.

**Precedence table** (`T` = transform passed to AdvancedActorTeleport):

| KeepSpawnHeightFromGround? | SpawnInAir? | T chosen | AAT Z rule | Capsule centre Z | Feet Z (default R=H=W=1, HH=85, CapsuleHeightMin=1.0) |
|---|---|---|---|---|---|
| true | false | groundT | +HH | floorZ + CapsuleHeightMin + HH | floorZ + 1.0 |
| true | true | groundT | raw | floorZ + CapsuleHeightMin | floorZ + 1.0 - HH (= floorZ - 84.0) |
| false | false | groundT | +HH | floorZ + CapsuleHeightMin + HH | floorZ + CapsuleHeightMin |
| false | true | rawT (AI_Spawn.X/Y/Z) | raw | AI_Spawn.Z | AI_Spawn.Z - HH |

- Defaults: `CapsuleHeightMin = 1.0` (corpus modal, 48/78 bots; 10/10 of the keep=true bots), default capsule half-height 85.0 (`(50*H + 35*R)*W` with R=H=W=1, see Q7; actual per-bot HH is `(50H+35R)*W`). For the keep=false/spawn_in_air=false corpus group the modal bot has `CapsuleHeightMin = 1.32`, `R = 0.75`, `H = 1.32` -> HH = 92.25, centre = floorZ + 93.57, feet = floorZ + 1.32.
- Naming: `KeepSpawnHeightFromGround?` = "use the ground trace" (the bot keeps its height above the traced ground); `SpawnInAir?` = "do not add capsule half-height".

**Corpus combos** (78 bots):

| Combo | Count | BotType | Notes |
|---|---|---|---|
| keep=true, spawn_in_air=false | 10 | SPHERE x10 | CapsuleHeightMin 1.00 x10, HFGmin/max 0 x10, RandomHeightFromGround? false x10; all 10 named bots: PASU RCT AIR BOT 1-4, CONTROLSPHERE BOT x2, VOX TS BOT RNKD 150, AIR BOT SMOOTH RNKD, PASU TRACK XYZ EZ, PASU RCT BOT 1 2EZ |
| keep=true, spawn_in_air=true | 0 | - | - |
| keep=false, spawn_in_air=false | 24 | CAPSULE x24 | Hmin 1.32 x8, 1.34 x3, 1.50 x3, 1.60 x2, others; Rmin 0.75 x10, 0.64 x3, 0.84 x2, ...; HFG 0; RandomHeightFromGround? false x24 |
| keep=false, spawn_in_air=true | 44 | SPHERE x39, CAPSULE x5 | Hmin 1.00 x38; Rmin 1.00 x38; HFGmin 0 x43, 20 x1; HFGmax 0 x40, 600 x4; RandomHeightFromGround? false x44 |

- GravityScale distribution: 0.00 x45, 2.20 x29, 0.55, 0.60, 0.80, 0.98 x1 each.
- AI_Spawn markers vs floor in the 44 maps: 11748 markers, 10148 with a floor below, 1600 classified `only_blocks_starting_above_spawn` (no block top below, e.g. the FAR map); `AI_Spawn.Z - floorTop` n=10148: min 0, p10 210.35, median 650, mean 671.61, p90 1200, max 1724.69; top values 400 x532, 600 x499, 200 x439, 500 x382, 800 x381 (markers float above the floor; the trace resolves the true floor, then `+CapsuleHeightMin`).

**Does the bot hover or fall?** Three things must be kept apart.

- **The actor falls; it does not hover.** There is no hover code anywhere in AB_M_BOT; after teleport CharacterMovement applies gravity/forces normally (`GravityScale` copied from `Bot_SGO.GravityScale` in Load Data From Profile bc 948 and multiplied by the scenario GravityMultiplier in Load Bot Config bc 13913-14069, only with `UseCharMovSettings?`; `CharacterMovement.GravityScale = self.GravityScale` in Respawn bc 2005). `KeepSpawnHeightFromGround?` chooses which Z the spawn transform uses. **[inferred]** For keep=true/spawn_in_air=false the actor spawns with feet at floorZ + CapsuleHeightMin (1 cm for the 10 keep bots) and falls to rest with its capsule centre at floorZ + HH; for keep=false/spawn_in_air=true it starts at AI_Spawn.Z and falls with its gravity scale.
- **The visible target stays raised above the actor.** `HeightFromGround` is a relative offset of the target components, not just a visual effect: Keep=true sets it to `Spawn Point Ground Distance` (= AI_Spawn.Z − floor hit Z) when `LoadBotModel` runs at respawn. `LoadBotModel` adds it to the relative Z of `c_middle_c` (and with it the child meshes `c_top`, `c_bottom_c`, `c_head`), `box_c`, `sphere_c`, and sets `Mesh` to `HeightFromGround − GetScaledCapsuleHalfHeight()`. It never changes the actor Location. The stored offset is not recalculated while the bot moves: no tick runs the ground trace, the flight code reads the component's current relative/world location as its base (dump L311, L3120-3142, L8331-8370), and `Update Bot Size By Multiplier` re-applies the same stored value (dump L7420-7422). Only the next respawn calls `LoadBotModel` again and assigns a new `Spawn Point Ground Distance` (dump L5477, L5498, L5466). So after the actor rests at centre floorZ + HH the visible and hittable target centre is `AI_Spawn.Z + HH` (= floorZ + HH + `HeightFromGround`), not on the floor: it hovers for as long as the actor stays there. **[confirmed]** from the Blueprint code; the resting position is **[inferred]** from ordinary gravity.
- **The raised target is what a shot hits, not the grounded capsule.** The hitscan path in `AB_C_Trainer` calls `LineTraceSingle` with TraceTypeQuery index 0, which is ECC_Visibility in this project (`AB_C_Trainer` decompiled line 439; the project's trace types are Visibility, Camera, IKTrace, WallDetection, so index 0 = Visibility = collision channel 3). `LoadBotModel` sets `SetCollisionResponseToChannel(3, 2)` (Visibility -> Block) and `SetCollisionResponseToChannel(14, 2)` (Projectile -> Block) on the active target components and Ignore on the inactive ones. The active sets are: SPHERE -> `sphere_c`; BOX -> `box_c`; CAPSULE -> `c_middle_c`, `c_top`, `c_bottom_c` and `c_head` (when `CapsuleHideHead?` is false; hidden means collision disabled); HUMAN -> `Mesh`. The optional capsule humanoid skin (`Mesh`) ignores Visibility, so a CAPSULE's shots hit the raised capsule meshes behind it. `CapsuleComponent` (`CollisionCylinder`) does not block: its Visibility response is Overlap and its Projectile response is Ignore (AB_M_BOT asset BodyInstance), and its collision capsule is used for movement, not for shots. The `Hit` call passes `HitComponent` through to hit/headshot tests (`AB_C_Trainer` decompiled lines 450, 1279-1339). All 10 keep=true corpus bots are SPHERE, so their raised, visible and hittable component is `sphere_c`. **[confirmed]** for the hitscan path; the Projectile-channel blocking is **[confirmed]** from the collision setup, but the projectile actor's own hit code was not inspected **[inferred]**.

**Doc contradictions**: `docs/aimbeast-semantics.md` line 78 says "if bot profile has KeySpawnHeightFromGround? or SpawnInAir?, raw spawn transform is used" - wrong: raw transform is used only when `KeepSpawnHeightFromGround? == false` AND `SpawnInAir? == true`; Keep=true always uses the ground point, and SpawnInAir?=false always uses the ground point. `docs/aimbeast-semantics.md` line 78 / `docs/aimbeast-decompiled-gaps.md` line 230 / `docs/porting-profiles.md` lines 711-716 say the spawn actor scale is kept - wrong: the transform scale is discarded by Respawn (only Location/Rotation are passed to AdvancedActorTeleport); the map-authored AI_Spawn scale (e.g. 0.2) is used only for the raw Location/Rotation. The condition itself at `docs/aimbeast-decompiled-gaps.md` lines 72-73 is correct; `docs/porting-profiles.md` lines 759-765, 820, 1611 match this answer.

---

### 5. SwapMovementProfiles? without CycleMovementProfiles?

**[confirmed]**.

**Corpus** (78 bots; fields from `.bot` SGO records; empty list = default/absent):

- `SwapMovementProfiles?` true 27 / false 51; `CycleMovementProfiles?` true 1 / false 77. Cross-tab: swap=false,cycle=false 51; swap=true,cycle=false 26; swap=true,cycle=true 1.
- The 26 swap=true/cycle=false bots: `2613764059/PASU RCT AIR BOT 1-4`, `2793173181/PASU 5TGS SMOOTH BOT RNKD 2EZ`, `2793233186/AIR BOT SMOOTH RNKD`, `2795104393/PASU RCT BOT 1 2EZ`, `3016498838/INSTA CLICK - L`, `3016498838/INSTA CLICK - S`, `3049093968/REACTIVE CLICK`, `3083876539/AIR BEGINNER`, `3128260253/AIR KVAKA`, `3320191105/QUICK SHOT MICRO`, `3345634336/GROUND DEMONIC`, `3482417542/AIR JETPACK`, `3561470921/APEX BOT MID NLT`, `3561470921/DECEIVING STRAFES`, `3561470921/FMSS RENOVATED`, `3561470921/GROUND DEMONIC`, `3561470921/MMSA 1`, `3561470921/SMOOTH THIN NEEDLE`, `3561470921/STICK CLOSE SMOOTH STRAFES`, `3561470921/deceiving strafes 2`, `3561470921/far needle`, `3561470921/reactive strafe hs`, `3561470921/thinSausageRasp`. All 26 have `MovementProfilesCount > 1` (swap=true counts: 2 x6, 3 x10, 4 x3, 5 x2, 6 x1, 8 x3, 9 x2; no swap bot has count 1). The single cycle=true bot is `3711399237/RTH HARD` (n=2, TDS, min=max=1.5, randomize=false).
- `RandomizeProfileOnSpawn?` true 20 / false 58. Types: LEGACY 53, TDS 25.
- `SwapProfileTimeMin` (n=27, only swap=true bots): 0.10 x11, 3.00 x5, 0.25 x3, 1.00 x3, 60.00 x2, 0.50, 1.50, 4.00; min 0.10, median 0.25, mean 5.40, max 60.00. `SwapProfileTimeMax`: 0.10 x10, 3.00 x5, 1.00 x3, 1.50 x2, 60.00 x2, 0.20, 0.25, 2.00, 4.00, 5.00; min 0.10, median 1.00, mean 5.68, max 60.00.
- `FinishDodgeBeforeSwap?` (swap=true): true 12 / false 15; `ChooseOppositeDirectionOnSwapLR?`: true 5 / false 22; `ChooseOppositeDirectionOnSwapFB?`: true 1 / false 26.
- Per-slot `MovementProfileNNOverrideSwapTime`: 0 of 78 bots set any override (override slots {}). Active slot weights (swap=true): 1.000 x76, 4.000 x8, 2.000 x7, 0.500 x4, 16.000 x4, 24.000 x4, 0.700 x3, 2.500 x2, 0.750, 1.100, 1.500, 3.000 x1 each.

**Config load** - `AB_M_BOT.Load Bot Config` (dump L5825-6272, bytecode 19237):

- bc 2068/2117: `SwapProfileTimeMin/Max = Bot_SGO.SwapProfileTimeMin/Max`; bc 2166/2215: `Swap Profile Time Min/Max Config = Bot_SGO.SwapProfileTimeMin/Max` (the "Config" copies are the defaults used after swaps).
- bc 2444: `SwapMovementProfiles? = Bot_SGO.SwapMovementProfiles?`; bc 2485: `SwapCycleMovementProfiles? = Bot_SGO.CycleMovementProfiles?`; bc 2526: `Finish Dodge Before Swap? = Bot_SGO.FinishDodgeBeforeSwap?`; bc 2567: `Choose Opposite Direction on Swap LR? = Bot_SGO.ChooseOppositeDirectionOnSwapLR?`; bc 2608: same for FB; bc 6916: `RandomizeProfileOnSpawn? = Bot_SGO.RandomizeProfileOnSpawn?`.
- bc 9750-11001: per-slot `MovementProfileNNOverrideSwapTime` copied to the bot; bc 16162-16370: `ProfilesWeights` cleared and rebuilt from `MovementProfileWeightNN` for slots 1..MovementProfilesCount (switch on the weight field).
- bc 16681-18460: if count > 1 and `SwapMovementProfiles?`: `push flow 18424`; if `RandomizeProfileOnSpawn?` -> weighted random pick (same cumulative-range algorithm as below) -> `LoadMovementProfile(idx, false)`; else `LoadMovementProfile(0, false)`; the pushed flow then runs `StartSwapMovProfileATimer()`. Else `LoadMovementProfile(0, false)`.

**Spawn** - `AB_M_BOT.Respawn Bot At Location & Initiate` (dump L5455+; bc 2054-2789):

- `if not (SwapMovementProfiles?) goto 2696`: bc 2701 `LoadMovementProfile(0, false)`, 2721 `SetActorHiddenInGame(false)`, 2736 `Is Disabled? = false`, pop, 2748 `Success? = true`.
- Swap=true: `2068 push flow 2764`; `2073 if not RandomizeProfileOnSpawn? goto 2701`; Randomize true -> weighted random pick: bc 2087-3868 clears two temp arrays, builds cumulative sums over `ProfilesWeights`, `RandomFloatInRange(0, total)`, loops with `InRange_FloatFloat(roll, lo, hi, true, true)` to find the slot; bc 2854 `LoadMovementProfile(idx, false)`; bc 2878 `goto 2721` -> ... -> `2764 StartSwapMovProfileATimer()`; `2778 Success? = true`.
- `StartSwapMovProfileATimer` (entry bc 97280, 18-byte thunk): `goto 97047` (timer re-arm only).

**Timer** - `AB_M_BOT.SwapMovProfileATimer` (bc 96970-97200; dump L4011-4022):

1. `96970 if not SwapMovementProfiles? pop flow` (returns, no re-arm).
2. `96980 push flow 97047` (re-arm continuation).
3. `96985 if not SwapCycleMovementProfiles? goto 32112`.
   - Cycle=true: `96999 GetNextMovementProfile(idx)` -> `97022 LoadMovementProfile(idx, true)` -> pop -> 97047.
   - Cycle=false -> bc 32112 (dump L1321): `Temp_float_Variable = 0.0; goto 30211` -> weighted random pick over `ProfilesWeights` (cumulative ranges + `RandomFloatInRange(0, total)` + `InRange` inclusive; if len <= 1 -> index 0) -> `30186 LoadMovementProfile(idx, true)` -> pop -> 97047.
4. 97047: `RandomFloatInRange(SwapProfileTimeMin, SwapProfileTimeMax)` -> Bind `SwapMovProfileATimer` -> `K2_SetTimerDelegate(..., false)` stored in `Movement Profile Swap Timer`; pop flow.
- `GetNextMovementProfile` (dump L7455-7465): `idx = CurrentMovProfileIndex + 1; if idx > Array_LastIndex(ProfilesWeights) idx = 0`.

So **Swap=true with Cycle=false is the normal case (26/27) and it does work**: every timer expiry picks a new profile by weighted random and swaps to it; the timer is re-armed after every swap. Cycle=true only changes the pick from weighted-random to sequential next/wrap.

**What LoadMovementProfile does on a swap** - `AB_M_BOT.LoadMovementProfile(Index, Swap?)` (dump L6273-6478, bytecode 8562):

- bc 5: `CurrentMovProfileIndex = Index`. `if not EnableBotMovement? -> InitializeBot()`.
- MovType 0 (TDS): copies `L_TDS_SGO[Index]` fields (A_* Times/Actions, Crouch, Jump, Idle, CanCrouch?/CanIdle?/CanJump?, Current Mov Profile Version).
- MovType 1 (LEGACY): copies `L_LMP_SGO[Index]` fields (CanCrouch?/CanIdle?/CanJump?, Left/Right/Forward/Back weights, Idle/Jump/Crouch timers/chances, Min/Max times, TotalActionsNumberFB = Forward+Back, TotalActionsNumberLR = Left+Right, ForcedLR?/ForcedFB?, AvoidRepeatingDodgeDirections, LR/FB Swap Pause Time Min/Max/Chance, Current Mov Profile Version).
- bc 8190: `Get Movement Profile Override Swap Times(Index, out Found Override?, out Min, out Max)` -> if Found: `SwapProfileTimeMin = Min; SwapProfileTimeMax = Max` (per-slot override wins); else (bc 8391/8418): `SwapProfileTimeMin = Swap Profile Time Min Config; SwapProfileTimeMax = Swap Profile Time Max Config`, goto 8308.
- bc 8308/8327: `if not Swap? goto 8376` (InitializeBot). Swap? true: `push flow 8450; push flow 8354`; `8332 if not Choose Opposite Direction on Swap LR? pop flow` else `Force Next LR Direction Change = true`; `8354 if not Choose Opposite Direction on Swap FB? pop flow` else `Force Next FB Direction Change = true`; then `InitLMP(switch(Finish Dodge Before Swap?) {false: true; true: false})` for LEGACY or `InitTDS(switch(Finish Dodge Before Swap?) {false: true; true: false})` for TDS (bc 3372). The `Force Next LR/FB Direction Change` flags are read by UpdateNextMovementLR (dump L2559) / UpdateNextMovementFB (dump L2892) which OR them into the "avoid repeat" condition to reverse the next dodge direction.
- `Get Movement Profile Override Swap Times` (dump L8472-8485, bytecode 813): switch Index 0..9 on `Movement Profile NN Override Swap Time`; truthy -> Found = true, Min/Max = `Movement Profile NN Swap Time Min/Max`; else Found = false, 0, 0. In the shipped corpus no bot sets an override, so the Config default pair always applies.

**Answer**: Yes - `SwapMovementProfiles?` works without `CycleMovementProfiles?`: when Swap is true and Cycle is false the bot picks the next movement profile by weighted random (weights = `MovementProfileWeightNN` of slots 1..Count, uniform draw over cumulative weights) and keeps re-arming the timer. `Load Bot Config`/`Respawn` choose the initial profile (index 0, or weighted random when `RandomizeProfileOnSpawn?`) and then call `StartSwapMovProfileATimer`. Timer delay after every load = `RandomFloatInRange(SwapProfileTimeMin, SwapProfileTimeMax)`; `LoadMovementProfile(index)` sets those two fields to the per-slot override pair when `MovementProfileNNOverrideSwapTime` is true, otherwise to the bot config pair (`Swap Profile Time Min/Max Config` copied from the SGO `SwapProfileTimeMin/Max`). Doc contradiction: `docs/porting-profiles.md` §2.5.1 states "which native pair wins is **[unresolved]**" - resolved here: per-slot override (Found) wins, else the SGO config pair.

---

### 6. KeepDistanceFromPlayer? - consumer and exact algorithm

**[confirmed]**.

**Corpus** (78 bots): `KeepDistanceFromPlayer?` true 25 / false 53. Type x keep: LEGACY/false 37, LEGACY/true 16, TDS/false 16, TDS/true 9. All 25 keep=true bots are BotType CAPSULE. Keep=true min: n=25, min 300, p10 300, median 750, mean 760.96, p90 1320, max 2000; max: n=25, min 450, p10 450, median 900, mean 940.80, p90 1400, max 2000. All 78: min 200..2000 (median 400, mean 522.10), max 350..2000 (median 600, mean 718.85). Keep=true bots include `3561470921/far needle` 2000/2000, `3561470921/deceiving strafes 2` 1744/1744, `3561470921/DECEIVING STRAFES` 1400/1400, `3561470921/MMSA 1` 1144/1144, `3561470921/reactive strafe hs` 1144/1144, `3561470921/SMOOTH THIN NEEDLE` 1100/1100, `3561470921/STICK CLOSE SMOOTH STRAFES` 1200/1400, `3561470921/thinSausageRasp` 500/1050, `3561470921/STRAFE DEMON` 544/1200, `3561470921/FMSS RENOVATED` 344/600, `3561470921/GROUND DEMONIC` 304/744, `3561470921/APEX BOT MID NLT` 800/1144, `3345634336/GROUND DEMONIC` 400/800, `3128260253/AIR KVAKA` 450/550, `3210479994/CloseLongStrafesS` 350/500, `2795094448/ZEUSTRACK EVO EZ` 500/600, `2793300393/SMOOTHTHINTRACK V2 EZ` 900/1000, and the 8 `3213900947/Plaza bot` bots (300/450 or 750/900).

**Consumer** - only `AB_M_BOT.EnvironmentCheck` (dump L2728-2885, bytecode 67367-69970) in the bot Blueprint; the inputs are read directly from `Bot_SGO` into bot fields. No BT/BTService/BTDecorator or AB_Bot_Controller code references `KeepDistanceFromPlayer?`, `DistanceFromPlayerMin/Max` (byte scan of the decompiled dumps).

`EnvironmentCheck` flow:

1. `67387 PlayerDistance = VSize 3D(actor location - player location)`; pushes four continuations in this order: `[67637 AdjustMovementTDS, 67652 KeepDistance block, 68991 right wall, 69481 left wall]`; pop order: left wall (69481), right wall (68991), KeepDistance (67652), AdjustMovementTDS (67637).
2. KeepDistance block (bc 67652-68515, dump L2743-2810):
   - `if not KeepDistanceFromPlayer?` -> skip the whole block (flags stay false, all multipliers stay 1.0).
   - `InRange_FloatFloat(PlayerDistance, DistanceFromPlayerMin, DistanceFromPlayerMax, true, true)` -> `BotInSafeRange? = true`; `UpdateNextMovementFB()`; pop -> next flow (AdjustMovementTDS).
   - Else `BotInSafeRange? = false`:
     - if `PlayerDistance < Min`: `TooCloseToPlayer? = true; ForwardActionMultiplier = 0.0; BackActionMultiplier = 1000.0`; if `Wall Detection Horizontal Force Swap Threshold == 1.0` -> goto 6943 else `Delay(0.05)` -> 6943.
     - else: `TooCloseToPlayer? = false; ForwardActionMultiplier = 1.0`.
     - then if `PlayerDistance > Max`: `TooCloseToBack? = true; BackActionMultiplier = 0.0; ForwardActionMultiplier = 1000.0`; if threshold == 1.0 -> goto 6851 else Delay(0.05) -> 6851.
     - else: `TooCloseToBack? = false; BackActionMultiplier = 1.0`.
   - Targets 6851/6943: `UpdateNextMovementFB()` + `Delay(0.05)` then pop -> AdjustMovementTDS.
3. Wall checks (bc 68516-69970, dump L2811-2885) use the same flags/multipliers:
   - BackWallDistance < range: `TooCloseToBack? = true; BackActionMultiplier = distance/range`; if ratio < threshold -> `Back = 0, Forward = 1000` (goto 68256).
   - ForwardWall: `TooCloseToPlayer? = true; ForwardActionMultiplier = ratio`; if ratio < threshold -> `Forward = 0, Back = 1000` (goto 67933). Note the forward wall deliberately reuses the `TooCloseToPlayer?` flag/Forward multiplier pair.
   - RightWall: `TooCloseToRight? = true; RightActionMultiplier = ratio`; ratio < threshold -> `Right = 0, Left = 1000`, goto 6759 (or Delay 0.05 -> 6759) which runs `UpdateNextMovementLR()`.
   - LeftWall: `TooCloseToLeft? = true; LeftActionMultiplier = ratio`; ratio < threshold -> `Left = 0, Right = 1000`, goto 6667 (or Delay 0.05 -> 6667) -> `UpdateNextMovementLR()`.
   - Else flags false, multipliers 1.0.
4. `AdjustMovementTDS` (bc 79399; dump L3244-3258, runs only MovType == 0): hard override of the next step string: `TooCloseToLeft? -> NextMovementLR = "Right"`; `TooCloseToRight? -> NextMovementLR = "Left"`; `TooCloseToBack? -> NextMovementFB = "Forward"`; `TooCloseToPlayer? -> NextMovementFB = "Back"`.

**Interplay with the movement-profile direction pick**

- `UpdateNextMovementFB` (bc 69971; dump L2886-2997, MovType == 1 only): Forward probability = `ForwardWeight / (TotalActionsNumberFB + TotalActionsNumberLR) * ForwardActionMultiplier` via `RandomBoolWithWeight`; Back probability = `BackWeight / (...) * BackActionMultiplier`; if `TooCloseToPlayer?` -> forced Back path (goto 58450); if `BotInSafeRange?` and `RandomBoolWithWeight(0.75)` -> "None" FB path; `ForcedFB?` honoured; then per-wall/interaction branches.
- `UpdateNextMovementLR` (bc 62758; dump L2553-2653, MovType == 1 only): "avoid repeating dodge directions" ORed with `Force Next LR Direction Change`/`Force Next FB Direction Change`; Left pick via `RandomBoolWithWeight(LeftWeight / TotalActionsNumberLR * LeftActionMultiplier)`; `TooCloseToLeft?` -> force Right (goto 54732); `TooCloseToRight?` -> force Left.
- `UpdateNextMovementPosition` (bc 65533; dump L2660-2727): timer `self.UpdateNextMovementPosition`, delay `Delta * 3.0`, looping; if `BlinkActive?` -> `NextMovementPosition = ActorLocation`; if `IsMovingOnGround`: `NextMovement = LR + " + " + FB` -> switch maps the string to one of the marker components (Forward `(500,0,0)`, Back `(-500,0,0)`, Left `(0,-500,0)`, Right `(0,500,0)`, diagonals scaled by Forward/Back AngleMultiplier) with actor scale `0.25` -> ~125 cm strafe targets; not on ground -> `NextMovementPosition = K2_GetActorLocation()` unless `Force Max Air Acceleration?`.

**Answer (exact algorithm)**: KeepDistance is a hard weighted-filter override on the Forward/Back decision only, implemented through the same `TooCloseToPlayer?` / `TooCloseToBack?` flags and `Forward/BackActionMultiplier` values that the wall sensors use; it is not a blend and does not touch the target position directly.

- Outside the band, far side (`PlayerDistance > Max`): `TooCloseToBack?` true, `BackActionMultiplier = 0`, `ForwardActionMultiplier = 1000` -> the weighted FB pick can only choose Forward; TDS mode hard-sets `NextMovementFB = "Forward"`.
- Outside the band, near side (`PlayerDistance < Min`): `TooCloseToPlayer?` true, `ForwardActionMultiplier = 0`, `BackActionMultiplier = 1000` -> forced Back; TDS sets `NextMovementFB = "Back"`.
- In both outside cases the FB pick is re-run immediately (`UpdateNextMovementFB`), then a 0.05 s `Delay` runs before `AdjustMovementTDS`; if `Wall Detection Horizontal Force Swap Threshold == 1.0` the 0.05 s delays are skipped (direct gotos). While outside the band and in LEGACY mode, `TooCloseToPlayer?` travels the forced-Back goto 58450, so no probability weighting is consulted on that axis.
- Inside the band (`Min <= PlayerDistance <= Max`): `BotInSafeRange? = true`, `UpdateNextMovementFB()` is called, and the normal profile weighted pick runs with one extra rule: a `RandomBoolWithWeight(0.75)` chance to choose "None" on FB (i.e. keep strafing LR only), on top of `Forward/BackWeight` probabilities.
- Left/Right picks are never affected by the keep-distance band; they only respond to wall flags (which themselves force the opposite side with multiplier 1000 / 0).
- The wall checks run after the keep-distance block (pop order), so a wall flag can override a keep-distance multiplier for the same axis; `AdjustMovementTDS` runs last and reads the final flags.
- Doc contradiction: `docs/porting-profiles.md` §2.5.1 says the "exact adjustment algorithm **[unresolved]**" - resolved above (hard 0/1000 multipliers + immediate FB re-pick + 0.75 "None" suppression inside band + 0.05 s delay; TDS hard string override).

---

### 7. Head mesh radius/height and capsule/component setup in AB_M_BOT

**[confirmed]**.

**Corpus geometry inputs** (78 bots): BotType SPHERE 49, CAPSULE 29. `CapsuleRandomDimensions?` false x78 (so all Min values are used; the Random branches are dead in the shipped corpus). `CapsuleHideHead?` true 26 / false 52 (note: the boolean is inverted in use - when true the humanoid `c_head` is hidden and the healthbar attaches to `c_top`; when false `c_head` is shown and the healthbar attaches to it). `CapsuleRadiusMin`: 1.00 x48, 0.75 x10, 0.64 x3, 0.84 x2, 0.90 x2, 0.05, 0.17, 0.24, 0.30, 0.42, 0.44, 0.50 x1; `CapsuleRadiusMax` 1.00 x78. `CapsuleHeightMin`: 1.00 x48, 1.32 x8, 1.34 x3, 1.50 x3, 1.60 x2, 0.00, 0.02, 0.14, 0.40, 0.80, 0.82, 0.94 x1; `CapsuleHeightMax` 1.00 x78. `CapsuleHeadRadiusMin` 1.00 x74, 0.05, 0.94, 1.10, 1.14 x1; `CapsuleHeadRadiusMax` 1.00 x78. `CapsuleHeadVerticalOffset`: -25 x71, 0 x4, -30, -45, -50 x1.

**Components** (AB_M_BOT SCS dump): `c_middle_c` (CAPSULE bot body, a 200 cm cube mesh 0..100 scaled by 0.35R in X/Y and 0.5H in Z, i.e. local half extents 50 cm -> world 35R x 35R x 50H), child `c_top` attached to socket `HighBody` (c_middle mesh local `(0,0,100)`), child `c_bottom_c` attached to socket `LowBody` (c_middle mesh local `(0,0,-100)`? mesh spans Z -100..0), `c_head` attached to socket `HeadPoint` of `c_top` (c_top mesh local `(0,0,100)`); `sphere_c` for BotType SPHERE; native `CapsuleComponent` (`CollisionCylinder`) as root. Mesh bounds: `c_head` sphere radius 50 cm, centre local Z = 50; `c_top` box Z 0..100; `c_middle` box Z -100..100; `c_bottom_c` box Z -100..0. `bAbsoluteScale = true` on `c_top/c_bottom_c/c_head` (false on c_middle); `bVisible = false` on the helper meshes.

**LoadBotModel / Update Bot Size By Multiplier** (dump L6479+, bytecode 14865; helper function `Update Bot Size By Multiplier`):

- `W = LocalFinalSizeMultiplier` (dump L6496 bc 458) = `CurrentSizeMultiplier * Bot Scale Multiplier 1` (both default 1.0; Respawn bc 634 sets `Bot Scale Multiplier 1` from the spawn settings; also multiplied by the scenario/routine scale).
- CAPSULE path (bc 6056-7335):
  - `c_middle_c` world scale = `(0.35*R, 0.35*R, 0.5*H) * W` (bc 6208-6351)
  - `c_top` and `c_bottom_c` world scale = `(0.35*R, 0.35*R, 0.35*R) * W` (bc 6447-6631)
  - `HR = SelectFloat(RandomFloatInRange(CapsuleHeadRadiusMin, CapsuleHeadRadiusMax), CapsuleHeadRadiusMin, CapsuleRandomDimensions?)` (bc 6672-6718); `c_head` scale = `(0.35*HR)^3 * W` (bc 6773-7201)
  - `c_head` relative location = `(0, 0, CapsuleHeadVerticalOffset * W)` (bc 7242-7335), relative to its parent `c_top`.
  - `CapsuleComponent.SetCapsuleSize(radius = c_middle.RelativeScale3D.X * 100, halfHeight = (c_middle.Z + c_bottom_c.Z) * 100, true)` (bc 5530-5796): radius = `35*R*W`, half height = `(50*H + 35*R) * W`.
- SPHERE path (bc 7477+): `S = SelectFloat(Random(SphereRadiusMin, SphereRadiusMax), SphereRadiusMin, SphereRandomRadius?)`; `sphere_c` scale = `(0.5*S)^3 * W`; capsule radius = half height = `sphere_c.X * 50 = 25*S*W` (dump L6626-6628 and L7404-7406). The vertices of the `sphere_c` mesh lie 50 cm from its centre, so the target's radius is `25*S*W` too: body and target are equally large. (Corrected on 2026-12-19: this line said `* 100`, so the body seemed twice as large as the target.)
- `HeightFromGround` block (bc 366/2855/2998-3214): Keep -> `Spawn Point Ground Distance`; else `RandomHeightFromGround? ? Random(Min,Max) : HeightFromGroundMin`. Applied as relative Z to `c_middle_c`, `box_c`, `sphere_c` (bc 4429-4533) and `Mesh` (`HeightFromGround - GetScaledCapsuleHalfHeight()`, bc 4729-4775). The humanoid skin `Mesh` gets `SetWorldScale3D` from `Get Capsule Humanoid Skin Mesh Scale` (bc 7387-7476); the capsule bot's humanoid mesh is separate from `c_head`.

**Formulas** (R = CapsuleRadiusMin [= RadiusMax in corpus], H = CapsuleHeightMin, HR = CapsuleHeadRadiusMin, VO = CapsuleHeadVerticalOffset, W = LocalFinalSizeMultiplier, HFG = HeightFromGround; all cm):

- Capsule radius: `r_capsule = 35 * R * W`
- Capsule half height: `hh = (50*H + 35*R) * W`
- Head mesh world radius: `r_head = 50 * 0.35 * HR * W = 17.5 * HR * W` (the head mesh's base sphere radius is 50 cm)
- Head component origin Z above actor origin (c_head location in world Z):
  - `z_head_origin = HFG + hh + 0.35 * R * VO * W^2`
  - derivation: c_top sits at c_middle's HighBody socket, world offset `100 * (0.5H*W) = 50H*W`; c_head socket HeadPoint sits at c_top local `(0,0,100)`, world offset `100 * (0.35R*W) = 35R*W`; sum = `hh`. c_head's relative Z `VO*W` is scaled by parent c_top's world scale `0.35R*W` -> `0.35 * R * VO * W^2`.
- Head centre Z above actor origin: `z_head_center = z_head_origin + r_head`
- Head centre above bot feet (actor origin = capsule centre; feet = origin - hh): `z_head_center + hh = HFG + 2*hh + 0.35*R*VO*W^2 + 17.5*HR*W`
- Head top Z above actor origin: `z_head_origin + 2*r_head`; head bottom: `z_head_origin`; capsule top: `hh + HFG`? (capsule centre = actor origin; actor origin relative to feet is `hh`, and `c_middle` is shifted by HFG for visual only).

**Default numbers** (R = H = HR = 1, VO = -25, W = 1, HFG = 0):

- `r_capsule = 35.0`, `hh = 85.0`, `r_head = 17.5`
- `z_head_origin = 76.25`, `z_head_center = 93.75` above actor origin (= 178.75 above feet), head top `111.25`, head bottom `76.25`, capsule top `85.0`.
- Sanity: actor origin is the capsule centre, so the default body spans Z -85..+85 around the actor origin; the head sphere spans Z 76.25..111.25 (its bottom is inside the top 8.75 cm of the capsule, its top 26.25 cm above the capsule top).

**Per-bot examples** (from the script, all `W = 1`, `HFG = 0`, `RandomDimensions? = false`):

- `Bots/IDLE`: R=0.9 H=1.1 HR=1.1 VO=-45 -> capsule r 31.5, hh 86.5, head r 19.25, head origin 72.325, head centre 91.575, head centre above feet 178.075.
- `3128260253/AIR KVAKA`: R=0.8 H=0.02 HR=1 VO=-25 -> r 28.0, hh 29.0, head r 17.5, origin 22.0, centre 39.5, above feet 68.5.
- `3482417542/AIR JETPACK`: R=0.05 H=0.8 HR=1 VO=-25 -> r 1.75, hh 41.75, head r 17.5, origin 41.3125, centre 58.8125, above feet 100.5625.
- `3561470921/far needle`: R=0.24 H=1.74 HR=1 VO=-25 -> r 8.4, hh 95.4, origin 93.3, centre 110.8, above feet 206.2.
- `3561470921/thinSausageRasp`: R=0.3 H=1.64 HR=0.05 VO=-50 -> r 10.5, hh 92.5, head r 0.875, origin 87.25, centre 88.125, above feet 180.625.
- `3561470921/reactive strafe hs`: R=0.74 H=0.94 HR=1.14 VO=-25 -> r 25.9, hh 72.9, head r 19.95, origin 66.425, centre 86.375, above feet 159.275.
- `3213900947/Plaza bot #1..#8`: R=0.75 H=1.32 HR=1 VO=-25 -> r 26.25, hh 92.25, head r 17.5, origin 85.6875, centre 103.1875, above feet 195.4375.

**Doc contradictions** (`docs/porting-profiles.md` lines 1619-1624): (a) "c_head world scale = 0.35 * CapsuleHeadRadius" is missing both `* W` (LocalFinalSizeMultiplier) and the random draw (only relevant when CapsuleRandomDimensions? true, not in corpus); (b) "relative Z = CapsuleHeadVerticalOffset directly" is wrong in world space: the relative Z is `VO * W` relative to c_top whose world scale is `0.35*R*W`, so the world offset is `0.35 * R * VO * W^2`; (c) "base sphere radius not exported ... base 100 cm assumed" is wrong - the mesh `c_head` has sphere radius 50 cm with centre local Z 50, so the world radius is `17.5 * HR * W`, not `35 * HR * W`; (d) the capsule radius `35R` and half-height `50H + 35R` are confirmed correct (with the `* W` factor). `c_head` component type is a StaticMeshComponent (sphere mesh, one of the SCS `c_head_c` entries); the inherited mesh radius 50 cm is in the mesh bounds; `bVisible = false` until BotType logic shows it.

---

### 8. Jetpack force and vertical speed - Fly System = JETPACK in AB_M_BOT

**[confirmed]** for the Blueprint logic and constants; **[inferred]** where units and engine integration semantics are assumed (gravity -1350 cm/s^2, see C-096 in porting-followup.md; cm, cm/s, cm/s^2, s).

**Corpus** (78 bots): `Fly System` field (SGO): absent 41, `DISABLED` 16, `V1` 16, `JETPACK` 3, `V2 (LMP)` 2. Case-insensitive comparison: BP literals are `"Jetpack"`, `"V1"`, `"V2 (LMP)"`, and UE FString `==` / `NotEqual_StriStri` is case-insensitive, so SGO `JETPACK` matches `"Jetpack"`. The 3 Jetpack bots:

| Field | 3083876539/AIR BEGINNER | 3128260253/AIR KVAKA | 3482417542/AIR JETPACK |
|---|---|---|---|
| BotType | SPHERE | CAPSULE | CAPSULE |
| GravityScale | 0.6 | 0.8 | 0.55 |
| LimitTerminalVelocity? / TerminalVelocity / Drag | 1 / 150 / 0 | 1 / 360 / 0 | 1 / 180 / 0 |
| RandomizeActivationInterval / IntervalMin / IntervalMax | 1 / 1.0 / 1.5 | 1 / 0.25 / 0.75 | 1 / 0.12 / 0.60 |
| ActivationChance | 1.0 | 0.60 | 0.67 |
| RandomizeForce / ForceMin / ForceMax | 0 / 1600 / 5000 | 0 / 2200 / 5000 | 0 / 1500 / 5000 |
| TimeToFullForce | 0.0 | 0.0 | 0.0 |
| ForceDurationMin / Max | 1.0 / 1.5 | 0.40 / 0.80 | 0.24 / 1.20 |
| DeactivationChance | 1.0 | 0.60 | 0.666 |
| MinCeilingClearance / MinFloorClearance | 50 / 50 | 25 / 25 | 10 / 0 |
| FallingBrakingSpeedSpin | 0.0 | 8.0 | 2.0 |
| ForceActivateWhenGrounded | 0 | 0 | 0 |
| MaxSpeed | 150 | 200 | 90 |
| JumpBeforeActivation | 0 | 0 | absent |
| AllowJumpInAir | 1 | 1 | absent |
| ActivationDelayAfterJumpMin/Max | 0.1 / 0.2 | 0.1 / 0.2 | absent |
| JetpackOverrideAirControl / JetpackAirControl | absent / absent | absent / absent | absent / absent |
| AirControl (self.AirControl, not the jetpack field) | 0.5 | 0.25 | 1.0 |
| SpawnInAir? / KeepSpawnHeightFromGround? | 1 / false | 1 / false | 0 / false |

Other globals from the same corpus: `LimitTerminalVelocity?` true 5 / false 73; `TerminalVelocity` 0.0 x42, 2000 x31, 800 x2, 150/180/360 x1; `TerminalVelocityDrag` 0 x47, 40 x31; `GravityScale` 0.00 x45, 2.20 x29, 0.55/0.60/0.80/0.98 x1.

**Dispatch** - `AB_M_BOT.Get Bot Horizontal & Vertical Velocity` switches on `Fly System` (bc 0-153): `"Disabled"` -> 205, `"V1"` -> 411, `"V2 (LMP)"` -> 1042, `"Jetpack"` -> 153 / default physical velocity. `FlyUp/FlyDown` (bc 73905) returns unless Fly System is `"V1"`/`"V2 (LMP)"` - they are no-ops for Jetpack. `Get Wall Detection Vectors New` likewise handles only V1/V2. Therefore for Fly System Jetpack the vertical velocity is the normal CharacterMovement velocity modified only by the Jetpack functions below plus the terminal-velocity clamp.

**Entry points** (bytecode; dump lines in AB_M_BOT.txt):

- `ReceiveTick` (bc 59577): `Delta = DeltaSeconds`; `CheckWallDistance()`; `Jetpack Apply Force()`; `Check & Limit Terminal Velocity()`; `Update Capsule Humanoid Skin Location()`; `LockRotationOnSpawn?`; `DebugBot?`.
- `AB_M_BOT.JetpackATimer` (bc 104404): `if Fly System != "Jetpack" return`; Bind `TryActivateJetpack`; `time = SelectFloat(RandomFloatInRange(JetpackActivationIntervalMin, JetpackActivationIntervalMax), JetpackActivationIntervalMin, JetpackRandomizeActivationInterval)`; `K2_SetTimerDelegate(TryActivateJetpack, time, false)` -> `ReturnValue_24`.
- `AB_M_BOT.TryActivateJetpack` (bc 104634): `if not Jetpack? return`; `if not RandomBoolWithWeight(JetpackActivationChance)` -> `JetpackATimer()` (re-arm) ; else `Jetpack Current Force = 0` -> activation (bc 54663).
- Activation body (ubergraph bc 4618-5103, reached via Temp_bool_Variable_3 = true from bc 54663 or after the jump delay): `Jetpack Activated = true`; `Update Jetpack Air Control()`; `Jetpack Temp Target Force = SelectFloat(RandomFloatInRange(JetpackForceMin, JetpackForceMax), JetpackForceMin, JetpackRandomizeForce)`; `SetTimer(TryStopJetpack, RandomFloatInRange(JetpackForceDurationMin, JetpackForceDurationMax), false)`; if `JetpackTimeToFullForce > 0` -> play `Jetpack_Acceleration_TL` Timeline (length 1.0, UpdateFunc bc 51015: `Current Force = Lerp(0, Temp Target Force, Alpha)`) with playrate `1 / TimeToFullForce` from start; else `Jetpack Current Force = Temp Target Force`.
- `Jetpack Apply Force` (bc 104793-105497): `if not Jetpack? return`. If `Jetpack Activated`: `Jetpack Braking`, then, if `Check Ceiling Clearance(JetpackMinCeilingClearance)` fails, it deactivates and restarts `JetpackATimer()` (bc 105329-105354); else `dz = FMin(Vz + JetpackCurrentForce * Delta, JetpackMaxSpeed) - Vz`; `LaunchCharacter((0, 0, dz), false, false)`. If not activated (bc 105369): if `Check Floor Clearance(JetpackMinFloorClearance)` **fails**, so the floor is closer than that, -> `Force Activate Jetpack()` (bc 105402, 105497); else if `JetpackForceActivateWhenGrounded` and `IsMovingOnGround` -> `Force Activate Jetpack()`; else nothing.
  - `Jetpack Braking` is called at bc 104855 before the ceiling check: if `JetpackFallingBrakingSpeedSpin > 0` and `Vz < 0` -> `Vz = FInterpTo(Vz, 0, Delta, JetpackFallingBrakingSpeedSpin)` (applied directly to `CharacterMovement.Velocity.Z`).
- `TryStopJetpack` (bc 105512): `if not Jetpack? return`; `if RandomBoolWithWeight(JetpackDeactivationChance)` -> deactivate (`Jetpack Activated = false`; `JetpackATimer()`); else `SetTimer(TryStopJetpack, RandomFloatInRange(JetpackForceDurationMin, JetpackForceDurationMax), false)` (re-arm for one more force pulse without reactivation).
- `Force Activate Jetpack` (bc 105722): sets `Jetpack Activated = true` (and starts the force, skipping chance/interval checks).
- `Update Jetpack Air Control` (bc 105811): if `JetpackOverrideAirControl` -> `CharacterMovement.AirControl = Jetpack Activated ? JetpackAirControl : self.AirControl`; otherwise it returns without writing. Called only when `Jetpack Activated` changes (activation bc 4643, deactivation bc 5114, 105340, 105566) and from Reset Bot Variables (bc 949); not per tick. `Load Bot Config` copies `JetpackOverrideAirControl` and `JetpackAirControl` from the Bot SGO at bc 9660/9701 (dump L6039-6040); `LoadBotModel` never reads them. CDO `Jetpack Air Control = 0.5`, override false; all 3 shipped Jetpack bots leave both absent, so the override branch is dead for installed bots (docs/porting-followup.md C-004).
- Pre-activation jump: ubergraph bc 54426: if `JetpackJumpBeforeActivation`: if not `JetpackAllowJumpInAir` require `IsMovingOnGround`; `Jump In Air(JumpVelocity)`; `Delay(RandomFloatInRange(JetpackActivationDelayAfterJumpMin, JetpackActivationDelayAfterJumpMax))` -> bc 4618; then Temp_bool_Variable_3 true -> activation. (All 3 shipped bots have JumpBeforeActivation false/absent.)

**Vertical velocity update per tick** (the exact formula):

With `F = JetpackCurrentForce` (acceleration units, cm/s^2 **[inferred]**), `dt = DeltaSeconds`, `T = Jetpack Temp Target Force`, `M = JetpackMaxSpeed`:

1. `Check & Limit Terminal Velocity` (function dump L8026, 563 bytes): if `LimitTerminalVelocity?` and `Vz < 0` and `|Vz| > TerminalVelocity` -> `Vz = FInterpTo(Vz, -TerminalVelocity, Delta, TerminalVelocityDrag)`. Applied every tick after `Apply Force`; it only clamps falling (negative) velocity, never upward speed direct (upward speed is clamped by `JetpackMaxSpeed` inside Apply Force).
2. `Jetpack Braking`: if `FallingBrakingSpeedSpin > 0` and `Vz < 0` -> `Vz = FInterpTo(Vz, 0, Delta, FallingBrakingSpeedSpin)`.
3. `Apply Force` while active and clearances OK: `Vz_new = FMin(Vz + F * dt, M)` implemented as `LaunchCharacter((0,0, FMin(Vz + F*dt, M) - Vz), false, false)` - i.e. add `F*dt`, saturate the resulting `Vz` at `JetpackMaxSpeed` (cm/s), and deliver the difference as a vertical `LaunchCharacter` impulse; bXYOverride = false, bZOverride = false (gravity is not disabled; `GravityScale` still acts each tick).
4. Gravity between ticks is the standard CharacterMovement integration with `GravityScale = Bot_SGO.GravityScale * scenario GravityMultiplier`, the latter only with `UseCharMovSettings?` (Load Data From Profile bc 948; Load Bot Config bc 13913-14069; Respawn bc 2005). Disable Bot sets GravityScale = 0 (bc 434); Reset Bot Variables sets `Jetpack Activated = false` (bc 938). With the gravity of -1350 cm/s^2 of the game (C-096 in porting-followup.md), a Jetpack bot at GravityScale 0.6 accelerates downward at -810 cm/s^2 when the jetpack is off; when active, the net acceleration is `GravityScale * 1350` downward plus `F` upward (e.g. AIR BEGINNER force 1600-5000, max speed 150 cm/s upward), because `LaunchCharacter` adds to the current velocity rather than overriding gravity.
5. Clearances: `Check Floor Clearance` (dump L8121, 997 bytes): if `MinFloorClearance == 0` -> true; else pick socket component by type switch {0 `c_bottom_c`, 1 `sphere_c`, 2 `box_c`, 3 `Mesh`} `.GetSocketTransform("Down")`; line trace down 10000 cm on channel 3; hit -> `Distance >= MinFloorClearance`, miss -> true. `Check Ceiling Clearance` (dump L7866): same with `"Up"` socket and `c_head` (or `c_top`/`sphere_c`/`box_c`/`Mesh` when `CapsuleHideHead?`), returns hit -> `Distance >= MinCeilingClearance` else true; a false ceiling result deactivates.
6. Activation/deactivation state machine: timer `JetpackATimer` starts/restarts the cycle: wait `Random(IntervalMin, IntervalMax)`, roll `RandomBoolWithWeight(ActivationChance)`; success -> activate (force = `Random(ForceMin, ForceMax)` when RandomizeForce, else ForceMin; duration = `Random(DurationMin, DurationMax)`); on force-duration expiry `TryStopJetpack` rolls `RandomBoolWithWeight(DeactivationChance)`: true -> deactivate and restart `JetpackATimer()`, false -> re-arm `TryStopJetpack` for another `Random(DurationMin, Max)` pulse without re-rolling the force. A floor closer than `JetpackMinFloorClearance` while deactivated calls `Force Activate Jetpack()` (bypassing the chance roll); a blocked ceiling while active deactivates. While active the Timeline `Jetpack_Acceleration_TL` (length 1.0 s, UpdateFunc `Current Force = Lerp(0, Temp Target Force, Alpha)`) ramps the force from 0 to the target over `JetpackTimeToFullForce` when that field is > 0 (all 3 shipped bots set 0 -> immediate full force).

**Answer**: For Fly System Jetpack the vertical speed change per tick is `Vz += JetpackCurrentForce * dt`, saturating at `JetpackMaxSpeed` (upward), delivered via a Z-only `LaunchCharacter` impulse on top of normal gravity (`GravityScale` from the bot SGO x scenario multiplier); falling speed is limited by `FInterpTo(Vz, 0, Delta, FallingBrakingSpeedSpin)` when that spin > 0 and by `FInterpTo(Vz, -TerminalVelocity, Delta, TerminalVelocityDrag)` when `LimitTerminalVelocity?` and `Vz < -TerminalVelocity`. `FlyUp/FlyDown` events and the V1/V2 Fly System code paths do not touch Jetpack bots. Force activation is gated by floor/ceiling clearance traces, an activation-chance timer, and a duration/deactivation-chance loop as above. **[inferred]** the units cm/s, cm/s^2, s and the exact UE `FInterpTo`/gravity tick ordering; **[unresolved]** in-game measured acceleration curves (would require a runtime trace). Doc note: `docs/aimbeast-sgo-format.md` lists the Jetpack fields; the earlier "Fly System Jetpack not analysed" gap is resolved here; the CDO default `Jetpack Air Control = 0.5` is the only air-control effect unless a bot sets OverrideAirControl (none shipped do).

---

### Corrections to existing docs (statements superseded by these answers)

1. `docs/aimbeast-semantics.md:78` - wrong spawn rule ("KeepSpawnHeightFromGround? or SpawnInAir? -> raw transform"); correct rule: raw transform only when `Keep=false AND SpawnInAir?=true`; Keep=true always groundT; SpawnInAir?=false always groundT. Same line: "actor scale kept" wrong (Respawn discards the transform scale; only Location/Rotation are used).
2. `docs/porting-profiles.md:694-698, 1277-1279` - P_Spawn runtime placement marked **[unresolved]**; resolved: capsule centre = P_Spawn.Location, rotation = P_Spawn rotation, bSweep=false, bTeleport=true, after ClearCharacterFloor; P_Spawn BP has no placement logic. ClearCharacterFloor native slot +0x768 callee semantics remain unresolved.
3. `docs/porting-profiles.md:711-716`, `docs/aimbeast-decompiled-gaps.md:230` - "spawn actor scale is kept" wrong (same as item 1); `docs/aimbeast-decompiled-gaps.md:72-73` condition is right.
4. `docs/porting-profiles.md:1619-1624` - Q7 head-mesh geometry wrong on three counts: missing `* W` and `HR` draw; head relative Z scaled by parent c_top (`world = 0.35*R*VO*W^2`); head mesh base sphere radius is 50 cm (not 100 cm), giving world radius `17.5*HR*W`. Capsule radius `35R` and half-height `50H+35R` are right (times W).
5. `docs/porting-profiles.md` §2.5.1 - KeepDistance adjustment algorithm marked **[unresolved]** -> resolved (hard 0/1000 multipliers on FB + immediate FB re-pick + 0.75 "None" band suppression + 0.05 s delay; TDS hard string override); "which native pair wins" **[unresolved]** -> resolved (per-slot `MovementProfileNNOverrideSwapTime` wins inside LoadMovementProfile, else bot config pair).
6. `docs/aimbeast-decompiled-gaps.md:242` - "pakchunk 108/114 not scanned" -> now scanned (all 22 paks, 7776 files); MapScale still has no runtime consumer outside the 3 assets/schema; native struct-offset read remains unresolved.
7. `docs/aimbeast-sgo-format.md` - Fly System `JETPACK` path now resolved (case-insensitive match to BP literal "Jetpack" at bc 104404/104634/104793); SGO uppercase values vs BP literals are handled by UE's case-insensitive FString compare.
8. `docs/aimbeast-semantics.md`/`docs/porting-profiles.md` MapScale only in Scenario/New_Scenario/Scenario_Settings - confirmed and extended: also in `SGOs/Scenario.uasset` (the schema asset).

## KovaaKs

Scope of evidence used below: native decompiles/xrefs from `FPSAimTrainer-Win64-Shipping.exe` (Ghidra project `KovaaKs`, all addresses are `KB:` symbols of the analyzed Shipping exe); corpus statistics from `scripts/openq_corpus.py` run over the `.sce` corpus (1885 files) with temp output `%TEMP%/kov-timer/openq.txt`; docs `kovaaks-decompiled.md`, `kovaaks-sce-format.md`, `kovaaks-semantics.md`, `porting-profiles.md`, `aimbeast-semantics.md` and the Aimbeast Blueprint dump `D:\Projects\aimbeast-reverse-engineer\notes\decompiled\AB_C_Trainer.txt`.

### 9. Does a bot pick new directions when its dodge profile changes?

**Answer: only when the axis' reset-behaviour byte is `EverySpawn` (1).** On a dodge-profile apply/switch, `KB:FUN_1411d5eb0` re-runs the direction state-machine init for an axis if and only if that axis' reset-behaviour byte (`bot+0x683` = `DodgeProfileNative+0x11b` LeftRight, `bot+0x684` = `+0x11c` ForwardBack) equals 1; for any other value the direction state continues unchanged. Timers are not reset by the apply itself; they are rescheduled only on the rotation/timer paths. **[confirmed]** (decompile of `KB:FUN_1411d5eb0`, `KB:FUN_1411d0560`, `KB:FUN_1411d04d0`, `KB:FUN_1411d8060`, `KB:FUN_1411d22b0`, `KB:FUN_1411d6cd0`, `KB:FUN_1411d0050`; displacement scans `disp683`, `disp684`; `porting-profiles.md` §2.3.1, §2.3.2, §2.3.4, §2.3.5).

Apply function `KB:FUN_1411d5eb0(bot[, name])` (the runtime by-name profile apply) does this:

1. It copies the profile to `bot+0x568` (`FUN_1411c6be0`) and does the bookkeeping of the timers for its change (`FUN_1411cbfa0`).
2. Only if the index of the profile (`bot+0x738`) is another one than before, and there was one before: it lets go of the jump and crouch keys
   (`FUN_14156dee0`, `FUN_14156de60`) and stops the timers at `bot+0x7c8`, `+0x7d0`, `+0x7f0` and `+0x800` (`FUN_1411d5950`). If the byte
   `bot+0x5e0` is 0, the loops of crouching and jumping begin again (`FUN_1411cd1a0`, `FUN_1411d0b30`). Otherwise it calls `FUN_1411c98e0`.
3. If the byte `bot+0x683` is 1, LeftRight picks a new direction (`FUN_1411d0560`).
4. If the byte `bot+0x684` is 1, ForwardBack does too (`FUN_1411d04d0`).

- The direction state-machine init/pick functions are `KB:FUN_1411d0560` (LeftRight) and `KB:FUN_1411d04d0` (ForwardBack) (`porting-profiles.md` §2.3.2). Their only callers are `KB:FUN_1411d0050` (spawn init) and `KB:FUN_1411d5eb0` (profile apply) **[confirmed]** (caller xrefs, `DispFns` output). So a new direction pick happens at spawn and at apply only for axis behaviour == 1.
- The apply does **not** call `KB:FUN_1411d6cd0` (direction-timer scheduling), `KB:FUN_1411cbfa0` is called (profile-change timer bookkeeping), and it does **not** call the profile pick functions `KB:FUN_1411cb4f0` / `KB:FUN_1411cb5e0` (`porting-profiles.md` §2.3.4). **[confirmed]**
- Per-bot rotation: `KB:FUN_1411d8060(bot, char)` is the timer-fire function (callers `1411d62d0`, `1411d8050`, `1411d22b0`, `1411d6140`, `1411d83b0`, `1411c81a0`, `1411d3520`). It picks the next profile index (sequential `(old+1) % count` when `bot+0x454==0`; weighted pick `KB:FUN_141246b80` when `bot+0x455==0`; third branch via `KB:FUN_1411d5480`), stores it in `bot+0x738`, then calls `FUN_1411d5eb0(bot, name)` — so every rotation goes through the same apply and inherits the `EverySpawn` re-roll rule — followed by `KB:FUN_1411d22b0` and `KB:FUN_1411d6cd0`. `FUN_1411d22b0` calls `FUN_1411cbfa0` and either recurses immediately into `FUN_1411d8060(bot,0)` when `*(float*)(bot+0x534)==0.0` or schedules timer handle `bot+0x758` with delay `*(float*)(bot+0x534)`. `FUN_1411d6cd0` schedules the LeftRight direction timer with a random delay drawn from `bot+0x58c`..`bot+0x590` and reschedules the ForwardBack timer via `KB:FUN_1411d1310`. Per-bot rotation chain `1411d3520 -> 1411d2f60 -> 1411d8060(bot,1) -> 1411d5eb0` arrives with `oldIdx = -1`, so the jump/crouch index-changed block fires only on real changes. **[confirmed]**
- Reaction-triggered swaps: `KB:FUN_1411d83b0` (called by blocked/collision reaction `1411cc130` and damage reaction `1411c81a0`) has `FUN_1411d8060`, `FUN_1411d5eb0`, `FUN_1411d22b0`, `FUN_1411d6cd0` and `FUN_141246b80` among its callees — reaction swaps also pass through `FUN_1411d5eb0` and the same re-roll rule. **[confirmed]** (call graph, decompile of `FUN_1411d83b0`).
- UFunction (Blueprint-callable) setters: `KB:FUN_1411d5d60(bot, out, profilePtr, char param_4)` (caller `1415c7cd0`) copies the profile into `bot+0x568` (`FUN_1411c6be0`), calls `FUN_1411cbfa0(bot)` and `FUN_1411d6cd0(bot)`, and cancels timer `bot+0x758` when `param_4 == 0`; it never calls `FUN_1411d0560/FUN_1411d04d0`. `KB:FUN_1411d5e10(bot, outErr, assetName, char param_4)` (caller `1415c7e80`) loads by asset name (`FUN_1413077d0(DAT_1453291b0, assetName, bot+0x568)`; on failure `FUN_1411d5790(bot)` and error 10), calls `FUN_1411d6cd0()`, then either `FUN_1411d22b0()` (`param_4 != 0`) or `FUN_1411cb780(bot)` (`param_4 == 0`); it also never touches the direction state init. **[confirmed]**
- Scenario-level changes: every profile-apply function found (`FUN_1411d5eb0`, `FUN_1411d5d60`, `FUN_1411d5e10`, `FUN_1411d8060` rotation) takes a bot actor and writes `bot+0x568`; no scenario-level dodge-profile apply function was found. Scenario data only supplies the per-bot profile list/weights that feed `FUN_1411d8060`. **[inferred from exhaustive caller/decompile of the listed functions; a separate scenario-level setter cannot be ruled out]**.
- Enum values: `EResetStrafeBehavior` UEnum `0x14401c0d0`: `InitialSpawn=0`, `EverySpawn=1`, `SwapDodgeProfile=2` (`porting-profiles.md` §2.3.5; corpus: InitialLeftRight 1467/413/61, InitialForwardBack 1559/318/64). Only `== 0` and `== 1` comparisons exist on `bot+0x683/+0x684` (in `FUN_1411d0050` and `FUN_1411d5eb0`; `disp683`/`disp684` scans). The behaviour for enum value `2` (`SwapDodgeProfile`) is therefore **[unresolved]**: no `== 2` site was located, so it matches neither branch at apply time; what it does at spawn or elsewhere was not found.
- Still **[unresolved]** from `porting-profiles.md` §2.3.4: the two change-time pairs (`MinProfileChangeTime/MaxProfileChangeTime` vs Bot Profile `DodgeProfileMinChangeTime/MaxDodgeProfileChangeTime`) and which one terminates the active profile — not addressed by this question's code path.

### 10. Units of Character Profile height, radius, camera offset and ProjBB keys

**Answer: all lengths are Unreal centimetres, passed raw to the engine.** `MainBBHeight`/`ProjBBHeight` are the **full** Z extent (not half-height), `MainBBRadius`/`ProjBBRadius` are the **radius / half-extent** (X and Y, and the radius of the capsule/sphere), head radii are radii, head offsets are a signed Z offset from the shape centre, and `CameraOffset` is a float3 `(x, y, z)` added directly to the hitbox stylized-shape positions without any scale. No unit conversion is applied before the capsule size / shape build; the only constants seen (`0.01`, `0.02`) are fixed scale factors in the custom-shape conversion function. **[confirmed for field roles and raw pass-through; **[inferred]** that the raw numeric unit is cm, from the UE4 capsule API (cm) and the corpus human-size values]**

Native reader and data flow:

- `KB:FUN_141347780` is the `[Character Profile]` native reader (`porting-profiles.md` §2.3.6 previously recorded "native reader not located"; this supersedes it). It fills a 0x2b8-byte struct from the profile asset (callers `141306f70`, `14158b750`, `1413548d0`). Mapped fields (key looked up through `FUN_14133fbd0`): `+0x30` StepUpHeight, `+0x34` CrouchHeightModifier, `+0x38` CrouchAnimationSpeed, `+0x3c/+0x40/+0x44` CameraOffset vec3, `+0x48` HeadshotOnly, `+0x4c` DamageKnockbackFactor, `+0x118` BlockSelfDamage, `+0x119` InvinciblePlayer, `+0x11a` InvincibleBots, `+0xe0` MainBBType, `+0xe4` MainBBHeight, `+0xe8` MainBBRadius, `+0xec` MainBBHasHead, `+0xf0` MainBBHeadRadius, `+0xf4` MainBBHeadOffset, `+0xf8` MainBBHide, `+0xfc` ProjBBType, `+0x100` ProjBBHeight, `+0x104` ProjBBRadius, `+0x108` ProjBBHasHead, `+0x10c` ProjBBHeadRadius, `+0x110` ProjBBHeadOffset, `+0x114` ProjBBHide. **[confirmed]** (decompile `prof_readers.txt`).
- `KB:FUN_14120ff10(pawn)` -> `KB:FUN_141211f50(pawn, profile)` copies the whole 0x2b8 struct to `pawn+0x610`, so at runtime: `pawn+0x64c/+0x650/+0x654` = CameraOffset x/y/z (float3, 12 bytes), `pawn+0x65c` = DamageKnockbackFactor, `pawn+0x6f0..+0x708` = MainBB (Type 0x6f0, Height 0x6f4, Radius 0x6f8, HasHead 0x6fc, HeadRadius 0x700, HeadOffset 0x704, Hide 0x708), `pawn+0x70c..+0x724` = ProjBB (Type 0x70c, Height 0x710, Radius 0x714, HasHead 0x718, HeadRadius 0x71c, HeadOffset 0x720, Hide 0x724). It then calls `FUN_141210bf0`, `FUN_141211900`, `FUN_14156e030`, `KB:FUN_141213c80` (capsule install), `FUN_14156e070`, `KB:FUN_141212c00` (shape scaling), `FUN_1412138f0`, `FUN_141211af0`, `FUN_1412114d0`, `FUN_1431b3f30`. **[confirmed]**
- Capsule path `KB:FUN_141213c80`: calls `FUN_142c91760(*(pawn+0x290), *(float*)(pawn+0x6f8), fVar13, 1)` — `MainBBRadius` is passed unchanged as the capsule/cylinder radius, and `fVar13` is the half-height derived from the scaled shape (`MainBBHeight` is a full extent). Shape helpers dispatched by component id `pawn+0x6f0`/`0x6f4..`: `FUN_1412013a0`, `FUN_141201f10`, `FUN_141200920`. **[confirmed for the raw pass of radius; "cm" and "half-height derived from full height" **[inferred]** from UE4 `SetCapsuleSize(Radius, HalfHeight)` conventions and the corpus H=2R check below]**
- Custom shape path `KB:FUN_141212c00`: ProjBB uses `*(float*)(pawn+0x710) * *(float*)(pawn+0xda0)` (Height x scale) and radius `*(float*)(pawn+0x714)`; `DAT_1440e9dd4 = 0.02f` and `DAT_143e0b168 = 0.01f` scale shape extents, head radius is multiplied by 0.02, and head offset uses `MainBBHeadOffset (0x704) + HeadRadius (0x700/0x720) + 0.5 * scale * MainBBHeight (0x6f4)` — i.e. the code treats Height as **full** height and HeadOffset as a signed Z offset from the shape centre. **[confirmed for the formula; units cm **[inferred]**]**
- CameraOffset consumers: `KB:FUN_141200920`, `KB:FUN_1412013a0`, `KB:FUN_141201f10` (the hitbox stylized-shape helpers) read the float3 at `pawn+0x64c..+0x654` and **add** it unscaled to the shape world position (`ADDSS xmm9, [rcx+0x64c]`; `MOVSD xmm9, [rcx+0x64c]`). Displacement scan for `0x650`+`0x654` across all functions gives 27 hits, of which only these three shape helpers touch the pawn CameraOffset; no camera-component or view-offset consumer was found. Whether `CameraOffset` also moves the actual first-person camera is therefore **[unresolved]**; its layout and order are `x=+0x3c`, `y=+0x40`, `z=+0x44` in the profile struct (= `pawn+0x64c/+0x650/+0x654`), confirmed by the shape helpers. **[confirmed for order; consumer scope **[unresolved]**]**

Corpus evidence (`scripts/openq_corpus.py`; 5520 `[Character Profile]` blocks in 1885 `.sce` files; temp output `openq.txt`):

- `MainBBHeight`: n=5520, 300 distinct, range 2e-05..600; top 2.0 (623), 230 (451), 128 (349), 120 (323), 320 (215), 300 (207), 0.02 (154), 400 (131), 0.2 (126), 150 (124), 200 (115), 100 (103).
- `MainBBRadius`: n=5520, 327 distinct, range 1e-05..300; top 1.0 (690), 60 (665), 55 (522), 0.01 (154), 45 (134), 10 (132), 0.1 (131), 100 (119), 25 (119), 15 (115), 30 (111), 50 (111).
- Height = 2 x Radius within 0.5% in 3026/5520 blocks (Spheroid 2453, Cylindrical 470, Cuboid 103); a further 685 Spheroid blocks do not satisfy it. This matches Height = full Z extent and Radius = half-extent/radius for spheres, with non-spherical spheroids/cylinders carrying H != 2R. Top `(type, H, R)` triples: `(Cylindrical, 230, 55)` 432, `(Spheroid, 2, 1)` 323, `(Spheroid, 128, 60)` 317, `(Cylindrical, 2, 1)` 291, `(Spheroid, 120, 60)` 286, `(Spheroid, 0.02, 0.01)` 154, `(Spheroid, 0.2, 0.1)` 117, `(Cylindrical, 320, 58)` 97.
- `MainBBType`: Spheroid 3138 / Cylindrical 2244 / Cuboid 138; `MainBBHasHead`: False 4735 / True 785.
- `MainBBHeadRadius`: n=5520, 93 distinct, range 0.004312..270; top 45 (2083), 0.1 (1897), 0.01 (299), 10 (277), 1 (239), 180 (75), 16 (48), 18.5 (46), 14 (44), 70 (32), 25 (31), 60 (27).
- `MainBBHeadOffset`: n=5520, 37 distinct, range -256..300; top 0 (5130), 1 (87), -0.1 (59), -45 (30), 300 (29), -100 (23), 1.3 (18), -124 (17), -10 (15), -20 (14), -33 (13), 50 (12). Offset-formula matches (count of blocks where the value equals the formula): `H/2-R` 2951, `-(H/2-R)` 2950, `H/2-R+HR` 1314, `-(H/2-R+HR)` 1305, `R-HR` 384, `H/2-HR` 353, `-(H/2-HR)` 353, `H/2` 241, `-H/2` 241, `H` 68 — consistent with a signed Z offset in the same length unit as H/R (examples: `(Spheroid,120,60,HR 0.1,Offset 0)` 248, `(Spheroid,0.02,0.01,HR 0.01,0)` 145).
- `ProjBB`: `ProjBBHeight` 99 distinct, 2e-05..600, top 230 (1687), 128 (804), 2 (502), 50 (352), 60 (303), 300 (188), 80 (122), 6.9 (107); `ProjBBRadius` 100 distinct, 1e-05..300, top 55 (1692), 60 (828), 1 (520), 25 (338), 30 (327), 100 (145), 0.01 (130); `ProjBBHeadRadius` 30 distinct, 0.01..180, top 45 (2753), 0.1 (2008), 0.01 (196), 10 (141), 180 (95); `ProjBBHeadOffset` 22 distinct, -220..50, top 0 (5122), 1 (156), 0.01 (64), -0.1 (59), -124 (23), -100 (18), 25 (16). H=2R within 0.5%: 1999/5520 (Spheroid 1236, Cylindrical 672, Cuboid 91). Top `(type,H,R)`: `(Cylindrical,230,55)` 1583, `(Spheroid,128,60)` 787, `(Cylindrical,2,1)` 339, `(Spheroid,50,25)` 327, `(Spheroid,60,30)` 290, `(Cylindrical,6.9,3)` 107, `(Cylindrical,110,55)` 87, `(Cylindrical,300,20)` 83, `(Spheroid,80,100)` 76, `(Cylindrical,20,10)` 60. `ProjBBType`: Cylindrical 2873 / Spheroid 2535 / Cuboid 112; `ProjBBHasHead`: False 4349 / True 1171.
- `CameraOffset`: n=5520; x non-zero 0, y non-zero 0, z>0 779, z=0 4526, z<0 215. Top triples: `(0,0,0)` 4526, `(0,0,80)` 477, `(0,0,-1)` 173, `(0,0,36)` 82, `(0,0,65)` 50, `(0,0,30)` 40, `(0,0,150)` 39, `(0,0,220)` 29, `(0,0,160)` 13, `(0,0,-9)` 12, `(0,0,-94)` 10, `(0,0,50)` 10, `(0,0,145)` 8, `(0,0,48)` 8, `(0,0,-40)` 6, `(0,0,100)` 5. Only z varies in the corpus, in the same numeric scale as the hitbox heights (e.g. 80, 150, 220) — consistent with cm; component order x,y,z confirmed from offsets.

Per-field unit summary:

| Field | Meaning | Unit | Tag |
|---|---|---|---|
| `MainBBHeight` / `ProjBBHeight` | full Z extent (capsule/cylinder total height) | cm | role **[confirmed]** (`FUN_141213c80`, `FUN_141212c00`), unit **[inferred]** |
| `MainBBRadius` / `ProjBBRadius` | radius = half-extent X/Y = capsule radius | cm | **[confirmed]** raw pass to capsule radius; cm **[inferred]** |
| `MainBBHeadRadius` / `ProjBBHeadRadius` | head sphere radius | cm | **[confirmed]** usage (x0.02 shape scale); cm **[inferred]** |
| `MainBBHeadOffset` / `ProjBBHeadOffset` | signed Z offset from shape centre | cm | **[inferred]** (usage formula + corpus formula matches) |
| `CameraOffset` | vec3 (x,y,z), additive shape position offset, unscaled | cm | **[confirmed]** additive unscaled use; cm **[inferred]**; camera-component consumer **[unresolved]** |
| `MainBBType` / `ProjBBType` | Spheroid / Cylindrical / Cuboid enum | n/a | **[confirmed]** |

Note on outliers: values like `0.02` / `0.01` (154/130 blocks) appear as tiny spheres; the engine applies no implicit m->cm conversion — the numeric value is used as-is (the only scaling constants are the fixed `0.01`/`0.02` in `FUN_141212c00`).

### 11. Spread, recoil and knockback: values -> degrees / speed

**Answer: the store-to-runtime layout of every `[Weapon Profile]` key is known **[confirmed]**, and the knockback impulse formula is known **[confirmed]** (`KB:FUN_141203a50`: impulse = normalized direction x a x b x `DamageKnockbackFactor` x 100.0f); the spread-angle and recoil formulas were NOT found **[unresolved]** — no native consumer of the spread/recoil fields was located, and the mapping of the weapon KnockbackFactor/FlatKnockback keys into the knockback call arguments is not directly observed [inferred from the RPC structure].**

Native `[Weapon Profile]` reader `KB:FUN_14135a0c0` (0x458-byte struct) — offsets confirmed from `prof_readers.txt`:

- `0x14` ShotsPerClick, `0x1c` KnockbackFactor, `0x20` TimeBetweenShots, `0x24` Pierces, `0x174` MaxRecoilUp, `0x178` MinRecoilUp, `0x17c` MinRecoilHoriz, `0x180` MaxRecoilHoriz, `0x184` FirstShotRecoilMult, `0x188` RecoilAutoReset (byte), `0x18c` TimeToRecoilPeak, `0x190` TimeToRecoilReset, `0x1b4` AAMode, `0x20c` KnockbackFactorAir, `0x210` RecoilNegatable (byte), `0x258` UsePerShotRecoil (byte), `0x25c` PSRLoopStartIndex, `0x260` PSRViewRecoilTracking, `0x264/0x268/0x26c` PSRCapUp/Right/Left, `0x270` PSRTimeToPeak, `0x274` PSRResetDegreesPerSec, `0x278` PSR[0..29] array (8 bytes each via `FUN_14133f260`, up to 0x368), `0x288` CircularSpread (byte), `0x28c` SpreadStationaryVelocity, `0x294` FlatKnockbackHorizontal, `0x298` FlatKnockbackVertical, `0x2b0` RecoilCrouchScale, `0x2b4` RecoilADSScale, `0x2b8` PSRCrouchScale, `0x2bc` PSRADSScale, `0x2c8` AimPunchAmount, `0x2cc` AimPunchResetTime, `0x2d0` AimPunchCooldown, `0x2e0` UsePerBulletSpread (byte), `0x2e8` PBS[0..15] array (8 bytes each via `FUN_14133eed0`), `0x304` FlatKnockbackHorizontalMin, `0x308` FlatKnockbackVerticalMin, `0x374` SpreadDecayDelay.
- Spread float4 keys: `SpreadSSA` `0xf4..0x100`, `SpreadSCA` `0x104..0x110`, `SpreadMSA` `0x114..0x120`, `SpreadMCA` `0x124..0x130`, `SpreadSSH` `0x134..0x140`, `SpreadSCH` `0x144..0x150`, `SpreadMSH` `0x154..0x160`, `SpreadMCH` `0x164..0x170`. **[confirmed offsets]**
- Storage: `KB:FUN_141231010` (loadout/scenario loader) loads profiles with `KB:FUN_14130ace0(path -> 0x458 struct)` into an embedded copy at `container+0xd78`, and copies via `KB:FUN_141222fe0` into arrays at `container+0x1a88` (count `+0x1a90`) and `container+0x1a98` (count `+0x1aa0`), stride 0x458; derived objects are built at `container+0x510` and `container+0x718` through `FUN_1412dadd0` / `FUN_141224120`. **[confirmed]** (decompile `q11_dec3.txt`).

Corpus statistics (`scripts/openq_corpus.py`, 2753 `[Weapon Profile]` blocks in 1885 files; temp `openq.txt` lines 53-158):

- Recoil: `MaxRecoilUp` 0 x2724, 0.3 x10, 4.5 x6, 1.0 x5, 4.0 x3, 0.9 x2, 1.6 x2, 0.1 x1 (non-zero in only 29 blocks); `MinRecoilUp` 0 x2724, 0.3 x10, 1.0 x7, 4.5 x6, 4.0 x3, 0.9 x2, 0.1 x1; `MinRecoilHoriz` 0 x2738, -0.3 x10, -0.25 x2, 0.5 x2, 0.1 x1; `MaxRecoilHoriz` 0 x2738, 0.3 x10, 0.25 x2, 0.9 x2, 0.1 x1; `FirstShotRecoilMult` 1.0 x2717, 0.0 x33, 0.5 x2, 4.0 x1; `RecoilAutoReset` False 2621 / True 132; `RecoilNegatable` False 2653 / True 100; `TimeToRecoilPeak` 0.05 x2550, 0.0 x119, 0.1 x58, 0.001 x11, 0.0001 x10, 0.3 x2, others x1; `TimeToRecoilReset` 0.35 x2546, 0.0 x66, 0.1 x63, 0.45 x45, 0.075 x10, 0.4 x7, 0.44 x4, 0.05/0.3/0.5 x2, others x1; `RecoilCrouchScale` 1.0 x2733, 0.0 x20; `RecoilADSScale` 1.0 x2732, 0.0 x20, 0.5 x1; `UsePerShotRecoil` True 12 / False 2741; `BaseChargeRecoilFactor` n=1763 all 0.0.
- Per-shot recoil: `PSRTimeToPeak` 0.175 x1940, 0.095 x802, 0.16 x10, 0.1 x1; `PSRResetDegreesPerSec` 40 x2740, 35 x10, 100 x2, 50 x1; `PSRCapUp` 9 x2740, 90 x13; `PSRCapLeft`/`PSRCapRight` 4 x2741, 90 x12; `PSRLoopStartIndex` 0 x2740, 10 x12, 8 x1; `PSRViewRecoilTracking` 0.45 x2650, 0.0 x100, 0.6 x2, 1.0 x1; `PSRAutoReset` True 2752/False 1; `PSRManualNegation` False 2750/True 3; `PSRADSScale` 1.0 x2751, 0.8 x2; `PSRCrouchScale` 1.0 x2751, 0.9 x2; `PSR[i]` n=359, top (1.7,0.2) x20, (0.5,0.0) x11, (-0.1,0.0) x10, (-0.1,1.2) x10, (-0.3,1.1) x10, (-0.4,2.55) x10; 30 slots, blocks use PSR0..7 (13), PSR8..24 (12), PSR25..29 (10).
- Spread: all eight 4-float tuples share the common values `[1,1,-1,5]`, `[1,1,-1,0]`, `[0,0,0,0]`, `[0,0.1,0,0]`, `[1,1,0,0]`, `[2,5.5,0,3]`, `[4,15,-9,2.5]`; e.g. `SpreadSSA`: `[1,1,-1,5]` 1346, `[1,1,-1,0]` 764, `[0,0,0,0]` 275, `[0,0.1,0,0]` 196, `[1,1,0,0]` 100, `[2,5.5,0,3]` 44; `SpreadMSH`/`SpreadSSH` are dominated by `[0,0.1,0,0]` (1301/1682) and `[0,0.1,0,5]` (386). `CircularSpread` True 2201 / False 552; `UsePerBulletSpread` True 100 / False 2653; `SpreadStationaryVelocity` 0 x1768, 300 x966, 390 x10, 148.5 x6, 5 x2, 148 x1; `SpreadDecayDelay` 0 x2485, 1.0 x1 (n=2486). `PBS[i]` n=2963: `[0,0]` 2803, `[0.5,0]` 17, `[0.5,45]` 17, `[0.5,90]` 17, `[0.5,135]` 17, `[0.5,180]` 17, `[0.5,225]` 17, `[0.5,270]` 17, `[0.5,315]` 17, `[0.7,0]` 2; PBS0 present 2514, PBS1..3 52, PBS4 50, PBS5..9 45, PBS10..15 3 each.
- Knockback keys: `KnockbackFactor` 0 x1745, 4 x615, 2 x242, 0.1 x96, 9 x32, 0.2 x10, 1 x8, 5 x2, 0.4347/3/80 x1; `KnockbackFactorAir` 0 x1686, 4 x857, 0.1 x96, 9 x50, 2 x31, 0.2 x10, 14 x9, 1 x7, 5 x2, 0.86956 x1; `FlatKnockbackHorizontal` 0 x2733, 40 x7, 500 x3, 12 x2, 15 x2, 45 x2, -5000/30000/8/830 x1 (same distribution for `FlatKnockbackHorizontalMin`); `FlatKnockbackVertical` 0 x2743, 40 x7, -680/100000/1555 x1 (same for `FlatKnockbackVerticalMin`).
- `[Character Profile]` `DamageKnockbackFactor` (5520 blocks): 0 x3402, 8 x1471, 4 x503, 32 x95, 1 x41, 6 x5, 2 x2, 3 x1 (range 0..32).
- `[Melee Ability Profile]` (305 blocks): `FlatKnockbackHorizontal` 0 x234, 12 x16, 760 x14, 500 x7, 600 x6, 24 x5, 30 x5, 27 x4, 100000 x2, 1700 x2; `FlatKnockbackHorizontalMin` range -1500..100000, top 0 x234, 12 x16, 760 x14, -600 x6, 24 x5, 30 x5, 500 x5, 27 x4, -1500 x2, -50 x2; `FlatKnockbackVertical` 0 x83, 8 x40, -8 x38, -40 x17, 40 x17, 12 x11, -9 x8, -12 x5, 7.2 x5, -10 x4 (range -2000..2500); `HurtboxAirKnockbackFactor` 1.0 x214, 0.0 x91; `HurtboxGroundKnockbackFactor` 1.0 x214, 0.0 x90, 50.0 x1.

Knockback consumer — found and confirmed (pawn side):

- `KB:FUN_141203a50(victim, float* hitPoint, float a /*xmm2*/, float b /*xmm3*/)` is the single native impulse helper (decompile `q11_dec4.txt`; disassembly verified with capstone):
  - component = `*(victim+0x290)`; world position = `*(float3*)(component+0x1d0)` (0x1d0/0x1d4/0x1d8);
  - `dir = normalize(componentPos - *hitPoint)` (rsqrt Newton refine, only if `|d|^2 > 1e-8`, `DAT_143e0b148 = 1e-8`);
  - `scale = a * b * (*(float*)(victim+0x65c)) * 100.0f` — `0x65c` is `DamageKnockbackFactor` (copied by `FUN_141211f50`), `DAT_143e07b10 = 100.0f` (`0x42c80000`);
  - `vec = dir * scale`; if `*(longlong**)(victim+0x288) != 0`: `(**(code**)(*plVar2 + 0x810))(plVar2, &vec, 0)`.
  - So **impulse = normalize(componentWorldPos - hitPoint) * a * b * DamageKnockbackFactor * 100.0f**. The `100.0f` and `DamageKnockbackFactor` factor are **[confirmed]**; reading the vector as a velocity/impulse in cm/s (UE CharacterMovement units) and the identity of the object at `victim+0x288` are **[inferred]/[unresolved]** respectively (the vtable slot `+0x810` receiver was not identified by name).
- `KB:FUN_14120c3a0(victim, float param_2, attacker, float3* hitDir, float param_5)` (decompile `q11_dec5.txt`): primary call `FUN_141203a50(victim, &hitDir, param_2, param_5)`; a negative-`param_2` branch passes `-param_2` and `-param_5` (same product); the attacker-side branch (when `attacker` is a valid pawn, `! = victim`) calls `FUN_141203a50(attacker, &zero, *(float*)(attacker+0x8b8) * 0.01f * param_2, -0.0f)` — `DAT_143e0b168 = 0.01f`; the 4th argument is the .rdata constant `DAT_1440f2078` (0x80000000 = -0.0f), so the attacker-side product is zero (no observable self-knockback from this path; intent **[inferred]**). `param_2` is damage-like (compared to 0, triggers pawn vtable `+0x590` event, accumulates into `victim+0x1cb`), so `param_5` is the knockback factor in the main path **[inferred]**.
- Network/RPC entry points: `KB:FUN_141574560` deserializes 7 scalars and calls `KB:FUN_1412155a0(victim, param_2..param_5, param_6, param_7, bool)`, which calls `FUN_14120c3a0(victim, param_3, param_4, param_5, uVar2)` where `uVar2 = param_7`, unless `(**(code**)(**(victim+0x288) + 0x568))()` returns non-zero, in which case `uVar2 = param_6` (`q11_dec7.txt` lines 143-148; identical pattern in `KB:FUN_141210180`, `q11_dec8.txt` lines 19-24). I.e. the damage sender transmits **two alternative knockback factors**; the receiver picks one by a boolean predicate on the object at `victim+0x288`, and the chosen one is multiplied by damage and `DamageKnockbackFactor` x 100 in `FUN_141203a50`. This two-factor air/ground selection matches `KnockbackFactor` (`0x1c`) vs `KnockbackFactorAir` (`0x20c`) **[inferred]**; a direct read of those profile offsets feeding the RPC arguments was not observed — missing evidence: the sender-side function that builds the RPC call from the weapon runtime object.
- Other wrappers using the same helper: `FUN_14120cb80`, `FUN_14120d560` (uses `*(float*)(pawn+0x8b8) * 0.01f * param_2`, 4th arg `-0.0f`), `FUN_141210b10`, `FUN_141210b80`, `FUN_1411df490`, `FUN_1411df9f0`, `FUN_14156e770` (RPC deserializer). **[confirmed]**

**Found later in 3.9.16 [read]** (C-109): shots read the flat push in 0x14108ef50 and use it in 0x141063300, and the spread is in 0x14108eb30, 0x14108cb60 and 0x14108e280. What follows is the older search.

Knockback keys not connected: `FlatKnockbackHorizontal/Vertical` (+ `Min` variants, weapon `0x294/0x298/0x304/0x308`, melee ability keys) and `[Character Profile]`/melee `*KnockbackFactor` fields: no consumer found. Displacement scan `need:0x294 need:0x298` (153 hits) float-op candidates decompiled: `FUN_141463990` and `FUN_141463de0` operate on a different struct with pointer fields `+0x260/+0x268` and `+0x3a4..+0x3b0` (a beam/trace-like component, `q11_dec6.txt`); `FUN_143023980` is a quaternion/transform update over `+0x1c0..+0x1d8`, `+0x260/+0x268` pointers, `+0x294/+0x298` scratch; `FUN_143491140` is a large unrelated struct (`+0x25c` bit flags, `+0x300/+0x308`). None is the 0x458 `WeaponProfile` or the pawn copy. These key->impulse formulas are therefore **[unresolved]**; missing evidence: the firing/hit function that reads `KnockbackFactor*`/`FlatKnockback*` out of a `WeaponProfile` or derived weapon object.

Spread and recoil consumer — **[unresolved]**. No native function was found that reads the spread or recoil fields and converts them to a cone angle, camera kick or recovery. Searches performed across all 190,593 functions (`DispFns` displacement scans; logs in `%TEMP%/kov-timer/disp_*.txt`):

- co-occurrence scans requiring all offsets in a tuple: `(0x18c, 0x190)` TimeToRecoilPeak+TimeToRecoilReset -> 260 functions; `(0x174, 0x178, 0x17c, 0x180)` four recoil keys -> 117; `(all nine Spread* tuples 0xf4..0x164)` -> 33; `(0x25c, 0x264, 0x268, 0x26c, 0x270, 0x274)` PSR fields -> 33; `(0x294, 0x298)` -> 153; `(0x65c)` -> 40; targeted pairs `(0x288, 0x28c)` 166 hits, `(0x1b4, 0x20c)` 62, `(0xf4, 0x18c, 0x190)` 45, `(0x2e0, 0x2e8)` 578, `(0x174, 0x18c, 0x374)` 17, `(0x304, 0x308)` 77 (batch7, temp `wscanA..F.txt`). After removing profile readers (`FUN_14135a0c0`, `FUN_14132c4a0`, `FUN_1413700b0`, `FUN_141347780`), copy constructors/assigners (`FUN_141222fe0`, `FUN_1413016a0`, `FUN_1411ff9c0`, `1427fc850`, `14283e360`, `1430b2a80`, `1430c96d0`, ...), default initialisers and stack-slot coincidences, the only float arithmetic on a scanned pair was in `FUN_141238160` (floats at `+0x2e0/+0x2e8`, where the profile has a byte at `0x2e0`), `FUN_1412260b0`/`FUN_141226b70` (write int `1` at `+0x304`, where the profile has the float `FlatKnockbackHorizontalMin`), `FUN_140536970`, `FUN_1429dfd40` — none has the 0x458 `WeaponProfile` layout.
- decompiled and ruled out as false positives: `FUN_143661550`, `FUN_143011940` (render/skinning quaternion math), `FUN_14323d5b0` (struct-to-struct conversion), `FUN_142707290` (replay recorder with a hash/FP16 buffer), `FUN_142357380` (collision sphere-query math), `FUN_14359f540` / `FUN_14359fbe0` / `FUN_1435a0f50` / `FUN_1435a2300` (a 0x1e0-byte trace/beam-like struct using `0x170..0x1b0` with a float at `0x188`, not the profile), `FUN_141dea760` (FX/object-pool builder reading a different global `DAT_145533750`), `FUN_142d8c890` (spring-arm/camera rotation smoothing using quaternions, constants 3.0/30.0).
- Structural reason candidates were missed: raw-offset scans only catch consumers that hold a direct pointer to the 0x458 `WeaponProfile`; per `FUN_141231010` the runtime profile is embedded at container `+0xd78` or stored in 0x458-stride arrays (`+0x1a88`, `+0x1a98`) and copied into derived objects (`+0x510`, `+0x718`), so firing code may read through composite offsets or derived/runtime structures not yet located. Missing evidence: the weapon firing / recoil simulation function (the one that calls `GetSpread`-like read of `0x114..0x170` and `0x174..0x190` and applies a cone to `LineTrace`/`AddRecoil`); not found. Consequently: whether spread is a cone half-angle or full angle, degrees or tangent spread, uniform vs gaussian, per-shot recoil units (degrees per shot vs accumulated pitch), and the recoil decay law (all corpus time fields `TimeToRecoilPeak`/`TimeToRecoilReset`/`PSRResetDegreesPerSec` are documented as seconds/deg-per-sec by name only, `kovaaks-sce-format.md` Appendix `[Weapon Profile]`) remain **[unresolved]** — not fabricated here.

### 12. LockedFOVMin / LockedFOVMax / LockedFOVScale vs Aimbeast HFOVRangeMin / HFOVRangeMax

**Answer: in KovaaKs `LockedFOVMin`/`LockedFOVMax` are a horizontal-FOV clamp in degrees applied to the final camera FOV (`out1` of the FOV-format converter), gated by `LockFOVRange` and by scenario gate `FUN_14137d6c0`, and only for the horizontal value; this is the direct analogue of Aimbeast's `EffectiveFOV = SelectFloat(FClamp(EffectiveFOV, HFOVRangeMin, HFOVRangeMax), EffectiveFOV, FixedHFOVRange?)` where `EffectiveFOV` is the effective horizontal FOV in degrees [code]. `LockedFOVScale` has no located consumer in KovaaKs **[unresolved]**; in the corpus it is always `Clamped Horizontal`, the plain-clamp mode, so for all observed data the mapping is 1:1: `LockFOVRange -> FixedHFOVRange?`, `LockedFOVMin -> HFOVRangeMin`, `LockedFOVMax -> HFOVRangeMax` [confirmed for the clamp path; mapping name-match inferred].**

KovaaKs native chain (all **[confirmed]** unless noted):

- Fields: `ChallengeProfileNative` writer `KB:FUN_141320d40` copies `LockFOVRange` `0x1ac -> +0x1dc`, `LockedFOVMin` `0x1b0 -> +0x1e0`, `LockedFOVMax` `0x1b4 -> +0x1e4`, `LockedFOVScalar` `0x1b8 -> +0x1e8` (`kovaaks-decompiled.md` lines 90-93, 340-341). Defaults (`kovaaks-decompiled.md` §8.6): `LockFOVRange` false, `LockedFOVMin` 60.0 (`0x42700000`), `LockedFOVMax` 120.0 (`0x42f00000`), `LockedFOVScalar` 7 (`EFovScaleTarget::ClampedHorizontal`; enum values 0..24, 7 = ClampedHorizontal inferred).
- Getter `KB:FUN_14137d1d0(scenario, &outMin, &outMax)` writes `*(scenario+0x1e0)` and `*(scenario+0x1e4)` and returns `*(byte*)(scenario+0x1dc)` (`LockFOVRange`).
- Gate `KB:FUN_14137d6c0(scenario)`: reads `*(char*)(scenario+0x311)` and returns 0 when the value is 1 or >= 3, else 1; 47 callers (generic scenario-validity gate). It does **not** read `+0x1e8` (`LockedFOVScalar`). `scenario+0x311` is a different field whose meaning is **[unresolved]**.
- Config FOV source `KB:FUN_1412d37f0(player, &outFov, &outFormat)`: first queries the game-profile override block (`FUN_141936f00(player+0x2810) -> +0x618 -> +0x5b8`, `FUN_14121ffb0`); on a hit, `player+0x2818 != 0` yields `*outFov = *(float*)(player+0x281c)` and `local_18b != 0` yields `*outFov = local_188`, both returning early (before the clamp). Otherwise the config FOV comes from the game config map `DAT_14532f0d0` via `FUN_1414bbae0` / `FUN_141741480` / `FUN_1414c6b30`. Builds the format FString (`FUN_1414bbae0()+0x178`, `FUN_1412d3620` default preset: `"Overwatch"`, `"16MF9"`, 80.0, 103.0 — the hardcoded fallback, `FUN_1412d3620`). Then, if the global scenario `*(DAT_14532a740+0x1b8)` != 0: builds a 3-char FString from `"ms"` (`DAT_14411d008`) and tests `FUN_14160d330(format, "ms", 1, 0, -1) != -1`; if the format contains `"ms"` AND gate `FUN_14137d6c0(scenario) != 0`, calls `FUN_14137d1d0` and, if `LockFOVRange` != 0, clamps `*outFov` to `[min, max]` (min > x -> min; x > max -> max; else x).
- Format conversion `KB:FUN_1414bbd90(fov, format, vpX, vpY, &out1, &out2)` (callees of `FUN_1412d3f30`): parses wide prefixes h/v/d and ASCII codes `ML/MF/MI/MS`, `LM/IM/FM`, `dML`; defaults `16.0`, `16.0`, `1.0`. For a format containing `"ms"`: `out1 = fov` unchanged (the input is horizontal), `out2 = 2*atan(tan(fov/2)*scale)`. For the default branch: `t = atan(tan(fov/2)*scale)`, `out2 = 2*t`, `out1 = 2*atan(tan(t)*vpX/vpY)` — i.e. the input is treated as vertical and converted to horizontal using the actual viewport aspect `vpX/vpY`.
- Camera path `KB:FUN_1412d3f30(player)`: calls `FUN_1412d37f0(player, &res, &format)`, reads viewport `FUN_141470ea0(&vpX, &vpY)`, calls `FUN_1414bbd90(fov, format, vpX, vpY, &out1, &out2)`, takes `x = out1`. Then if scenario != 0 and `player+0x2818 == 0`: builds `"ms"` FString; finds it in `format`; **if format does NOT contain `"ms"` AND `FUN_14137d6c0(scenario) != 0`**: calls `FUN_14137d1d0`, and if `LockFOVRange` != 0 clamps `x` to `[min, max]` (same rule: if min <= x then x<=max ? x : max; else min). Stores `*(float*)(player+0x2820) = x`, calls camera-component setter `vtable+0x538(x)` (SetFieldOfView), and forwards to `FUN_1412d6640(scenario, format, x, out2)` if `FUN_14303a270(...) != 0`.
- Net effect: the clamped value is **always the horizontal FOV** (`out1`): when the format contains `"ms"`, the raw `ConfigFOV` is clamped directly in `FUN_1412d37f0`; when it does not, the vertical->horizontal converted `out1` is clamped in `FUN_1412d3f30`. The two branches are complementary, so exactly one clamp applies per FOV evaluation, always in horizontal degrees. **[confirmed]** (decompiles `batch4.txt` lines 200-520, `q12_b.txt`, summary from earlier `q12_*.txt`). Clamp rule: result is `min` if `x < min`, `max` if `x > max`, else `x`; `min > max` yields `min` (same as Aimbeast `FClamp` behaviour, `aimbeast-semantics.md` line 46).
- When `LockFOVRange` is false: `FUN_14137d1d0` returns 0, no clamp is applied — the min/max values are inert, even though the `.sce` still carries them. And the "ms" clamp inside `FUN_1412d37f0` is skipped on the override paths: when `player+0x2818 != 0` it sets `*outFov = *(float*)(player+0x281c)` and returns, and when the game-profile override block yields `local_18b != 0` it sets `*outFov = local_188` and returns — both before the clamp code. In `FUN_1412d3f30` the non-"ms" clamp requires `player+0x2818 == 0`; it does not check `local_18b`, and both branches require `FUN_14137d6c0(scenario) != 0`. **[confirmed]**
- `LockedFOVScale` (`+0x1e8`, enum 0..24, default 7 `ClampedHorizontal`): **no consumer found [unresolved]**. It does not matter for the installed scenarios: all 1,914 that have it say `Clamped Horizontal`. It is not read by `FUN_14137d6c0` (reads `+0x311`) nor by `FUN_14137d1d0` (reads `+0x1dc/+0x1e0/+0x1e4`). Searches: `DispFns` co-occurrence scans `need:0x1dc need:0x1e8` (142 functions), `need:0x1e0 need:0x1e8` (964), `need:0x1e4 need:0x1e8` (151), region scan `lo:0x14137c000 hi:0x14137f000` with offsets `0x1e8/0x1e0/0x1e4/0x1dc/0x1b8` (0 hits), and `global:0x14411d008` ("ms" literal) -> only `FUN_1412d6640`, `FUN_1412d3f30`, `FUN_1412d37f0` (all inspected). The only byte reads at `+0x1e8` found were on unrelated structs (e.g. `FUN_14356edc0`). Missing evidence: the function/switch that reads `scenario+0x1e8` (or the enum-to-scaling dispatch) — likely handling the non-ClampedHorizontal scaling curves (`EFovScaleTarget` values like Battlefield/PUBG named in `kovaaks-semantics.md`). For the only corpus value, `Clamped Horizontal`, the observed code path above is the plain horizontal clamp; the other 24 enum values cannot be mapped.
- Reference aspect: no aspect-ratio or resolution key exists in the `.sce` corpus (top-level keys matching fov/aspect/scale are only the FOV keys plus `MapScale`/`Timescale`), and the clamp path contains no aspect constant. The horizontal-conversion branch (`FUN_1414bbd90`) uses the actual viewport `vpX/vpY`, so the lock is a horizontal-degree clamp at the runtime aspect; whether the authored 103/140/160/170 values assume 16:9 cannot be tested from the corpus — aspect correlation is **[unresolved]** (no per-scenario aspect exists to correlate).

Aimbeast side **[code]** (`aimbeast-semantics.md` line 46; `AB_C_Trainer.txt`):

- `EffectiveFOV = SelectFloat(FClamp(EffectiveFOV, HFOVRangeMin, HFOVRangeMax), EffectiveFOV, FixedHFOVRange?)` (`AB_C_Trainer` lines 3627-3639, second copy 4237-4251; exports `EffectiveFOV` line 1091, `FixedHFOVRange?` line 1152, `HFOVRangeMax` line 1295, `HFOVRangeMin` line 1296). When `FixedHFOVRange?` is true the effective horizontal FOV is clamped to `[HFOVRangeMin, HFOVRangeMax]`; when false the range is ignored.
- `EffectiveFOV` is a horizontal FOV in degrees: `HDEG 4:3` computes `DegAtan(DegTan(ConfigFOV/2) * (4/3)) * 2` (lines 3627-3639 region), `HDEG RES` sets `EffectiveFOV = ConfigFOV` directly, and `VDEG` computes `DegAtan(DegTan(ConfigFOV/2) * ViewportX/ViewportY) * 2` (lines 3857-3883) — i.e. vertical inputs are converted to horizontal by the viewport aspect before clamping, exactly the same concept as KovaaKs's `out1`.

Exact relation and lossy/unresolved points:

- Relation: `FixedHFOVRange? = LockFOVRange`; `HFOVRangeMin = LockedFOVMin`; `HFOVRangeMax = LockedFOVMax`; both clamp the horizontal FOV in degrees with the same min/max semantics (min > max -> min). `LockedFOVScale = Clamped Horizontal` selects exactly this mode (the only observed value). **[confirmed for clamp mechanics on both sides; **[inferred]** for the field mapping]**
- Lossy: (1) non-`Clamped Horizontal` `EFovScaleTarget` modes have no Aimbeast equivalent (their behaviour in KovaaKs is **[unresolved]**); (2) KovaaKs's clamp depends on the `"ms"` format-code branch and gate `FUN_14137d6c0` (gate field `scenario+0x311` semantics **[unresolved]**); if the ported scenario relies on formats whose conversion differs (the `FUN_1414bbd90` presets `4ML3`, `16ML9`, `16MF9`, `16MI9`, `16MS9` at `0x1440fada4`), the per-tick FOV after conversion may not match unless the same format conversion is reproduced; (3) KovaaKs skips the lock when `player+0x2818 != 0` (override) — a runtime state with no `.sce` counterpart.
- Corpus (`scripts/openq_corpus.py`, 1885 docs; temp `openq.txt` lines 159-186): keys present in 1757 docs, absent in 128 docs (defaults per §8.6). `LockFOVRange`: True 1339 / False 418. All three other keys always present when the flag key is present (1757 each). `LockedFOVMin`: 103 x1276, 60 x388, 100 x54, 90 x17, 70 x8, 80 x8, 115 x4, 105 x1, 120 x1. `LockedFOVMax`: 120 x503, 140 x420, 103 x283, 170 x176, 160 x172, 125 x67, 130 x35, 179.9 x26 (raw 179.899994), 150 x21, 176 x17, 110 x13, 165 x13, 115 x7, 173 x2, 133.174 x1, 179 x1. `LockedFOVScale`: `'Clamped Horizontal'` x1757 (only value). `min < max` 1488, `min == max` 269. Top `(flag, min, max, scale)` combinations: `(True,103,140)` 401; `(False,60,120)` 347; `(True,103,103)` 258; `(True,103,170)` 176; `(True,103,160)` 160; `(True,103,120)` 76; `(True,103,125)` 67; `(False,100,120)` 53; `(True,103,130)` 34; `(True,103,179.9)` 26; `(True,103,150)` 21; `(True,60,103)` 19; `(True,60,140)` 14; `(True,103,165)` 13; `(True,103,176)` 13; `(True,90,120)` 13; `(True,103,110)` 10; `(True,60,120)` 8; `(True,70,160)` 7; `(False,103,103)` 6. The heavy repetition of min 103 against max 140/160/170/120 indicates 103 is the typical authored horizontal-FOV floor; `(False,60,120)` is the untouched default pair; rows with flag False and non-default values (e.g. `(False,100,120)` 53, `(False,103,103)` 6) are inert data that a converter can drop safely; `min == max` rows (269, e.g. `(True,103,103)` 258) lock the FOV to a single value and map to `FixedHFOVRange? = true` with equal bounds.
