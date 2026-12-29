# KovaaK's `.sce` scenario format

Implementation spec for a Rust reader/writer. Derived read-only from the machine's game install, Steam
workshop cache, the pak listing, and the flow-fix skill notes. Every key count/range/enum below was
measured over the real corpus with `scripts/kov_scen_dump.py` and `scripts/check_kovaaks.py` (413
installed `.sce` + 1470 workshop `.sce` = 1883 files).

Conventions: "uu" = Unreal units (cm). "inst" = installed SaveGames scenarios, "ws" = Steam workshop.
"Confirmed" = verified by another source (flow-fix skill `mechanics.md`); everything else is measured
from the corpus or inferred from key names and marked as such.

---

## 0. TL;DR for the Rust implementation

1. **One all-in-one text format, `.sce`.** 100% of installed and workshop scenarios are a single
   UTF-8-ish text file: a flat `Key=Value` top block, then zero or more repeated profile blocks
   `[Aim Profile]`, `[Bot Profile]`, `[Bot Rotation Profile]`, `[Character Profile]`,
   `[Dodge Profile]`, `[Weapon Profile]`, `[Weapon Ability Profile]`, `[Movement Ability Profile]`,
   `[Melee Ability Profile]`, `[Sprint Ability Profile]` (each a flat `Key=Value` block too), then
   `[Map Data]` holding either a JSON map or a Reflex Arena v8 text map. CRLF.
2. **Values are untyped text.** The key name defines the type and arity: bool
   (`true`/`false`, lowercase only), int/float, `X=<f> Y=<f> Z=<f>` vectors, comma lists
   (Spread 4 floats, `PBSn`/`PSRn` 2 floats), `;`-separated fixed-slot lists where **one slot has no
   `;` at all and the empty value is one empty slot**. Never trim values; names can legitimately
   start/end with spaces. Keep `Name`/`Description` always as strings (a character is literally named `773`).
3. **References are by name inside the same file**, case-insensitive, exact whitespace. Extension
   hints pick the namespace: `AddedBots` entries end in `.bot` (Bot Profile) or `.rot` (Bot Rotation
   Profile); `AbilityProfileNames` entries end in `.abilwep` / `.abilmov` / `.abilmelee` / `.abilsprint`.
4. **`AddedBots` is the per-slot bot list**: `BotMaxLives` and `BotTeams` are parallel arrays with one
   entry per slot; duplicates are allowed. `BotCharacters` is a de-duplicated list of slot characters.
5. **Gameplay parity lives in a small subset** (section 4): `Timelimit`, scoring keys, `ScoreToWin`,
   `Timescale`, `Invincible*`, lives/teams, `AddedBots` + Bot/Dodge/Character/Weapon/Aim profiles, and
   the map's `SpawnPoint`/`SpawnVolume`/`Waypoint`/`Hurt`/`JumpPad`/`Teleporter` objects.
6. **Built-in scenarios are not text files in the pak.** No `.sce` exists in the pak; only
   engine assets (blueprints/data) and the workshop cache. See section 1.3.
7. **Writing `.sce`**: emit plain UTF-8 (no BOM), CRLF, top keys and section keys in the Appendix A
   order (that order is the game's own write order), sections grouped by type in the order of
   section 3.2, `[Map Data]` last, `[nl]` for newlines in `Description`, bools `true`/`false`.

---

## 1. File types and where they live

### 1.1 `.sce` files (all-in-one scenario format)

| Location | Count | Notes |
|---|---|---|
| `C:\Program Files (x86)\Steam\steamapps\common\FPSAimTrainer\FPSAimTrainer\Saved\SaveGames\Scenarios\*.sce` | 413 | Installed/local scenarios. 228 JSON-map, 185 Reflex-map. Also in that folder: 3 `.bin` playback files (`AAAA TrackStop.bin`, `Plaza Palace Easy.bin`, `Plaza Palace Easy.bot 3.bin`) and `Flow Fix guide.md`. |
| `C:\Program Files (x86)\Steam\steamapps\workshop\content\824270\<workshop_id>\<name>.sce` | 1470 (1468 dirs) | Workshop scenarios. 841 JSON-map, 629 Reflex-map. |

A `.sce` is self-contained: the scenario settings, every referenced profile, and the map geometry all
live in one file. There is no `.scn` anywhere.

`.sce` file-level quirks (reader must tolerate, writer must not produce):

| Quirk | Count | Files |
|---|---|---|
| 12-byte binary prefix `e6 ac 5b f5 01 00 00 00` + 4-byte LE length before `Name=`, and a 76-byte footer after the text (section 6, item 6) | 3 inst, 21 ws | inst: `Geometry Dash Lvl 1 - @wa11p1per.sce`, `Multi-directional Tracking.sce`, `VSS GP9 Easy.sce`; ws e.g. `Leapstrafes Control Medium.sce`, `eth 1w4tes Micro.sce`; the only non-UTF-8 files in the corpus |
| UTF-8 BOM | 42 inst, 163 ws | e.g. first key reads `\ufeffName` (strip BOM / non-printable bytes from keys) |
| UTF-16LE BOM | 3 ws | `...\workshop\content\824270\2892012690\360 Tracking OW2.sce`, `VT Miniphase Valorant.sce`, `Strinova ADAD.sce` |
| Binary footer after the JSON map closing `}`: `00` + 76 bytes starting `0e 16 28 4a 04 00 00 00 00 00 00 00 c1 83 2a 9e …` and ending `78 9c 63 60 60 60 00 00 00 04 00 01 98 35 c7 2b` | 2 inst, 8 ws (JSON maps); footer present in all 24 binary-prefixed files (10 JSON + 14 Reflex) | e.g. `Leapstrafes Control Medium.sce`, `eth 1w4tes Micro.sce`; use a streaming `raw_decode` JSON reader and ignore the rest |
| plain ASCII/UTF-8 without BOM | 368 inst, 1283 ws | normal case |

### 1.2 SaveGames profile libraries (same schema as embedded `.sce` sections)

`...\Saved\SaveGames\` holds one-profile-per-file libraries that use the identical flat `Key=Value`
schema as the corresponding embedded `.sce` section (section 3.2), without the `[Section]` header:

| Folder | Files | Extension | Equivalent `.sce` section |
|---|---|---|---|
| `Aim` | 13 | `.aim` | `[Aim Profile]` |
| `Bots` | 155 + 14 | `.bot`, `.rot` | `[Bot Profile]`, `[Bot Rotation Profile]` |
| `Characters` | 156 | `.chr` | `[Character Profile]` |
| `Dodge` | 75 | `.dodge` | `[Dodge Profile]` |
| `Weapons` | 48 | `.wep` | `[Weapon Profile]` |
| `Abilities` | 13 `.abilwep`, 9 `.abilmov`, 4 `.abilmelee`, 1 `.abilsprint`, 1 `.abilrecall` | | `[Weapon/Movement/Melee/Sprint Ability Profile]` |
| `Playbacks` | 1 | `.plbck` | the player's own recordings, such as `stop strafe.plbck` (`kovaaks-decompiled.md` §10.1) |
| `Playlists` | 4 | `.json` | user playlists |
| `Themes` | 149 `.json` + 1 `.exe` | | map themes (replace materials by surface type, confirmed) |

Other files in `Saved\SaveGames\`: `FovSensConfig.json`, `LocalFavoritePlaylists.json`,
`PlaylistInProgress.json`, `PlaylistOrder.json`, `PrimaryUserSettings.json`, `Themes.zip`, `UI.json`,
`weaponsettings.ini`, `Screenshots\`, `Scenarios\`. `.aim/.bot/.dodge/.abilmov` samples start with a
UTF-8 BOM; `.chr/.wep/.rot` samples do not. `.bin` playback files use magic
`5e fa ee 4e 01 00 00 00`. These libraries are the source of the extension hints you see in `.sce`
references (`.bot`, `.rot`, `.abilwep`, …).

### 1.3 Inside the game pak

`C:\Program Files (x86)\Steam\steamapps\common\FPSAimTrainer\FPSAimTrainer\Content\Paks\FPSAimTrainer-WindowsNoEditor.pak`
(6.8 GB, unencrypted; `repak list` works). Findings:

- **No text scenario files in the pak**: no `.sce` files at all.
- Scenario-related `.uasset/.uexp` assets that exist:
  - `Content\Application\Blueprints\FlickChallengeSpawnScript.uasset(.uexp)`
  - `Content\Application\Blueprints\Trainers\BPExperimentsManager`, `BPExperimentsScreenData`, `BPExperimentsTelemetryAdaptor`
  - `Content\Application\Experiments\Experiments`, `KovaakExperimentScenarios`
  - `Content\FirstPersonBP\Blueprints\Scenarios\{CachedWorkshopData, ChallengeProfile, ScenarioTags, Score, ScoringProfile, TopLeaderboardScenarios}`
  - `Content\FirstPersonBP\Blueprints\UI\Challenges\*`, `...\UI\BasicElements\CopyableScenario`
- `...\FPSAimTrainer\cache\SteamScenarioCache_Public.bin` (~33 MB workshop-list cache; per
  `D:\Projects\aimbeast-reverse-engineer\docs\KOVAAKS.md`; `RefreshLocalScenarios` is native C++).
- Per the same notes, play is triggered by `InitializeScenario` / `PlayCurrentScenario {playType}`
  (0 Challenge, 1 FreePlay, 2 Benchmark).

Conclusion: built-in / non-workshop scenario *definitions* are not exposed as text in the pak; they are
compiled into engine data assets (or downloaded into the workshop cache). The origin of the 413
`SaveGames\Scenarios\*.sce` is not confirmed (game editor output, local copies of workshop scenarios
and/or shipped challenge definitions). For the port: treat `SaveGames\Scenarios\*.sce` +
workshop `*.sce` as the definition corpus.

---

## 2. Lexical rules

- **Line-based text, CRLF** (`\r\n`). One file has a stray CR in a value (`Description=30% smaller \r\r\n`
  in `SHIM 1wall6targets TE NeverMiss Level 4.sce`); no lone LF exists outside the binary prefix.
  Normalize CRLF, CR and LF on read; emit `\r\n` on write.
- **Encoding**: plain ASCII/UTF-8; reader must accept UTF-8 BOM (205 files), UTF-16LE with BOM (3
  workshop files), and a 12-byte binary prefix before `Name=` (24 files: 3 inst, 21 ws; section 1.1).
  No UTF-16-without-BOM file exists in the corpus. Writer emits UTF-8 without BOM.
- **Line syntax**: `Key=Value` split at the *first* `=`; or a section header line `[Name]`
  (nothing else on the line). Blank lines ignored. Lines without `=` outside `[Map Data]` are ignored:
  in the 1883-file corpus these are 4199 `// Note: the color channel values are interpreted as 0.0 (0%)
  to 1.0 (100%) …` lines inside `[Character Profile]` blocks and 420 stray `ADSResetsChargetrue` lines
  inside `[Weapon Profile]` blocks (the missing `=` of `ADSResetsCharge=true`).
- **Keys**: printable ASCII, no spaces inside; trim stray control/BOM bytes glued to a key after a BOM
  (`\ufeffName` → `Name`). Keys are written in a fixed order per profile type (the Appendix A order is
  the on-disk order; 95–100% pair-consistency across the corpus, deviations are older files missing or
  adding a key). Parser must not depend on order; writer should follow Appendix A order.
- **Duplicate top-level keys**: 269 of 1,885 files (older versions) repeat both `EndChallengeAfterKills`
  and `EndChallengeAfterDamage` — first right after `Timelimit`, again after `LockedFOVScale` — always
  with identical values in both copies. Collapsing duplicate keys to one is safe
  (`scripts/kov_scen_dump.py` keeps only one copy); writers should emit each key once in canonical order.
- **Two casings of some keys coexist** (never both in the same block):
  - Bot Profile: `LaserRgb` (newer, 2724 blocks) vs `LaserRGB` (older, 1014 blocks); 233 blocks have neither.
  - Aim Profile: `FlickFov`/`FlickFOV`, `MinReCenterTime`/`MinRecenterTime`,
    `MaxReCenterTime`/`MaxRecenterTime`, `ShootFov`/`ShootFOV`.
  Match keys case-insensitively; pick one spelling for writing (`LaserRgb`; the Aim Profile ones are
  listed as written in Appendix A).
- **Values**: everything after the first `=` to end of line, verbatim. No quotes, no escapes; `//` only
  appears on whole-line comments (above), never inside a value. 254 values have trailing spaces and
  78 leading spaces (mostly `Description`, but also `Name` 55, `CharacterProfile` 28, `GameTag`,
  `DodgeProfileNames`, etc.). **Never trim values**: names
  like `" Farmer Close"` and `"Angry Mosquito "` exist and are referenced with the space.
- **Value grammar** (type is determined by key, not by text):
  | Form | Syntax | Example | Used by |
  |---|---|---|---|
  | bool | `true` / `false` only (lowercase; never `True`/`False` in `.sce`) | `InvinciblePlayer=true` | flags |
  | int / float | optional sign, decimal, scientific (`1e-05`); an int field may be written `3.0` and vice versa | `DifficultyTag=3`, `OvershotProtectionTimer=0.25` | numbers |
  | vec3 | `X=<f> Y=<f> Z=<f>` | `EnemyBodyColor=X=1 Y=0 Z=0` style (single spaces, capital XYZ) | colours, offsets, velocities |
  | comma list | `f,f,…` | `SpreadSSA=1.0,1.0,-1.0,5.0` (4 floats), `PSR0=0.5,0.0` (2 floats) | Spread*, PSRn, PBSn |
  | `;` list | fixed slots joined by `;`; **one slot has no `;`**; empty value = one empty slot, but an empty list for the lists of a bot profile; `;;;;;;;` = 8 empty slots | `BotTeams=2;2;1`, `DodgeProfileWeights=1.0`, `AbilityProfileNames=;;;` | list keys (below) |
  | string | free text; `[nl]` inside `Description` is a newline placeholder | `Description=line1[nl]line2` | names, enums, tags |
  | empty | `Key=` = unset/none | `DodgeProfileNames=` | optional keys |
- **How the game reads them** (read in the code of 3.9.16: 0x14119d4a0, 0x1411a03e0, 0x1411a06a0):
  - A setting that is missing gets its default. That comes from the code, and then from the asset `ProfileDefaults` if it has another one (porting-followup.md, C-027).
  - A setting without a value, or with a text that is no number, is 0. "12abc" is 12, and "1,5" is 1. A whole number written as "3.9" is 3.
  - The last one of several lines with the same key counts. Upper and lower case of a key do not matter.
  - `true`, `t`, `yes`, `on` and whole numbers other than 0 switch something on, everything else switches it off.
  - An unknown choice is mostly the first one.
- **`;`-list keys** (the only keys whose value is split on `;`):
  - name lists (elements stay strings, even if numeric-looking): `PlayerCharacters`, `BotCharacters`,
    `AddedBots`, `DodgeProfileNames`, `WeaponProfileNames`,
    `WeaponsProfileNames`, `AimingProfileNames`, `AbilityProfileNames`, `ProfileNames`.
  - numeric lists (elements parsed as numbers, `""` stays `""`): `BotMaxLives`, `BotTeams`,
    `DodgeProfileWeights`, `WeaponProfileWeights`, `ProfileWeights`.
  - ⚠ `PlayerMaxLives` ends in "Lives" but is a **scalar** int. Do not use suffix matching.
  - ⚠ `SearchTags`/`GameTag`/`WeaponHeroTag`/`AuthorsTag` are comma-containing strings, not lists.
  - ⚠ `Name`/`Description`/`PlayerProfile`/`MapName`/`SearchTags`/`ADSScope` are always strings
    (a character profile is literally named `773`; `ADSScope` is usually `No Scope` but 3 files have `50`).
- **Numeric formatting on write**: the game writes floats with up to 6 decimals and integers without a
  decimal point; both are accepted on read for numeric keys.

---

## 3. `.sce` document model

```
Key=Value            ← top block (94 keys observed), until the first [Section]
...
[Aim Profile]
Name=...
...
[Bot Profile]
...
[Map Data]
<JSON object or "reflex map version 8" text to EOF>
```

### 3.1 Top-level block

- Always present, one unnamed block before the first `[`. 94 distinct keys in the corpus (Appendix A,
  "Top-level keys"). All 1883 files contain a core set; some keys only appear from certain
  `GameVersion`s on (`OvershotProtectionTimer` 1097/1883, `LockFOVRange` 1756, `EndChallengeAfterKills`
  1579, `PerformanceMetricType` 901, `IsHeightLocked` 895, `AimTypeTag` 1544, `ScenarioVersion` 1625,
  …). **A missing key means the game default**, not an error; a reader should default and a writer
  should emit the full set of the target `GameVersion` (the 94-key list is the union).
- Constants: `IsChallenge=true` in all 1883 files. `ScenarioVersion=Initial` in all that have it.
- `GameVersion` is a free string with mixed formats across versions (`3.7.7`, `3.7.1`, `2.0.2.0`,
  `3.7.8`, …; 107 distinct). Do not parse it as semver; treat as opaque tag.
- `Description` uses literal `[nl]` for line breaks.
- `MapName` is the source map file name: `.json` ⇔ JSON map, `.map` ⇔ Reflex v8 map, without
  exception (1069/814). The authoritative geometry is the embedded `[Map Data]`; `MapName` is
  metadata (used by the game for map identity/theme lookup). `MapScale` scales the map.
- `MultSqrtDamageEff` (2 files) and `DisableCharacterSkinOverrides` (1 ws file) are rare extras.

### 3.2 Profile sections

Ten section types. Each block is a flat `Key=Value` block with the same lexical rules; **every block is
a named object keyed by its `Name=` first key**. Blocks repeat (e.g. 3 Bot Profiles, 12 Character
Profiles). Like-typed blocks are always contiguous (no interleaving in 1883 files). Observed type order
in the file:

`[Aim Profile]` → `[Bot Profile]` → `[Bot Rotation Profile]` → `[Character Profile]` →
`[Dodge Profile]` → `[Weapon Profile]` → ability profiles → `[Map Data]`

Ability-profile order observed: `Movement Ability Profile` before `Weapon Ability Profile` before
`Melee Ability Profile`, and `Movement` before `Sprint` (no file combines Sprint with Weapon/Melee).
23 distinct run patterns occur, all subsequences of that order. Some types are optional
(58 files have no Aim Profile; 105 have no Dodge Profile; most have no ability sections).

| Section | Blocks inst / ws | Distinct keys | Role (references →) |
|---|---|---|---|
| `[Aim Profile]` | 591 / 2064 | 34 | bot aim model: reaction, flick/track speeds, error, FOV, delays, `AimingStyle` (Original/Simple/Sniper). Referenced by `Bot Profile.AimingProfileNames` and implicitly `Default`. |
| `[Bot Profile]` | 907 / 3064 | 31 | one bot archetype: → Character Profile (`CharacterProfile`), Dodge Profiles (`DodgeProfileNames` × weights), Aim Profiles (`AimingProfileNames`), Weapon Profiles (`WeaponsProfileNames` × `WeaponProfileWeights`), flags (NoAiming, NoDodging, Untargetable, SeeThroughWalls, UseWeapons, UseAbility*…). |
| `[Bot Rotation Profile]` | 111 / 401 | 5 | named ordered rotation: `ProfileNames` × `ProfileWeights` (→ Bot Profiles), `Randomized`, `AllowRepeatEntries`. Referenced by `AddedBots` entries ending `.rot`. |
| `[Character Profile]` | 1252 / 4263 | 151 | hitbox/BB (`MainBB*`, `ProjBB*`), movement physics (MaxSpeed, Acceleration, Gravity, JumpVelocity, AirJumpCount, Quake movement flags…), health/regen, respawn delays, spawn blocking (`BlockedSpawnRadius`, `BlockSpawnFOV`, `BlockSpawnDistance`), → Weapons (`WeaponProfileNames`), → Abilities (`AbilityProfileNames`), colours, model/skin. |
| `[Dodge Profile]` | 758 / 2517 | 74 | bot movement pattern: strafing timers LR/FB/UD, distance limits, jumping/crouching, blocked-movement reaction, waypoint logic, damage/LOS reaction, shot timing, initial directions, playback. |
| `[Weapon Profile]` | 610 / 2130 | 250 | hitscan/projectile weapon: damage, fire timing, spread (`Spread*`), recoil (`PSR*`/`PBS*`/recoil keys), ADS/aim-assist/triggerbot, projectile physics/explosion, visuals/models. |
| `[Weapon Ability Profile]` | 98 / 300 | 30 | charge-based weapon ability; `WeaponProfile` → Weapon Profile, charges/AI gating. |
| `[Movement Ability Profile]` | 52 / 212 | 47 | dash/jump ability: velocity, duration, hurtbox, blocks. |
| `[Melee Ability Profile]` | 65 / 240 | 38 | melee/knockback ability: hurtbox, flat knockback, AI gating. |
| `[Sprint Ability Profile]` | 9 / 15 | 36 | sprint: `SpeedModifier`, per-angle sprint flags, tap-to-sprint. |

### 3.3 `[Map Data]`

Consumes the rest of the file after the header line. Two formats, selected by `MapName` extension and
content (`{` → JSON; `reflex map` → Reflex). Full grammar in section 5.

### 3.4 Reference resolution and slot rules

All references are to profiles in the **same file**. Algorithm:

1. Collect profiles by section type → map `Name → block`. `Name` is always the first key of a block.
2. Resolve a reference: exact match first; then case-insensitive match
   (286 case-insensitive-only resolutions exist: `AddedBots` `Pasu.bot` → profile `pasu`,
   `DOT.bot` → `dot`, `target.bot` → `Target`, `CharacterProfile=Quakerpee` → `quakerpee`,
   `PlayerProfile=Player` → `player`, …). Do **not** trim whitespace after this (names may have
   significant leading/trailing spaces).
3. Namespaces are separate per profile type; the same string can exist in several types.

| Reference site | Target type | Extension hint | Slot semantics |
|---|---|---|---|
| `AddedBots` entry `X.bot` | Bot Profile `X` | `.bot` | one entry = one bot slot; repeats allowed (`target.bot;target.bot`; `Pasu Bot.bot` ×3) |
| `AddedBots` entry `X.rot` | Bot Rotation Profile `X` | `.rot` | one entry = one bot slot driven by the rotation (701 slots in corpus) |
| `BotMaxLives`, `BotTeams` | — | — | parallel to `AddedBots`, same length 1:1 (1883/1883 files) |
| `BotCharacters` | Character Profile names | none | de-duplicated set of the slot characters (confirmed: bot-profile characters then rotation characters) |
| `PlayerCharacters` | Character Profile names | none | 1..5 entries; `PlayerProfile` is one of them |
| `PlayerProfile`, `PlayerTeam` | Character Profile name / team int (1 or 2) | none | the player's character and team |
| `Bot Profile.CharacterProfile` | Character Profile | none | single |
| `Bot Profile.DodgeProfileNames` × `DodgeProfileWeights` | Dodge Profile | none | parallel lists, equal length (in 100% of blocks); single entry has no `;`; `""` + `1.0` when none |
| `Bot Profile.AimingProfileNames` | Aim Profile | none | 8 slots normally (`Default;Default;…`), also single `Default` (older files) |
| `Bot Profile.WeaponsProfileNames` × `WeaponProfileWeights` | Weapon Profile | none | 8 slots (or empty value = none); weights always 8 |
| `Bot Rotation Profile.ProfileNames` × `ProfileWeights` | Bot Profile | none | parallel lists, equal length |
| `Character Profile.WeaponProfileNames` | Weapon Profile | none | usually 8 slots (`BB Gun;;;;;;;`), also 1, 2, 3, 9; empty = none |
| `Character Profile.AbilityProfileNames` | ability profiles | `.abilwep` / `.abilmov` / `.abilmelee` / `.abilsprint` | usually 4 slots (`;;;` = empty slots), also 1–3; extensions: `.abilmelee` 421, `.abilwep` 400, `.abilmov` 297, `.abilsprint` 24 |
| `Weapon Ability Profile.WeaponProfile` | Weapon Profile | none | single |
| `Aim Profile.Name` | — | — | 29 distinct names; `Default` used by most bots |

Dangling references: only 1 in the whole corpus — `Blink.abilmov` in
`FuglaaXYZ Voltaic Easy No Blinks.sce` (no matching `[Movement Ability Profile]`). The game tolerates
it (scenario loads); a port should warn and skip the slot rather than fail.

---

## 4. Gameplay-parity keys

"Name-inferred" means the meaning follows from the key name and observed value distribution; not
runtime-verified because the game was not launched. "Confirmed" items are from
`D:\Projects\flowfix\.agents\skills\kovaaks-scenario-design\references\mechanics.md` (scenario authoring
notes empirically verified in-game). Appendix A has every key with observed values/ranges.

### 4.1 Match / scoring / lifecycle (top-level)

| Area | Keys | Notes |
|---|---|---|
| Duration & end | `Timelimit` (s; 3..200000, 85 distinct), `ScoreToWin` (0 = not used), `EndChallengeAfterKills`, `EndChallengeAfterDamage`, `PlayerMaxLives` (0/1), `BotMaxLives` (per-slot), `TimeRefilledByKill` (s added per kill; confirmed used in kill-based drills) | "lives" 0 = unlimited/off (name-inferred). `ScoreToWin` non-zero is a score target, not a kill limit. |
| Kill/hit scoring | `ScorePerKill`, `ScorePerHit`, `ScorePerDamage`, `ScorePerMidairDirect`, `ScorePerAnyDirect` | all floats; one-shot drills use `ScorePerKill`/`ScorePerHit`; HP-as-score uses `ScorePerKill=0`, `ScorePerDamage=1`, `EnableOverDamage=false` (confirmed) |
| Penalties | `ScoreLossPerDamageTaken`, `ScoreLossPerDeath`, `ScoreLossPerMiss`, `ScoreLossPerReload`, `ScoreLossPerMidairDirected`, `ScoreLossPerAnyDirected` | negative score events (name-inferred); the two `…Directed` are 0 in the whole corpus |
| Multipliers | `ScoreMultAccuracy`, `MultSqrtAcc`, `ScoreMultDamageEfficiency`, `ScoreMultKillEfficiency`, `MultSqrtDamageEff`, `EnableOverDamage`, `OvershotProtectionTimer` | accuracy multiplier ×N or ×sqrt(acc) (name-inferred); `OvershotProtectionTimer` s grace for over-damage (0.25 typical; name-inferred) |
| Time/distance scoring | `ScorePerTime`, `ScorePerDistance`, `MaxDistanceTraveledScore`, `DistanceScoreCondition` (`None` / `LooseAntiMirror` / `LooseMirror`), `DistScoreCondAcceptTime` | distance/movement scoring (name-inferred; conditions unverified) |
| MBS (movement-based scoring) | `MBSEnable`, `MBSTime1..3`, `MBSTime1Mult..3Mult`, `MBSFBInstead` (always `false` in corpus), `MBSRequireEnemyAlive`, `MaxMBSScore` | time-window multipliers while moving; flow-fix notes: MBS is not used for static drills. Exact window/scoring formula unverified. |
| Speed / invincibility / anti-cheat | `Timescale` (0.25..2; 53 distinct), `InvinciblePlayer`, `InvincibleBots`, `BlockCheats` (almost always true), `BlockProjectilePredictors` | `Timescale` = simulation speed multiplier (name-inferred, observed e.g. 0.9, 0.7) |
| HUD / feedback | `BlockHealthbars`, `BlockHitMarkers`, `BlockHitSounds`, `BlockMissSounds`, `BlockFCT`, `ForceParticleEffectsOn` | cosmetic; do not affect simulation |
| FOV lock | `LockFOVRange`, `LockedFOVMin` (60..120; mostly 103 or 60), `LockedFOVMax` (103..179.9), `LockedFOVScale` (always `Clamped Horizontal`) | player camera FOV clamp when `LockFOVRange=true` (name-inferred) |
| Dynamic difficulty | `IsTimeDilationActive`, `TimeDilationType` (always `TargetDilation`), `TimeDilationBaseMultiplier`, `Max/MinTargetSpeedMultiplier`, `IsTargetSizeActive`, `TargetSizeBaseMultiplier`, `Max/MinTargetSizeMultiplier`, `AdjustmentRate`, `AdjustmentInterval`, `PerformanceMetricType` (`Accuracy` / `KillsPerSecond` / `DamageEfficiency`), `PerformanceTarget`, `PerformanceThreshold` | adaptive speed/size adjustment loop driven by the performance metric; **formula unverified** (section 6) |
| Height lock | `IsHeightLocked` | locks vertical aim/movement (confirmed: used in tracking scenarios, e.g. Snake Track) |
| Metadata (no gameplay effect, but for `GameVersion` in old maps, C-093) | `Name`, `Description`, `GameVersion`, `ScenarioVersion`, `GameTag`, `WeaponHeroTag`, `AuthorsTag`, `AimTypeTag` (`Tracking`/`Clicking`/`Target Switching`/`Other`), `AimSubTypeTag` (`Static`/`Dynamic`/`Smoothness`/`Reactivity`/`Both`/`Fast`/`Slow`/`Other`/empty), `AimTypeFlicking`, `AimTypeProjectile`, `AimTypePlayerMovement`, `DifficultyTag` (1..5), `SearchTags`, `MapName`, `MapScale` (map geometry scaling) | `AimType*Tag` etc. are browse tags. `MapScale` affects geometry. |

### 4.2 Aim Profile (`[Aim Profile]`, 34 keys)

Bot aiming controller. Parity-critical: `MinReactionTime`, `MaxReactionTime`, `Min/MaxSelfMovementCorrectionTime`,
`FlickSpeed`, `FlickError`, `FlickFov`, `TrackSpeed`, `TrackError`, `MaxTurnAngleFromPadCenter`
(30..360; usually 75), `OuterAimPenalty`, `MaxError`, `VerticalAimOffset`, `MaxTolerableSpread`,
`MinTolerableSpread`, `TolerableSpreadDist`, `MaxSpreadDistFactor`, `AimingStyle` (`Original` 2056 /
`Simple` 393), `ScanSpeedMultiplier`, `MaxSeekPitch`, `MaxSeekYaw`, `AimingSpeed`,
`MinShootDelay`, `MaxShootDelay`, `MinReCenterTime`/`MinRecenterTime`, `MaxReCenterTime`/`MaxRecenterTime`,
`OptimalAimFOV`, `ShootFov`/`ShootFOV`. Beyond `MaxTurnAngleFromPadCenter` from the middle of its pad, a bot
lifts its hand for `MinReCenterTime` to `MaxReCenterTime`, so this is no limit for its turns. What the others do is read in the code
(porting-followup.md, C-108).

### 4.3 Bot Profile and Bot Rotation Profile

- Bot Profile (31 keys) wiring: `CharacterProfile`, `DodgeProfileNames`/`DodgeProfileWeights`,
  `RandomizeDodgeProfiles`, `RepeatDodgeProfileEntries`, `ResetDodgeProfileEntries`,
  `RestartDodgeProfileTimerOnRespawn`, `DodgeProfileMinChangeTime`/`MaxChangeTime`,
  `AimingProfileNames`, `WeaponsProfileNames`/`WeaponProfileWeights`, `WeaponSwitchTime`, `UseWeapons`,
  `NoAiming`, `NoDodging`, `SeeThroughWalls`, `Untargetable`, `StandStillUntilHurt`, `DisableScoring`,
  `SpawnGroup` (0..8), `ShowLaser`, `LaserAlpha`, `LaserRgb`/`LaserRGB`, `CharacterProfile`,
  ability usage: `AbilityUseTimer`, `UseAbilityFrequency`, `UseAbilityFreqMinTime`/`MaxTime`.
  `NoAiming=true` bots never fire (used by target bots in clicking/tracking; read in the code,
  porting-followup.md, C-056); `NoDodging=true` freezes movement; `Untargetable=true` only keeps
  other bots from choosing the bot as their target (porting-followup.md, C-020); `StandStillUntilHurt`
  keeps the bot from pressing its keys (C-107), and with `SeeThroughWalls` it finds targets behind walls (C-108), both read in the code; `ShowLaser` name-inferred.
- Bot Rotation Profile (5 keys): `Name`, `ProfileNames`, `ProfileWeights`, `Randomized` (bool),
  `AllowRepeatEntries` (bool). Weighted pick / sequential rotation of Bot Profiles for one slot
  (confirmed: a rotation slot cycles through its target profiles, skipping waits).

### 4.4 Character Profile (151 keys)

Parity-critical groups:

| Group | Keys (see Appendix A for all) |
|---|---|
| Hitbox | `MainBBType` (`Spheroid` / `Cylindrical` / `Cuboid`), `MainBBHeight`, `MainBBRadius`, `MainBBHasHead`, `MainBBHeadRadius`, `MainBBHeadOffset`, `MainBBHide`; projectile hitbox: `ProjBBType`, `ProjBBHeight`, `ProjBBRadius`, `ProjBBHasHead`, `ProjBBHeadRadius`, `ProjBBHeadOffset`, `ProjBBHide`; `HeadshotOnly`, `MeshHitDetection` |
| Health/respawn | `MaxHealth`, `MinRespawnDelay`, `MaxRespawnDelay` (1000 s = never respawn, confirmed), `RespawnAnimationDuration`, `RespawnInvulnTime`, `HealthRegenPerSec` (negative = timed target, see below), `HealthRegenDelay`, `HealthRegainedonkill`, `LifeStealPercent`, `AmmoRegainedOnKill`, `BlockSelfDamage`, `BlockTeamDamage`, `InvinciblePlayer`, `InvincibleBots` |
| Spawn rules | `BlockedSpawnRadius` (uu; radius kept clear of other bodies at spawn), `BlockSpawnFOV`, `BlockSpawnDistance`, `InvertBlockedSpawn`, `SpawnOffsetMin`, `SpawnOffsetMax`, `SpawnXOffset`, `SpawnYOffset`, `VerticalSpawnOffset`, `RespawnInvulnTime`, `Min/MaxRespawnDelay` |
| Movement physics | `MaxSpeed`, `MaxCrouchSpeed`, `Acceleration`, `AirAcceleration`, `Friction`, `BrakingFrictionFactor`, `BrakingDeceleration`, `Gravity`, `AirControl`, `MaxAirSpeed`, `StopSpeed`, `StopSpeedThreshold`, `TerminalVelocity`, `DragCoefficient`, `ContinuousGroundFriction`, `ContinuousAirFriction`, `ScaledGroundAcceleration`, `ScaledAirAcceleration`, `ClampVelocityToInputSpeed`, `JumpVelocity`, `JumpVelocityMin`/`Max`, `EnableQuakeMovement`, `EnableQuakeJump`, `JumpSkipsFriction`, `KtJump`, `AirJumpCount`, `AirJumpVelocity`, `AirJumpExtraControl`, `CanJumpFromCrouch`, `CanCrouch`, `CanCrouchInAir`, `CanPogoJump`, `CrouchHeightModifier`, `CrouchAnimationSpeed`, `CrouchingAcceleration`, `CrouchInAirRaisesFeet`, `StepUpHeight`, `AerialFriction`, `AerialVerticalTurningFriction`, `AerialVerticalBreakingFriction`, `UseAerialVerticalFriction`, `StrafeSpeedMult`, `BackSpeedMult`, `ForwardSpeedBias`, `DashSpeed`, `BounceOffWalls`, `MovementType` (always `Base`), `MovementPhysicsEnabled`, `MovementPhysicsTickInterval`, `AllowBufferedJumps`, `JumpSpeedPenaltyDuration`/`Percent` |
| Crouch/lean/camera | `LeanAngle`, `LeanDisplacement`, `CameraOffset`, `ThirdPersonCamera`, `TPSArmLength`, `TPSOffset`, `ViewBob*`, `HideWeapon` |
| Flight | `IsFlyer`, `FlightObeysPitch`, `FlightVelocityUp`/`Down`, `FlightAccelUp`/`Down`, `IsFlyUpOnJumpAndCrouch`, `HasJetpack`, `Jetpack*` |
| Combat modifiers | `DamageKnockbackFactor`, `BlockAbilityOnStartDuration`, `AbilityGlobalCooldown`, `PlaybackOnSpawn` |
| Colours | `EnemyBodyColor`, `EnemyHeadColor`, `TeamBodyColor`, `TeamHeadColor` (vec3), `EnemyBodyColorOnHit`/`OnLookAt`, `EnemyHeadColorOnHit`/`OnLookAt` (always `X=1 Y=1 Z=1`), `*GlowUp*` (see section 6 — junk floats) |
| Model | `CharacterModel` (`None` 5037, `Ecto`, `Endo`, `Pill`, `Meso`, `Stylized Shape`, `Pigeon`, `Ghost`, `Pumpkin`), `CharacterSkin` (always `Default`), `DisableCharacterSkinOverrides` (top-level, 1 ws file) |
| Wiring | `Name`, `WeaponProfileNames` (→ Weapon Profiles), `AbilityProfileNames` (→ ability profiles), `PlaybackOptions.*` (9 keys: `PlaybackMode=Input`, `OverrideRotation`, `OverrideAbilities`, `OverrideWeapons`, `OverrideMovement`, `OverrideDodgeTime`, `LoopUponCompletion`, `BreakToInputMode`), `DisableCharacterCollision` |

Health-regeneration-as-scoring mechanics (confirmed): a timed target uses `MaxHealth=H` and
`HealthRegenPerSec=-H/L`; a "poke/dwell" drill uses `HealthRegenPerSec=100`. HP-as-score uses
`ScorePerKill=0`, `ScorePerDamage=1`, `EnableOverDamage=false`. `EnemyBodyColor` is the target colour
(flow-fix notes).

### 4.5 Dodge Profile (74 keys)

The bot's movement pattern. Confirmed effects: `DodgeProfileNames`/`DodgeProfileWeights` selection,
`MinProfileChangeTime`/`MaxProfileChangeTime` (how long a dodge profile stays active),
`BlockedMovementPercent` (wall-bounce/blocked-movement reaction), `MaxTurnAngleFromPadCenter` (Aim
Profile). Key families (all in Appendix A):

- Strafe timing: `MinLRTimeChange`/`MaxLRTimeChange` (left-right hold), `MinFBTimeChange`/`MaxFBTimeChange`
  (forward-back), `ToggleLeftRight`, `ToggleForwardBack`, `ToggleUpDownMinTime`/`Max`, `UpDownSwapPauseMin/MaxTime`,
  `StrafeSwapMinPause`/`MaxPause`, `LeftStrafeTimeMult`, `RightStrafeTimeMult`, `ForwardTimeMult`, `BackTimeMult`.
- Distance: `MinTargetDistance`, `MaxTargetDistance`.
- Jump/crouch: `JumpFrequency`, `MinJumpTime`/`MaxJumpTime`, `CrouchInAirFrequency`, `CrouchOnGroundFrequency`,
  `MinCrouchTime`/`MaxCrouchTime`, `AlterateJumpCrouchInput`.
- Blocked collision: `BlockedMovementPercent`, `BlockedMovementReactionMin`/`Max`, `CounterStrafeOnCollision`.
- Waypoints: `WaypointLogic` (`Ignore` 3030, `FollowAimAtWaypoint` 48, `FollowUntilCombat` 27,
  `FollowAimAtTarget` 9), `WaypointTurnRate`.
- Shooting: `MinTimeBeforeShot`, `MaxTimeBeforeShot`, `IgnoreShotChance`, `DelayBeforeShot`.
- Damage/LOS reaction: `DamageReactionChangesDirection`, `DamageReactionChanceToIgnore`,
  `DamageReactionMinimumDelay`/`MaximumDelay`, `DamageReactionCooldown`, `DamageReactionThreshold`,
  `DamageReactionResetTimer`, `DamageReactionChangesFB`, `DamageReactionTriggersProfileChange`;
  `LOSReactType` (`None` / `ReturnToSpawn` / `HaltMovement`), `LOSReactInitMin`/`Max`, `LOSReactChanceIgnore`,
  `LOSReactCooldownTime`, `LOSReactDurationMin`/`Max`, `LOSReactKillBot`, `LOSReactKillBotTimerMin`/`Max`.
- Initial state / reset: `InitialForwardMovementState` (`Forward` / `Random` / `Back`),
  `InitialRightMovementState` (`Right` / `Random` / `Left`),
  `InitialLeftRightStrafeResetBehavior` / `InitialForwardBackStrafeResetBehavior`
  (`InitialSpawn` / `EverySpawn` / `SwapDodgeProfile`).
- Misc: `MinProfileChangeTime`/`MaxProfileChangeTime`, `CooldownTime`,
  `TargetStrafeOverride` (`Ignore` / `Mimic` / `Oppose` / `TargetShootingSoon`), `TargetStrafeMinDelay`/`MaxDelay`.
- Playback: `PlaybackOptions.*` (`PlaybackMode=Input`, `OverrideRotation`, `OverrideAbilities`,
  `OverrideWeapons`, `OverrideMovement`, `OverrideDodgeTime`, `LoopUponCompletion`, `BreakToInputMode`),
  `PlaybackProfile` (name of a recording in the `.bin` next to the scenario, `""` when none; e.g. `stop strafe`).
  What they do is in `kovaaks-decompiled.md` §10.

### 4.6 Weapon Profile (250 keys)

The largest block. Families:

- Core: `Name`, `Type` (`Hitscan` 2547 / `Projectile` 193), `Category` (`FullyAuto` / `SemiAuto` /
  `SemiAutoNoPrehold` / `Charge`), `ShotsPerClick`, `DamagePerShot`, `TimeBetweenShots`,
  `DelayBeforeShot`, `DelayAfterShooting`, `KnockbackFactor`, `KnockbackFactorAir`, `AmmoPerShot`,
  `MagazineMax`, `ReloadTimeFromEmpty`/`Partial`, `UseIncReload`/`IncReload*`, `ReloadBeforeRecovery`,
  `AmmoReloadedOnKill`, `CancelReloadOnKill`, `QuickSwitchTime`, `ShootSoundCooldown`, `HitSoundCooldown`.
- Hitscan: `MaxHitscanRange`, `HitscanRadius`, `HitscanVisualRadius`, `HitscanVisualOffset`,
  `BeamTracksCrosshair`, `HitscanVisualEffect` (`None`/`Tracer`/`Beam`), `HitscanGraphicOriginAtWeapon`.
- Projectile: `MuzzleVelocityMin`/`Max` (vec3), `ChargeStartVelocity` (vec3), `InheritOwnerVelocity`,
  `OriginOffset` (vec3), `MaxTravelTime`, `GravityScale`, `ProjectileAcceleration`, `AccelIncludeVertical`,
  `ProjectileEnemyHitRadius` (only the look; a projectile is always a ball of 1 cm), `ProjectileWorldHitRadius` and
  `BounceOffWorld` (both do nothing), `BlockedByWorld` (of its explosion),
  `BounceFactor`, `BounceCount`, `HomingProjectileAcceleration`, `ProjectileGraphic`
  (`Ball`/`Rocket`/`Orb`/`Plasma`), `ProjectileVisualOffset`, `VisualLifetime`, `ProjectileTrail`,
  `ProjectileGraphicOriginAtWeapon`, `DelayAfterSpawn`.
- Explosions: `Explosive`, `Radius`, `DamageAtCenter`, `DamageAtEdge`, `SelfDamageMultiplier`,
  `ExplodesOnContactWithEnemy`/`World`, `DelayAfterEnemyContact`/`WorldContact`, `ExplodesOnNextAttack`,
  `ClearAttackersOnSelfDmg`, `WallParticleEffect`, `HitParticleEffect`.
- Damage falloff/charge/burst: `DamageFalloffStartDistance`/`StopDistance`, `DamageAtMaxRange`,
  `HeadshotCapable`, `HeadshotMultiplier`, `ChargeStartDamage`, `ChargeTimeToAutoRelease`,
  `ChargeTimeToCap`, `BaseChargeRecoilFactor`, `IsChargeWeapon`, `DelayBeforePassiveCharge`,
  `PassiveCharging`, `ADSResetsCharge`, `ChargeMoveSpeedModifier`, `BurstShotCount`, `TimeBetweenBursts`,
  `IsBurstWeapon`, `BurstFullyAuto` (a missing one counts as true, C-107), `FullyAutomatic`.
- Spread: `SpreadSSA`, `SpreadSSH`, `SpreadSCA`, `SpreadSCH`, `SpreadMSA`, `SpreadMSH`, `SpreadMCA`,
  `SpreadMCH` (four numbers each: more with each shot, less in each second, the least and the most; the letters are
  `S` standing still or `M` moving, `S` upright or `C` crouching, `A` with the sights or `H` from the hip; read in the code, porting-followup.md, C-109),
  `SpreadStationaryVelocity`, `SpreadDecayDelay`, `CircularSpread`, `UsePerBulletSpread`,
  `MaxTolerableSpread`-family lives in Aim Profile.
- Recoil: `MaxRecoilUp`, `MinRecoilUp`, `MaxRecoilHoriz`, `MinRecoilHoriz`, `FirstShotRecoilMult`,
  `RecoilAutoReset`, `TimeToRecoilPeak`, `TimeToRecoilReset`, `UsePerShotRecoil`, `PSRManualNegation`,
  `PSRAutoReset`, `RecoilNegatable`, `RecoilCrouchScale`, `RecoilADSScale`, `PSRCrouchScale`,
  `PSRADSScale`, pattern tables `PSR0..PSR29` (2-float comma pairs; present in 10–13 blocks each) and
  `PBS0..PBS15` (`PBS0` in 2501 blocks, `PBS1..9` in 45–52, `PBS10..15` inst-only 3 blocks each).
- ADS/aim-assist/triggerbot: `CanAimDownSight`, `ADSZoomSensFactor`, `ADSZoomFactor`, `ADSMoveFactor`,
  `ADSStartDelay`, `ADSZoomDelay`, `ADSZoomInDuration`, `ADSZoomOutDuration`, `ADSBlocksShooting`,
  `ShootingBlocksADS`, `ADSScope` (`No Scope` / `50` / `SC_50`), `ADSFOVOverride`, `ADSFOVScale`
  (`Overwatch` / `Quake/Source` / `Valorant` / `Clamped Horizontal` / `Quake Champions` /
  `Horizontal (16:9)` / `Vertical (1:1)` / `Horizontal (4:3)` / `Apex Legends` / `Fortnite Legacy` / `Custom`),
  `ADSFOVScaleString`, `ADSAllowUserOverrideFOV`, `ADSCustomFOVAspectX`/`Y`, `ADSCustomFOVScale`,
  `ADSCameraOffsetX`/`Y`/`Z`, `ForceFirstPersonInADS`, `ZoomBlockedInAir`, `ZoomFOV` (older field),
  `AAMode` (0/1/2), `AAPreferClosestPlayer`, `AAAlpha`, `AAMaxSpeed`, `AADeadZone`, `AAFOV`,
  `AANeedsLOS`, `TrackHorizontal`, `TrackVertical`, `AABlocksMouse`, `AAOffTimer`, `AABackOnTimer`,
  `TriggerBotEnabled`, `TriggerBotDelay`, `TriggerBotFOV`, `StickyLock`, `HeadLock`, `VerticalOffset`,
  `DisableLockOnKill`, `AccelSpeedModifier`, `MaxSpeedModifier`.
- Status effects: `StunDuration`, `TaggingDuration`, `TaggingMaxFactor`, `TaggingHitFactor`,
  `MinimumDecelVelocity`.
- Misc/system: `AlsoShoot`, `ADSShoot`, `Pierces`, `FlatKnockbackHorizontal`/`Vertical`/`Min`,
  `CooldownType` (always `InfiniteUse`), `CooldownTimer`, `MaxCharges`, `DecalType` (0/1), `DecalSize`,
  `ShootSound`, `ClearAttackersOnSelfDmg`, `AimPunch*`.
- Visuals: `WeaponModel` (`Heavy Surge Rifle` 2054, `KovaaKs Rifle` 281, `Blank`, `Spider`, `Machine Pistol`,
  `Law Bringer`, `Asp`, `Outlaws AR`, `Heal Rifle`), `WeaponAnimation` (`Primary`/`None`/`Charging`),
  `WeaponSkin`, `3rdPersonWeaponModel` (`Pistol`/`None`/`M4`/`AK47`/`SMG`/`Six Shooter`),
  `3rdPersonWeaponSkin`, particle keys (`MuzzleFlash*`, `WallImpact*`, `BodyImpact*`,
  `ProjectileTrail*`, `HitscanTrace*`).

Gameplay parity for weapons: `Type`, `Category`, `ShotsPerClick`, `DamagePerShot`, `TimeBetweenShots`,
`DelayBeforeShot`, `MaxHitscanRange`, `HitscanRadius`, `MuzzleVelocity*`, `GravityScale`,
`ProjectileEnemyHitRadius`, `ProjectileWorldHitRadius`, `Explosive` + radius/damage, `Spread*`,
recoil keys, `HeadshotCapable`/`HeadshotMultiplier`, `AmmoPerShot`, `KnockbackFactor*`, `StunDuration`,
`Tagging*`, `Charge*`. (Confirmed example values: flow-fix notes use `DamagePerShot=1.0` with
`TimeBetweenShots=0.01` for tracking weapons and `DamagePerShot=0.02001` for a sticky-lock target
switching weapon.)

### 4.7 Ability profiles

- **Weapon Ability Profile** (30 keys): `Name`, `WeaponProfile` (→ Weapon Profile), `MaxCharges`,
  `ChargeTimer`, `ChargesRefundedOnKill`, `ChargesOnSpawn`, `DelayAfterUse`, `FullyAuto`,
  `BlockAttackTimer`, `AbilityBlockedWhenAttacking`, `AmmoPerShot`, `AIUseInCombat`/`OutOfCombat`/
  `OnGround`/`InAir`, `AIReuseTimer`, `AIMinSelfHealth`/`MaxSelfHealth`, `AIMinTargHealth`/`MaxTargHealth`,
  `AIMinTargDist`/`MaxTargDist`, `AIMaxTargDist`, `AIMaxTargFOV`, `AIDamageReaction*` (7 keys).
- **Movement Ability Profile** (47 keys): `AbilityDuration`, `LockDirectionForDuration`,
  `NegateGravityForDuration`, `MainVelocity`, `MainVelocityCanGoVertical`,
  `MainVelocitySetToMovementKeys`, `UpVelocity`, `EndVelocityFactor`, `Hurtbox`, `HurtboxRadius`,
  `HurtboxDamage`, `HurtboxGroundKnockbackFactor`, `HurtboxAirKnockbackFactor`, `AbilityBlocksTurning`,
  `AbilityBlocksMovement`, `AbilityBlocksAttack`, `AttackCancelsAbility`, `AbilityReloadsWeapon`,
  `HealthRestore`, `CancelDashOnGreaterThan45Collisions`, `CancelDashVelocityFactor`, plus common
  charges/AI keys.
- **Melee Ability Profile** (38 keys): `AbilityDuration`, `HurtboxRadius`, `HurtboxDamage`,
  `HurtboxGroundKnockbackFactor`, `HurtboxAirKnockbackFactor`, `FullyAuto`, `BlockAttackTimer`,
  `AbilityBlockedWhenAttacking`, `AmmoPerShot`, `FlatKnockbackHorizontal`, `FlatKnockbackVertical`,
  `FlatKnockbackHorizontalMin`, `FlatKnockbackVerticalMin`, plus common charges/AI keys.
  Confirmed: knocker bots in Pasu-style scenarios use a melee ability with
  `FlatKnockbackHorizontal=760` / `FlatKnockbackVertical=±40`, `HurtboxRadius=4000`,
  `AIMaxTargDist=80000`, `AIReuseTimer=0.05`, `ChargesOnSpawn=1`.
- **Sprint Ability Profile** (36 keys): `BlockAttackWhileSprinting`, `AbilityBlockedWhenAttacking`,
  `SpeedModifier`, `45DegreeSprint`, `90DegreeSprint`, `135DegreeSprint`, `180DegreeSprint`,
  `TapToSprint`, `Block45DegreesWhenSprinting`, plus common charges/AI keys.

Common AI gating keys for all ability types: `AIUseInCombat`, `AIUseOutOfCombat`, `AIUseOnGround`,
`AIUseInAir`, `AIReuseTimer`, `AIMinSelfHealth`, `AIMaxSelfHealth`, `AIMinTargHealth`,
`AIMaxTargHealth`, `AIMinTargDist`, `AIMaxTargDist`, `AIMaxTargFOV`, `AIDamageReaction`,
`AIDamageReactionIgnoreChance`, `AIDamageReactionMinDelay`, `AIDamageReactionMaxDelay`,
`AIDamageReactionCooldown`, `AIDamageReactionThreshold`, `AIDamageReactionResetTimer`.
Name-inferred; only the melee-knocker case is confirmed.

### 4.8 Map objects for spawn rules and bot movement (JSON maps)

| Object | Properties | Gameplay effect |
|---|---|---|
| `SpawnPoint` | `Name`, `TeamMask`, `Path`, `LoopingPath`, `PermittedCharacterProfiles`, `Weight` | spawn location for player/bots; confirmed: `PermittedCharacterProfiles` = a character profile name (`""` = any); `Path` = waypoint route (e.g. `T0,B180` or comma-separated waypoint names); `Weight` selection weight |
| `SpawnVolume` | same six keys | box volume spawn area; confirmed: from `location`, a corner, `scale × 100` uu along each axis (C-018 in `porting-followup.md`), rotation turns bots, `PermittedCharacterProfiles` filters which characters may spawn inside, `Path` optional |
| `Waypoint` | `Name`, `BotPauseTimeMin`, `BotPauseTimeMax` | named path node for `Path` / waypoint logic; bots pause there for a random time between both, and not at all if the least is 0 or the most is smaller (read in the code, 0x1410316f0) |
| `Hurt` | `Kill`, `Damage`, `Cooldown` | damage/kill zone (lava etc.); read in the code, see C-041 in `porting-followup.md` |
| `JumpPad` | `Target` | throws the character so that it is at the waypoint when it is highest; read in the code |
| `Teleporter` | `Target`, `TeleportDelay` | teleports to the waypoint after the delay, higher by the height of the body; read in the code |
| `Water` | decoration (newer workshop maps), but bots cannot see into it | looks of bots, from outside |
| `TextLabel` | decoration only (newer workshop maps) | none |
| `SmileyPoint`, `SmilePoint`, `Eye` | none | older decoration/behaviour markers |

Nobody sees `Hurt`, `JumpPad` and `Teleporter`. Their box is 100 uu times the scale and begins at `location`. In maps
with a version before `1.0.0`, `location` is the middle of the box: the game's loader (`0x1412b7300`) moves these
three objects by half a box. It changes no other object.

`TeamMask` has a bit for each team, of which team 1 is the lowest. A character appears only at points with the bit of
its team, and one of team 0 at any [read in the code of 3.9.10, `FUN_1412bfe00`]. So a point with 0 is only for team 0.
Each installed point has a `TeamMask`. A missing one is 0, and a missing `Weight` 1 (table `MapCreator/KovaaKMapCreatorGameObjectTable` of the game).
The `Path` grammar is partially inferred (values `T0,B180`, waypoint name lists). `LoopingPath=true` in 202 of 61549 SpawnPoints; `TeamMask` values 2 (59861), 1 (1633),
0 (39), 63 (12), 4 (4).

---

## 5. Map formats (`[Map Data]`)

### 5.1 JSON map (`MapName=*.json`; 1069 files: 919 version `1.0.0`, 150 version `0.0.7`)

Top-level JSON object; keys written alphabetically (`materialSets`, `objects`, `version`):

```json
{
 "materialSets": [ { "wall": {...}, "ground": {...}, "ceiling": {...}, "ramp": {...} }, … ],
 "objects": [ {…}, … ],
 "version": "1.0.0"
}
```

- **`materialSets`**: array of 2 sets, or 3 sets where the 3rd is the unused placeholder
  `{"wall":{"material":"None","pack":"None"},"ground":{…},"ceiling":{…},"ramp":{…}}`
  (in 230 maps length is 2, in 839 length is 3). Each surface entry is
  `{"material": "<name>", "pack": "<name>", "properties": [ {"name": "Tint"|"Scale"|"Roughness"|"Metallic"|"FullBright", "value": …} ×5 ]}`
  (all 5 properties always present; 8552 surface entries). Object `materialSets` may reference
  **group 0 or 1 only** (group 0: 110023 refs, group 1: 20028 refs; confirmed: only 2 material groups +
  None are valid, more is a crash risk in-game). Themes replace materials by surface type.
- **`objects`**: 95213 objects total (gameObject 66109, brush 28237, prop 867). Common keys:
  `type`, `name`, `location` (string `"x, y, z"`, 6 decimals), `rotation` (string `"x, y, z"`),
  `scale` (string `"x, y, z"`), optional `group` (int; 17893 objects). Key order is alphabetical
  (`group, location, [materialSets, mesh,] name, [procedural,] [properties,] rotation, scale, type`).
- **`brush`**: adds `mesh` (37 values: `Cube` 21671, `Cylinder` 1064, `DoubleRamp` 841, `Tube` 656,
  `Ramp` 625, `WedgeC` 444, `Concave` 438, `RampConcave` 340, `CornerB` 290, `Cone` 212,
  `RampConvex` 204, `WideCapsule` 185, `TruncatedPyramid` 173, `Torus` 117, `Sphere` 104, `StairsB` 101,
  `QuadPyramid` 92, `Pipe` 84, `Trim` 84, `StairsConvex` 84, `HalfDiagonalRamp` 65, `WedgeB` 64,
  `Dome` 58, `Trim90Out` 36, `Pipe180` 35, `HalfRamp` 33, `Hemisphere` 22, `Pipe90` 19, `Trim90In` 18,
  `WedgeA` 15, `StairsSpiral` 14, `CornerA` 12, `QuarterHemisphere` 10, `NarrowCapsule` 8, `WedgeE` 8,
  `TriPyramid` 6, `StairsA` 5), optional `materialSets` (list of `{"group": int, "surface":
  "wall"|"ground"|"ceiling"|"ramp"}`, always those 2 keys; 130051 entries), optional `procedural`
  (custom mesh, 15739 items): list of `{"indices": [int, …], "vertices": [{"location": …, "normal": …}
  or {"location", "normal", "tangent", "uv0"}]}` — vertices have either 2 keys (40278) or 4 keys
  (583826; `tangent` and `uv0` present in newer data). **Brush `name` is the collision/role class**:
  `Default` (solid), `Clip` (blocks player only), `DefaultNoCollision` (visual only),
  `FullClip`, `WeaponClip` (blocks shots only). Units: brush `location` is the min corner; `scale` 1 ×
  cube = 100 uu per unit (confirmed); top-level `MapScale` scales the whole map.
- **`gameObject`** (11 names) with `properties: [{"name": str, "value": str|int|float|bool}]`:
  `SpawnPoint` (61549; `Name` str, `TeamMask` int, `Path` str, `LoopingPath` bool,
  `PermittedCharacterProfiles` str, `Weight` float [missing in ~1591 older objects]), `SpawnVolume`
  (2107; same), `Waypoint` (1963; `Name`, `BotPauseTimeMin` float, `BotPauseTimeMax` float),
  `Teleporter` (297; `Target` str, `TeleportDelay` float), `Hurt` (92; `Kill` bool, `Damage` float,
  `Cooldown` float), `JumpPad` (86; `Target` str), `Water` (5; `BaseColor`, `DepthFadeColor`,
  `HighlightColor1`, `HighlightColor2`, `RippleShadowColor`, `RippleHighlightColor`, `MurkColor` str,
  `WaveSpeed`, `WaveHeight` float), `SmileyPoint` (4), `SmilePoint` (3), `Eye` (2), `TextLabel` (1;
  `Text` str, `TextColor` str, `FontSize` float). Colours in properties are strings (format not
  validated; e.g. `TextColor`).
- **`prop`** (60 model names; `name` = model, optional `properties` with `EnableCollision` bool):
  `Window`, `CookieFloorSquaredTiles`, `Column`, `OutlawsWoodStrut`, `Tree`, `BambooStrut`,
  `TimmyArrow`, `RopeKnot`, `OutlawsRailingsA`, `OutlawsOpenPathway`, `Banner`, `BannerB`, `Crate`,
  `MetalRoofing`, `Barrel`, `OutlawsSolarPanels`, `TimmyCrate`, `Fence`, `Signage`, `OutlawsWallTrim`,
  `Ledge`, `HellSingleDoorFrame`, `Container`, `TimmyContainer`, `FrostingSnowman`, `OutlawsLongWindow`,
  `TimmyButton`, `Arch`, `CookiePathCross`, `TimmyConsole`, `Doorway`, `TimmyBanner`,
  `OutlawsWoodenDoorB`, `OutlawsPost`, `OutlawsShip`, `McCoy`, `AnimeTilesStraight`,
  `AnimeWoodenPlank`, `IronCrate`, `TallTree`, `StraightBagBarrier`, `PixelWoodenStrut`, `StopSign`,
  `IronBanner`, `IronCrateLarge`, `OutlawsLogo`, `OutlawsBanner`, `CookieFloorGingerbread`,
  `JumpPad`, `Teleporter`, `Sandstorm`, `TimmyPortrait`, `LandscapeB`, `RockG`, `RockB`, `RockD`,
  `CurvedBagBarrier`, `SandBagB`, `SandBagA`, `SandBagC`. Some props are purely decorative; only
  `EnableCollision=true` ones block.
- **Trailer**: 10 JSON-map files (2 inst, 8 ws) have 77 bytes after the closing `}`: a `00` byte plus a
  fixed 76-byte footer (`0e 16 28 4a 04 00 00 00 00 00 00 00 c1 83 2a 9e … 78 9c 63 60 60 60 00 00 00
  04 00 01 98 35 c7 2b`). All 10 are among the 24 binary-prefixed files; the same footer follows the 14
  binary-prefixed Reflex maps. Reader: parse the first JSON value and ignore trailing bytes; record a
  warning. Writer: no prefix, no footer.

### 5.2 Reflex Arena text map (`MapName=*.map`; 814 files, all `reflex map version 8`)

Tab-indented structured text to EOF. Observed grammar:

```
reflex map version 8
global
	entity
		type WorldSpawn
		String32 targetGameOverCamera end
		UInt8 playersMin 1
		UInt8 playersMax 16
		Float sky.timeOfDay …            ← optional sky/fog/mode properties (see below)
	brush
		vertices
			-576.000000 0.000000 256.000000
			… 8 lines "x y z" (6 decimals)
		faces
			0.000000 0.000000 1.000000 1.000000 0.000000 0 1 2 3 0x00000000
			… one line per face
	entity
		type PlayerSpawn
		Vector3 position 123.000000 456.000000 789.000000
		Vector3 angles 0.000000 90.000000 0.000000
		Bool8 teamA 0
```

- Header is always `reflex map version 8` (814/814). Everything after is a flat sequence under
  `global`: `entity` blocks and `brush` blocks, tab indentation 1 level, properties 2 levels, lines
  inside `vertices`/`faces` 3 levels. Reader can key on the 1-level tokens `entity` / `brush` and the
  2-level lines `vertices` / `faces`; the entity property lines are `<Type> <name> <value…>`
  (`String32 name end` is terminated by the literal token `end`).
- **Brushes**: 8 vertices in 24866 brushes, 6 in 2137, 7 in 37 (convex polyhedra; arbitrary counts
  possible). Faces: lines starting with a normal `nx ny nz` then two floats (`1.000000 0.000000`) then
  `k` vertex indices then a hex flag `0x00000000` — 10 tokens most common (94154), also 11 (58732,
  the extra token probably a material/colour), 9 (2598), rarely 12/other. The hex flag is always
  `0x00000000` in the corpus. Collision = brush set; visual = faces.
- **Entities** (total across 814 maps): `PlayerSpawn` 447824, `WorldSpawn` 819, `CameraPath` 795,
  `Target` 590, `Effect` 410. A few maps contain stray `//` comment tokens (`//entity //leftside`,
  `entity //center`); ignore property lines that are not `<Type> <name> <value…>`.
  - `WorldSpawn`: `String32 targetGameOverCamera end` (764 of 819), `UInt8 playersMin` / `playersMax`
    (753), optional sky/fog/mode keys (`Float sky.*` e.g. `sky.timeOfDay` 64, `ColourXRGB32 sky.*`,
    `Bool8 sky.sunEnabled`, `Bool8 modeFFA` 50, `mode1v1` 12), `String256 title` (21), `String256
    ownerString` (19).
  - `PlayerSpawn`: `Vector3 position` (447813), `Vector3 angles` (387456), team/mode bools
    (`Bool8 teamA` 389862 / `Bool8 TeamA` 53606 — **two casings**, `Bool8 teamB` 4332 / `TeamB` 24,
    `Bool8 modeCTF/modeFFA/modeTDM/mode1v1/modeRace/mode2v2` 249018 each), optional `Bool8
    initialSpawn` (4019), `String32 path` (242), `Bool8 loopingPath` (210). In `.sce` use these are the
    player/bot spawn points (a body appears above it by its `MainBBHeight`, see C-018 in
    `docs/porting-followup.md`; maps are authored for Reflex duel modes).
  - `Target`: `Vector3 position` (590), `Vector3 angles` (579), `String32 name` (550 of 590, `end` in 352). KovaaK's makes
    waypoints of them, whose names the `path` of a `PlayerSpawn` lists (C-093 in `docs/porting-followup.md`).
  - `CameraPath`: `UInt8 posLerp` / `angleLerp` (795 each), optional `UInt32 entityIdAttachedTo` (649).
  - `Effect`: `Vector3 position` (410), `String64 effectName end` (404), optional `Vector3 angles` (7).
- Entity properties are parsed leniently: a port may ignore unknown property names but should keep all
  `PlayerSpawn` positions/angles/teams for spawning.

---

## 6. Ambiguities and unknowns the port must resolve

Highest-impact unknowns first. None of these can be settled by reading files alone; each has a
suggested porting stance.

1. **Built-in / non-workshop scenarios**: no text definitions in the pak; they live in compiled
   blueprint/data assets (section 1.3) and/or are served through the workshop cache. The origin of the
   413 `SaveGames\Scenarios\*.sce` (editor output vs downloaded/shared copies) is unconfirmed. Port
   stance: use `.sce` files as the definition source; do not expect to extract built-ins from the pak.
2. **Dynamic difficulty loop** (`IsTimeDilationActive`/`IsTargetSizeActive` + `TimeDilationType`,
   `*BaseMultiplier`, `Max/Min*Multiplier`, `PerformanceMetricType`, `PerformanceTarget`,
   `PerformanceThreshold`, `AdjustmentRate`, `AdjustmentInterval`): keys and ranges are known
   (`PerformanceMetricType` 665 Accuracy / 235 KillsPerSecond / 1 DamageEfficiency; threshold 0.01;
   adjustment rate ~0.05 every ~1.5 s), but the exact update formula is **unverified**. Needs runtime
   observation or RE of the game binary.
3. **MBS scoring semantics** (`MBSEnable`, `MBSTime1..3`, `MBSTime1Mult..3Mult`, `MBSFBInstead`
   [always false in corpus], `MBSRequireEnemyAlive`, `MaxMBSScore`): time-window multipliers while
   moving; formula unverified. `MaxDistanceTraveledScore`, `DistanceScoreCondition`
   (`None`/`LooseAntiMirror`/`LooseMirror`), `DistScoreCondAcceptTime`, `ScorePerDistance`,
   `ScorePerTime` likewise name-inferred. `ScorePerAnyDirect`, `ScoreLossPerMidairDirected`,
   `ScoreLossPerAnyDirected` are 0 in every file (never exercised).
4. **Profile/key semantics only known by name**: Aim Profile reaction/fl/ck/track model, most Dodge
   Profile reaction weights, PSR/PBS pattern-burst tables, ADS/aim-assist/triggerbot keys, many
   Character physics keys (Quake movement, `KtJump`, `BounceOffWalls` etc.). The port should drive
   them from a single typed config and verify each against in-game behaviour (none were runtime-tested
   here; game never launched).
5. **Bot Profile `NoAiming` / `NoDodging` / `UseWeapons` / `SeeThroughWalls`**:
   usage-inferred from scenarios (target bots: NoAiming+NoDodging; helper knocker bots: the player's
   team + melee ability; `NoAiming=true` bots never shoot, see C-056 in porting-followup.md. In Pasu knockers have
   `NoAiming=true` and `UseAbilityFrequency=1.0` — they use an ability, not aimed shots). Exact
   trigger conditions unverified.
6. **Binary wrapper** (24 files: 3 inst, 21 ws; section 1.1): a 12-byte header (`e6 ac 5b f5 01 00 00 00`
   + 4-byte LE length of the text incl. its trailing NUL) before `Name=`, a NUL after the last text
   byte, and a fixed 76-byte footer (`0e 16 28 4a 04 00 00 00 00 00 00 00 c1 83 2a 9e … 78 9c 63 60
   60 60 00 00 00 04 00 01 98 35 c7 2b`). In the 10 JSON-map files the footer appears as 77 trailing
   bytes (`00` + 76) after the map's closing `}`; in the other 14 (Reflex maps) it follows the last text
   line. Probably a serialized plugin/save blob; ignore on read, never write. Reader normalises the
   header, the footer and the UTF-16LE BOM files (3 ws); writer never emits them.
7. **Junk float values in Character Profile glow keys**: `TeamGlowUpBody`, `EnemyGlowUpBody`,
   `EnemyGlowUpBodyOnHit`, `EnemyGlowUpBodyOnLookAt` contain uninitialised floats (range ±1e38,
   e.g. `-7.1e33 .. 6.4e37`) in the 4194 blocks that have them; the `*Head` variants are always 0. A
   writer should zero/default them; a reader must not use them for anything (their names suggest
   glow intensity, the stored values are garbage).
8. **Key-casing duplicates**: `LaserRgb` vs `LaserRGB`; Aim Profile `FlickFov`/`FlickFOV`,
    `MinReCenterTime`/`MinRecenterTime`, `MaxReCenterTime`/`MaxRecenterTime`, `ShootFov`/`ShootFOV`;
    Reflex `teamA`/`TeamA`, `teamB`/`TeamB`. Pick canonical spelling for write; accept both on read.
9. **Weapon Profile field list** (250 keys) includes older/duplicated fields (`PBS0..15`, `PSR0..29`,
    `RecoilNegatable`, `FullyAutomatic`, `ADSZoomFactor`, particle keys) whose overlaps are unclear;
    `PBS10..15` appear only in 3 installed files. `ADSScope` mixes `No Scope` with numeric-looking `50`.
10. **Reflex map semantics**: answered in C-093 of `docs/porting-followup.md`. The colours of faces and all entities
    besides `PlayerSpawn`, `Target`, `JumpPad` and `Teleporter` have no effect.
11. **Playback**: answered in `kovaaks-decompiled.md` §10. `PlaybackOptions.OverrideDodgeTime` does nothing in 3.9.16 [read].
12. **Missing keys = defaults**: default values for omitted keys are not stored anywhere; a writer
    must emit the full Appendix A set (the 94 top keys + all family keys) to round-trip safely.
13. **Whitespace in names**: 55 `Name` values and 28 `CharacterProfile` values have leading/trailing
    spaces that are significant (`" Farmer Close"`, `"Angry Mosquito "`); a parser that trims breaks
    references (trimming fails `Exact` and turns a match into none).

---

## 7. Worked examples

Installed files, CRLF, JSON maps unless noted.

### 7.1 Static clicking — `VT 1w2ts Advanced S5.sce`

- Top: `Name=VT 1w2ts Advanced S5`, `PlayerCharacters=Player`, `PlayerProfile=Player`,
  `BotCharacters=target.bot`, `AddedBots=target.bot;target.bot`, `BotMaxLives=0;0`, `BotTeams=2;2`,
  `PlayerTeam=1`, `Timelimit=60.0`, `ScoreToWin=1000.0`, `ScorePerKill=10.0`,
  `ScoreMultAccuracy=true`, `MultSqrtAcc=true`, `MapName=Static Cube.json`, `MapScale=4.0`,
  `InvinciblePlayer=true`, `BlockHealthbars=true`, `LockFOVRange=true`, `LockedFOVMin=103`,
  `LockedFOVMax=140`, `LockedFOVScale=Clamped Horizontal`, `PerformanceMetricType=KillsPerSecond`,
  `AimTypeTag=Clicking`, `AimSubTypeTag=Static`, `DifficultyTag=4`, `GameVersion=3.7.0`.
- `[Aim Profile] Name=Default`: `MinReactionTime=0.3`, `MaxReactionTime=0.4`, `FlickFov=30`,
  `FlickSpeed=1.5`, `FlickError=15`, `TrackSpeed=3.5`, `TrackError=3.5`, `AimingStyle=Simple`,
  `AimingSpeed=5`, `MinShootDelay=0.3`, `MaxShootDelay=0.6`, `MaxTurnAngleFromPadCenter=75`,
  `MaxError=40`.
- `[Bot Profile] Name=target`: `DodgeProfileNames=` (none), `NoAiming=true`, `NoDodging=true`,
  `CharacterProfile=dot`, `UseWeapons=false`, `WeaponsProfileNames=;;;;;;;` (8 empty slots).
- `[Character Profile] Name=Player`: `MainBBType=Spheroid`, `MainBBHeight=2.0`, `MainBBRadius=1.0`,
  `MaxSpeed=0.0`.
- `[Character Profile] Name=dot`: `MainBBType=Spheroid`, `MainBBHeight=28.6`, `MainBBRadius=14.3`,
  `ProjBBType=Spheroid`, `ProjBBHeight=128.0`, `ProjBBRadius=60.0`, `HideWeapon=true`,
  `BlockedSpawnRadius=250.0`, `MinRespawnDelay=0.001`, `MaxRespawnDelay=0.001`.
- `[Weapon Profile] Name=BB Gun`: `Type=Hitscan`, `Category=SemiAuto`, `TimeBetweenShots=0.1`,
  `DamagePerShot=1.0`, `KnockbackFactor=4.0`, `SpreadSSA=1,1,-1,5`, `SpreadSSH=0,0.1,0,0`,
  `WeaponModel=Heavy Surge Rifle`.
- Map: `version=1.0.0`, 102 objects, 3 material sets (third = None placeholder).

### 7.2 Tracking (smoothness) — `VT Snake Track Advanced S5.sce`

- Top: `IsHeightLocked=true`, `ScorePerHit=1.0`, `ScoreToWin=0.0`,
  `PerformanceMetricType=Accuracy`, `MapName=Snake Slant.json`, `AimTypeTag=Tracking`,
  `AimSubTypeTag=Smoothness`, `DifficultyTag=4`, `GameVersion=3.7.4`.
- `[Bot Profile] Name=Snake`: `DodgeProfileNames=XLong Strafes;Long Strafes`,
  `DodgeProfileWeights=1.0;1.0`, `NoAiming=false`, `NoDodging=false`, `CharacterProfile=Snake`.
- `[Dodge Profile] Name=XLong Strafes`: `MinLRTimeChange=1.5`, `MaxLRTimeChange=2.5`,
  `MinFBTimeChange=0.5`, `MaxFBTimeChange=0.8`, `ToggleForwardBack=false`,
  `MinTargetDistance=1300.0`, `MaxTargetDistance=1900.0`, `JumpFrequency=0.0`,
  `InitialForwardMovementState=Forward`, `InitialRightMovementState=Right`.
  `Name=Long Strafes`: `MinLRTimeChange=1.0`, `MaxLRTimeChange=1.667`, `MinFBTimeChange=0.4`,
  `MaxFBTimeChange=0.7`.
- `[Character Profile] Name=Snake`: `MainBBType=Cylindrical`, `MainBBHeight=125.0`,
  `MainBBRadius=16.5`, `MaxSpeed=2200.0`, `Acceleration=2200.0`, `Gravity=3.0`, `CanCrouch=true`,
  `MinRespawnDelay=0.1`, `MaxRespawnDelay=0.1`, `InvincibleBots=true`.
- `[Weapon Profile] Name=Track Master 100`: `Type=Hitscan`, `Category=FullyAuto`,
  `TimeBetweenShots=0.01`, `DamagePerShot=1.0`, `SpreadStationaryVelocity=300.0`,
  `MaxHitscanRange=1000000.0`.
- Map: 42 objects.

### 7.3 Target switching with sticky aim — `VT ControlTS Intermediate S5.sce`

- Top: `ScorePerHit=0.2`, `ScoreToWin=1.0`, `PerformanceMetricType=Accuracy`,
  `MapName=FOV EXTRA LIMITED TS.json`, `AimTypeTag=Target Switching`, `AimSubTypeTag=Slow`,
  `DifficultyTag=3`, `GameVersion=3.7.1`.
- `[Bot Profile] Name=Sphere Bot`: `DodgeProfileNames=Jumping Mid Strafes`,
  `DodgeProfileWeights=1.0`, `DodgeProfileMinChangeTime=60.0`, `DodgeProfileMaxChangeTime=60.0`,
  `CharacterProfile=Sphere`, `Untargetable=true`.
- `[Dodge Profile] Name=Jumping Mid Strafes`: `MinLRTimeChange=0.55`, `MaxLRTimeChange=1.54`,
  `MinFBTimeChange=0.55`, `MaxFBTimeChange=1.54`, `JumpFrequency=0.15`.
- `[Character Profile] Name=Sphere`: `MainBBType=Spheroid`, `MainBBHeight=55.2`, `MainBBRadius=27.6`,
  `ProjBBType=Cylindrical`, `ProjBBHeight=230.0`, `ProjBBRadius=55.0`, `MaxSpeed=560.0`,
  `Acceleration=1280.0`, `Gravity=0.165`, `AirJumpCount=3`, `MainBBHide=true`,
  `RespawnAnimationDuration=0.15`, `BlockedSpawnRadius=300.0`.
- `[Weapon Profile] Name=Track Master 100`: `TimeBetweenShots=0.012`, `DamagePerShot=0.02001`,
  `AAMaxSpeed=1.0`, `AAAlpha=0.05`, `AAFOV=30.0`, `SpreadSSA=0,0,0,0`.
- Map: 98 objects.

### 7.4 Multi-bot clicking with knockers — `VT Pasu Intermediate S5.sce`

- Top: `AddedBots=Pasu Bot.bot;Pasu Bot.bot;Pasu Bot.bot;Knocker 1.bot;Knocker 1.bot;Knocker 1.bot;Knocker 1.bot;knocker 2a.bot;knocker 2b.bot;knocker 3a.bot;knocker 3b.bot;Pasu Bot.bot`
  (12 slots), `BotCharacters=Pasu Bot.bot;Knocker 1.bot;knocker 2a.bot;knocker 2b.bot;knocker 3a.bot;knocker 3b.bot`
  (6 unique slot characters), `BotMaxLives=0;0;0;0;0;0;0;0;0;0;0;0`,
  `BotTeams=2;2;2;1;1;1;1;1;1;1;1;2`, `MapName=Wall-less Wall.json`, `AimTypeTag=Clicking`,
  `AimSubTypeTag=Dynamic`, `DifficultyTag=3`. Note the Bot Profiles `knocker 2a`…`knocker 3b` are
  lowercase while their Character Profiles are `Knocker 2a`…`Knocker 3b` (separate per-type namespaces).
- `[Bot Profile] Name=Pasu Bot`: `DodgeProfileNames=Air Long Strafes`, `DodgeProfileWeights=1.0`,
  `CharacterProfile=Pasu`, `NoAiming=true`.
- `[Bot Profile] Name=Knocker 1` (and `knocker 2a`, `knocker 2b`, `knocker 3a`, `knocker 3b`):
  `UseWeapons=true`, `NoAiming=true`, `Untargetable=true`, `UseAbilityFrequency=1.0`,
  `AbilityUseTimer=0.01` (`0.02` on the others) — helper bots kept in the scene for their melee ability.
- `[Dodge Profile] Name=Air Long Strafes`: `MinLRTimeChange=1.0`, `MaxLRTimeChange=1.8`,
  `MinFBTimeChange=1.0`, `MaxFBTimeChange=1.8`, `JumpFrequency=0.4`, `BlockedMovementPercent=0.7`.
- `[Character Profile] Name=Pasu`: `MainBBType=Spheroid`, `MainBBHeight=150.0`, `MainBBRadius=75.0`,
  `MaxSpeed=1000.0`, `Acceleration=10000.0`, `Gravity=0.5`, `JumpVelocity=1150.0`,
  `AirJumpCount=1000`, `StepUpHeight=100.0`, `MinRespawnDelay=0.1`, `MaxRespawnDelay=0.1`,
  `BlockedSpawnRadius=800.0`.
- `[Character Profile] Name=Knocker 1`: `MaxHealth=100.0`, `MainBBType=Spheroid`, `MainBBHeight=8.0`,
  `MainBBRadius=4.0`, `ProjBBType=Spheroid`, `ProjBBHeight=80.0`, `ProjBBRadius=40.0`,
  `AbilityProfileNames=Knock 1.abilmelee;;;`, `Acceleration=64000.0`, `Friction=32.0`,
  `StepUpHeight=300.0`, `CanCrouch=true`, `DamageKnockbackFactor=32.0`,
  `RespawnAnimationDuration=0.5`, `MinRespawnDelay=1.0`, `MaxRespawnDelay=5.0`.
- `[Melee Ability Profile] Name=Knock 1`: `AbilityDuration=0.01`, `FlatKnockbackHorizontal=760.0`,
  `HurtboxRadius=4000.0`, `AIMaxTargDist=80000.0`, `AIReuseTimer=0.05`, `ChargesOnSpawn=1`.
  `Knock 2`: `FlatKnockbackVertical=-40`; `Knock 3`: `FlatKnockbackVertical=40`.
- `[Weapon Profile] Name=pistol`: `Type=Hitscan`, `Category=SemiAuto`, `TimeBetweenShots=0.1`,
  `ProjectileEnemyHitRadius=4.0`, `MaxHitscanRange=400000.0`, `HitscanVisualRadius=24.0`,
  `MuzzleVelocityMin=X=8000 Y=0 Z=0`, `GravityScale=4.0`.
- Map: 188 objects.

---

## 8. Validation and tooling

Two read-only stdlib-Python scripts in `scripts/` implement and validate this spec.

### 8.1 `scripts/kov_scen_dump.py`

Parser/dumper for sections 2, 3.1–3.3 and 5:

```
python scripts/kov_scen_dump.py <file.sce> [...] [--json] [--raw] [--full]
```

- Output: `{"file", "top": {...}, "sections": {"Aim Profile": [{...}], ...}, "map": {...}}`.
- `--raw` keeps every value as the on-disk string (round-trip basis); default coerces by the rules in
  section 2 (bool/int/float/vec3/comma list/`;` list by key name); `--json` dumps JSON; `--full`
  appends the raw `[Map Data]` text.
- Map summary: JSON maps → `kind=json`, `version`, `materialSets` count, `objects`, object/name/mesh
  histograms, `trailing_bytes` when the footer is present; Reflex → `kind=reflex`, header, brush
  count, entity histogram.

### 8.2 `scripts/check_kovaaks.py`

Corpus validation. With no arguments it checks the four default roots (installed
`Saved\SaveGames\Scenarios`, `Content\Application\Data\ModelTest.sce`, `Saved\tmp`, and the workshop
`steamapps\workshop\content\824270`); positional `PATH ...` (files or directories, searched
recursively for `*.sce`) replaces the defaults:

```
python scripts/check_kovaaks.py [PATH ...] [--keys] [--json OUT]
```

It parses every file via `kov_scen_dump.load()`, reports totals/failures, encoding quirks, map kinds,
section block counts and key coverage (block occurrences and file counts per key, split `inst` /
`ws` / `other`; `--keys` prints the per-key table, `--json OUT` saves the full report), and exits 1
if any file fails.

### 8.3 Latest result

`python scripts/check_kovaaks.py`: 1885 files (413 inst + 1470 ws + 2 other), 1885 parsed OK,
0 failures. Encodings: 1653 plain UTF-8, 205 UTF-8 BOM, 3 UTF-16LE BOM, 24 binary-prefixed. Maps:
1070 JSON (919 `1.0.0`, 151 `0.0.7`; trailing bytes after `}` in 10) and 815 Reflex, all
`reflex map version 8`. Key coverage: 94 top-level keys and 696 per-section keys (790 (scope, key)
pairs); 0 non-standard section headers; every section block starts with `Name`; 4621 ignored
non-`Key=Value` lines before `[Map Data]` (the `// Note: …` and `ADSResetsChargetrue` lines of
section 2). Over the 413 + 1470 corpus alone (1883 files): 1069 JSON (919 / 150) + 814 Reflex,
94 top-level keys, matching the Appendix A `inst`/`ws` counts (`--keys`).

---

## Appendix A — exhaustive key inventory (generated from the corpus)

Generated from `kov_scen_dump.load()` (counts reproducible with `scripts/check_kovaaks.py --keys`) over
the 413 installed + 1470 workshop `.sce` files. Column *Type* is the key's value type; *Occurrences
(inst/ws)* counts blocks containing
the key; *Observed values / range* lists all distinct values when ≤14 (with counts) or the numeric
min..max and distinct count. Rows are in on-disk writer order (first-seen order across the corpus).
"string" with N distinct = free text/enum with many values. For `;`-lists, "lengths seen" = number of
slots.

**Top-level keys (before the first `[Section]` header)**

| Key | Type | Occurrences (inst/ws) | Observed values / range |
|---|---|---|---|
| `Name` | string | 1883 (413/1470) | 1676 distinct; e.g. `WiggleStrafes`, `VT 1w2ts Advanced S5`, `VT Pasu Advanced S5`, `VT Snake Track Advanced S5` |
| `PlayerCharacters` | ;-list | 1883 (413/1470) | list; lengths seen: 1, 2, 3, 4, 5 |
| `BotCharacters` | ;-list | 1883 (413/1470) | list; lengths seen: 1, 3, 7, 2, 5, 6, 4, 8, 10, 13, 18, 37, 17, 9 |
| `IsChallenge` | bool | 1883 (413/1470) | True=1883 |
| `OvershotProtectionTimer` | float | 1097 (228/869) | range 0 .. 1.5; 0.25(697), 0(368), 0.251(15), 1.5(11), 0.1(3), 0.24(2), 1e-05(1) |
| `Timelimit` | float | 1883 (413/1470) | range 3 .. 200000; 85 distinct |
| `PlayerProfile` | string | 1883 (413/1470) | 76 distinct; e.g. `Player`, `A`, `A_air_pistol_frozen`, `Quaker` |
| `AddedBots` | ;-list | 1883 (413/1470) | list; lengths seen: 1, 4, 5, 3, 2, 6, 7, 12, 8, 10, 9, 31, 13, 18, 15, 30, 11, 27, 20, 36 |
| `PlayerMaxLives` | int | 1883 (413/1470) | range 0 .. 1; 0(1855), 1(28) |
| `BotMaxLives` | num-list | 1883 (413/1470) | num-list; lengths seen: 1, 4, 5, 3, 2, 6, 7, 12, 8, 10, 9, 31, 13, 18, 15, 30, 11, 27, 20, 36 |
| `PlayerTeam` | int | 1883 (413/1470) | range 1 .. 2; 1(1774), 2(109) |
| `BotTeams` | num-list | 1883 (413/1470) | num-list; lengths seen: 1, 4, 5, 3, 2, 6, 7, 12, 8, 10, 9, 31, 13, 18, 15, 30, 11, 27, 20, 36 |
| `ScoreToWin` | float | 1883 (413/1470) | range 0 .. 10000000000; 21 distinct |
| `ScorePerDamage` | float | 1883 (413/1470) | range 0 .. 666; 34 distinct |
| `ScorePerHit` | float | 1200 (245/955) | range 0 .. 100; 13 distinct |
| `ScorePerKill` | float | 1883 (413/1470) | range 0 .. 1000; 18 distinct |
| `ScorePerMidairDirect` | float | 1883 (413/1470) | range 0 .. 50; 0(1880), 50(2), 10(1) |
| `ScorePerAnyDirect` | float | 1883 (413/1470) | range 0 .. 0; 0(1883) |
| `ScoreLossPerDamageTaken` | float | 1883 (413/1470) | range 0 .. 50; 11 distinct |
| `ScoreLossPerDeath` | float | 1883 (413/1470) | range 0 .. 1000; 0(1882), 1000(1) |
| `ScoreLossPerMidairDirected` | float | 1883 (413/1470) | range 0 .. 0; 0(1883) |
| `ScoreLossPerAnyDirected` | float | 1883 (413/1470) | range 0 .. 0; 0(1883) |
| `ScoreMultAccuracy` | bool | 1883 (413/1470) | False=1650, True=233 |
| `ScoreMultDamageEfficiency` | bool | 1883 (413/1470) | False=1872, True=11 |
| `ScoreMultKillEfficiency` | bool | 1883 (413/1470) | False=1869, True=14 |
| `ScorePerTime` | float | 1883 (413/1470) | range 0 .. 1000; 0(1807), 1(66), 14.3(2), 10(2), 3(2), 0.1(1), 100(1), 1000(1), 5(1) |
| `ScorePerDistance` | float | 1858 (402/1456) | range 0 .. 1; 0(1831), 0.05(9), 0.2(8), 0.0292(3), 0.1(2), 0.04(2), 0.025(1), 1(1), 0.0354(1) |
| `MBSEnable` | bool | 1811 (396/1415) | False=1787, True=24 |
| `MBSTime1` | float | 1811 (396/1415) | range 0.01 .. 100; 0.25(1672), 0.5(92), 0.01(33), 0.1(4), 0.2(3), 0.08(3), 0.3(2), 100(1), 0.02(1) |
| `MBSTime2` | float | 1811 (396/1415) | range 0.04 .. 100; 13 distinct |
| `MBSTime3` | float | 1811 (396/1415) | range 0.45 .. 100; 15 distinct |
| `MBSTime1Mult` | float | 1811 (396/1415) | range 0 .. 10000000; 14 distinct |
| `MBSTime2Mult` | float | 1811 (396/1415) | range 0.1 .. 10000000; 18 distinct |
| `MBSTime3Mult` | float | 1811 (396/1415) | range 0.001 .. 10000000; 23 distinct |
| `MBSFBInstead` | bool | 1811 (396/1415) | False=1811 |
| `MBSRequireEnemyAlive` | bool | 1811 (396/1415) | False=1810, True=1 |
| `MaxDistanceTraveledScore` | float | 1625 (360/1265) | range 0 .. 10000000000; 0(1606), 3000(5), 1000(4), 10000000000(2), 5000(2), 5(2), 464(1), 100000(1), 1(1), 1200(1) |
| `MaxMBSScore` | float | 1625 (360/1265) | range 0 .. 100000000; 11 distinct |
| `DistanceScoreCondition` | string | 1625 (360/1265) | `None`(1614), `LooseAntiMirror`(8), `LooseMirror`(3) |
| `DistScoreCondAcceptTime` | float | 1625 (360/1265) | range 0 .. 0.5; 0.2(1596), 0.1(17), 0.5(7), 0(4), 0.05(1) |
| `ScoreLossPerMiss` | float | 1625 (360/1265) | range 0 .. 1000; 18 distinct |
| `ScoreLossPerReload` | float | 1200 (245/955) | range 0 .. 25; 0(1194), 25(4), 1(1), 15(1) |
| `MultSqrtAcc` | bool | 1625 (360/1265) | False=1326, True=299 |
| `EnableOverDamage` | bool | 1391 (295/1096) | True=830, False=561 |
| `MapName` | string | 1883 (413/1470) | 462 distinct; e.g. `boxer1spawn.map`, `boxer1spnobounds.map`, `Wall Repellent Circle.json`, `cube_1wall_dense.map` |
| `MapScale` | float | 1883 (413/1470) | range 0.2 .. 10; 50 distinct |
| `BlockProjectilePredictors` | bool | 1883 (413/1470) | True=1601, False=282 |
| `BlockCheats` | bool | 1883 (413/1470) | True=1880, False=3 |
| `InvinciblePlayer` | bool | 1883 (413/1470) | True=1152, False=731 |
| `InvincibleBots` | bool | 1883 (413/1470) | False=1319, True=564 |
| `Timescale` | float | 1883 (413/1470) | range 0.25 .. 2; 53 distinct |
| `BlockHealthbars` | bool | 1883 (413/1470) | False=1176, True=707 |
| `TimeRefilledByKill` | float | 1883 (413/1470) | range 0 .. 20; 0(1872), 0.125(3), 0.05(2), 15(2), 0.3(2), 0.27(1), 20(1) |
| `BlockHitMarkers` | bool | 1883 (413/1470) | False=1827, True=56 |
| `BlockHitSounds` | bool | 1883 (413/1470) | False=1854, True=29 |
| `BlockMissSounds` | bool | 1883 (413/1470) | True=1198, False=685 |
| `BlockFCT` | bool | 1883 (413/1470) | False=1388, True=495 |
| `LockFOVRange` | bool | 1756 (387/1369) | True=1339, False=417 |
| `LockedFOVMin` | float | 1756 (387/1369) | range 60 .. 120; 103(1276), 60(387), 100(54), 90(17), 70(8), 80(8), 115(4), 120(1), 105(1) |
| `LockedFOVMax` | float | 1756 (387/1369) | range 103 .. 179.9; 16 distinct |
| `LockedFOVScale` | string | 1756 (387/1369) | `Clamped Horizontal`(1756) |
| `EndChallengeAfterKills` | float | 1579 (351/1228) | range 0 .. 250; 0(1548), 5(23), 250(2), 1(1), 8(1), 6(1), 150(1), 4(1), 3(1) |
| `EndChallengeAfterDamage` | float | 1579 (351/1228) | range 0 .. 50000; 0(1566), 50000(11), 5000(2) |
| `ForceParticleEffectsOn` | bool | 1200 (245/955) | False=1199, True=1 |
| `IsTimeDilationActive` | bool | 901 (186/715) | False=899, True=2 |
| `IsTargetSizeActive` | bool | 901 (186/715) | False=894, True=7 |
| `IsHeightLocked` | bool | 895 (186/709) | False=616, True=279 |
| `PerformanceMetricType` | string | 901 (186/715) | `Accuracy`(665), `KillsPerSecond`(235), `DamageEfficiency`(1) |
| `TimeDilationType` | string | 895 (186/709) | `TargetDilation`(895) |
| `MaxTargetSizeMultiplier` | float | 901 (186/715) | range 1.001 .. 4; 4(512), 2(373), 1.001(9), 1.5(5), 1.1(1), 1.2(1) |
| `MinTargetSizeMultiplier` | float | 901 (186/715) | range 0.1 .. 0.8; 0.1(886), 0.5(8), 0.4(6), 0.8(1) |
| `MaxTargetSpeedMultiplier` | float | 895 (186/709) | range 1.25 .. 5; 5(889), 1.5(5), 1.25(1) |
| `MinTargetSpeedMultiplier` | float | 895 (186/709) | range 0.1 .. 1; 0.1(889), 0.5(5), 1(1) |
| `PerformanceTarget` | float | 901 (186/715) | range 0 .. 2.3; 0.5(892), 0(3), 0.563218(2), 0.65(1), 2.1(1), 2.3(1), 1.5(1) |
| `PerformanceThreshold` | float | 901 (186/715) | range 0 .. 0.01; 0.01(887), 0(14) |
| `TimeDilationBaseMultiplier` | float | 901 (186/715) | range 0.4 .. 1.6; 18 distinct |
| `TargetSizeBaseMultiplier` | float | 901 (186/715) | range 0.5 .. 4; 15 distinct |
| `AdjustmentRate` | float | 901 (186/715) | range 0.01 .. 0.06; 0.05(885), 0.017(8), 0.04(6), 0.06(1), 0.01(1) |
| `AdjustmentInterval` | float | 901 (186/715) | range 1 .. 5; 1.5(887), 3(6), 5(5), 1(3) |
| `AimTypeTag` | string | 1544 (346/1198) | `Tracking`(812), `Clicking`(519), `Target Switching`(184), `Other`(29) |
| `AimSubTypeTag` | string | 1544 (346/1198) | `Smoothness`(402), `Static`(358), `Both`(223), `Reactivity`(181), `Dynamic`(179), `Other`(70), `""`(48), `Slow`(42), `Fast`(41) |
| `AimTypeFlicking` | bool | 1536 (342/1194) | False=1345, True=191 |
| `AimTypeProjectile` | bool | 1536 (342/1194) | False=1500, True=36 |
| `AimTypePlayerMovement` | bool | 1536 (342/1194) | False=1499, True=37 |
| `DifficultyTag` | mixed:int/float | 1883 (413/1470) | range 1 .. 5; 3(772), 4(578), 2(329), 5(150), 1(54); types: int=1879,float=4 |
| `SearchTags` | string | 1073 (225/848) | 368 distinct; e.g. `VT, Voltaic, Tammas, Tracking,`, `VT, Voltaic, Tammas, Tracking,`, `VT, Voltaic, Tammas, Clicking,` |
| `Description` | string | 1883 (413/1470) | 886 distinct; e.g. ` To change the walls, enable "`, `Tracking a small gently jumpin`, `shimmy format[nl] [nl]Level 1 `, `Aimerz+ Benchmarks[nl]--------` |
| `GameVersion` | string | 1883 (413/1470) | 107 distinct; e.g. `3.7.7`, `3.7.1`, `2.0.2.0`, `3.7.8` |
| `ScenarioVersion` | string | 1625 (360/1265) | `Initial`(1625) |
| `GameTag` | string | 810 (188/622) | 187 distinct; e.g. `Voltaic, Benchmarks`, `Flick`, `Mouse Control` |
| `WeaponHeroTag` | string | 810 (188/622) | 103 distinct; e.g. `Pistol`, `Track Master 100`, `Lightning Gun, LG` |
| `AuthorsTag` | string | 810 (188/622) | 303 distinct; e.g. `patys`, `Whisper`, `Raspberry/Vodkards` |
| `MultSqrtDamageEff` | bool | 2 (1/1) | False=2 |
| `DisableCharacterSkinOverrides` | bool | 1 (0/1) | False=1 |

### `[Aim Profile]` — 591 sections installed / 2064 workshop, 34 distinct keys

**Aim Profile keys**

| Key | Type | Occurrences (inst/ws) | Observed values / range |
|---|---|---|---|
| `Name` | string | 2655 (591/2064) | 29 distinct; e.g. `Default`, `Low Skill At Feet`, `Low Skill`, `Aimbot` |
| `MinReactionTime` | float | 2655 (591/2064) | range 0 .. 1; 13 distinct |
| `MaxReactionTime` | float | 2655 (591/2064) | range 0 .. 1; 15 distinct |
| `MinSelfMovementCorrectionTime` | float | 2655 (591/2064) | range 0 .. 1; 0.001(2415), 1e-05(100), 0.0001(45), 1e-06(40), 0.01(23), 0.1(20), 1(7), 0(2), 0.15(2), 0.007(1) |
| `MaxSelfMovementCorrectionTime` | float | 2655 (591/2064) | range 0 .. 1; 12 distinct |
| `FlickFov` | float | 1660 (337/1323) | range 0 .. 360; 30(1376), 90(234), 0(35), 22.5(5), 5(4), 45(4), 360(1), 10(1) |
| `FlickSpeed` | float | 2655 (591/2064) | range 1 .. 1000; 1.5(2267), 10(339), 1(39), 1.3(5), 2(2), 100(2), 1000(1) |
| `FlickError` | float | 2655 (591/2064) | range 0 .. 100; 15(1833), 20(424), 0(374), 10(10), 100(7), 1(4), 3(3) |
| `TrackSpeed` | float | 2655 (591/2064) | range 1 .. 100; 3.5(1835), 3(424), 10(341), 1(32), 5(8), 1.3(5), 1.1(4), 7(2), 100(2), 4(2) |
| `TrackError` | float | 2655 (591/2064) | range 0 .. 100; 3.5(1834), 5(424), 0(374), 2(8), 100(7), 1(6), 50(2) |
| `MaxTurnAngleFromPadCenter` | float | 2655 (591/2064) | range 30 .. 360; 75(2273), 360(243), 90(90), 180(40), 30(9) |
| `MinReCenterTime` | float | 1660 (337/1323) | range 0 .. 1; 0.3(1380), 0(204), 0.01(35), 1e-05(29), 1(7), 0.0001(3), 0.25(1), 0.1(1) |
| `MaxReCenterTime` | float | 1660 (337/1323) | range 0 .. 1; 0.5(1380), 0(195), 0.01(35), 1e-05(29), 0.0001(12), 1(7), 0.4(1), 0.1(1) |
| `OptimalAimFov` | float | 1660 (337/1323) | range 0 .. 360; 30(1386), 360(191), 90(72), 0(6), 15(4), 35(1) |
| `OuterAimPenalty` | float | 2655 (591/2064) | range 0 .. 1.1; 1(2341), 0(311), 0.3(2), 1.1(1) |
| `MaxError` | float | 2655 (591/2064) | range 0 .. 90; 40(1834), 60(424), 0(368), 90(15), 35(9), 10(2), 50(2), 30(1) |
| `ShootFov` | float | 1660 (337/1323) | range 0 .. 90; 15(1160), 90(242), 25(184), 0(48), 1(26) |
| `VerticalAimOffset` | float | 2655 (591/2064) | range -1000 .. 420; 13 distinct |
| `MaxTolerableSpread` | float | 2655 (591/2064) | range 0 .. 90; 5(2341), 0(236), 1(48), 90(29), 2(1) |
| `MinTolerableSpread` | float | 2655 (591/2064) | range 0 .. 90; 1(2368), 0(237), 90(29), 5(21) |
| `TolerableSpreadDist` | float | 2655 (591/2064) | range 100 .. 100000; 2000(2453), 100000(148), 100(53), 10000(1) |
| `MaxSpreadDistFactor` | float | 2655 (591/2064) | range 1 .. 100; 2(2372), 1(261), 100(20), 3(2) |
| `AimingStyle` | string | 2449 (539/1910) | `Original`(2056), `Simple`(393); `Sniper` exists too, and anything else is `Original` |
| `ScanSpeedMultiplier` | float | 2449 (539/1910) | range 1 .. 1; 1(2449) |
| `MaxSeekPitch` | float | 2449 (539/1910) | range 30 .. 89; 30(2445), 89(4) |
| `MaxSeekYaw` | float | 2449 (539/1910) | range 30 .. 180; 30(2448), 180(1) |
| `AimingSpeed` | float | 2449 (539/1910) | range 5 .. 1000; 5(2446), 100(2), 1000(1) |
| `MinShootDelay` | float | 2449 (539/1910) | range 0.3 .. 0.3; 0.3(2449) |
| `MaxShootDelay` | float | 2449 (539/1910) | range 0.6 .. 0.6; 0.6(2449) |
| `FlickFOV` | float | 995 (254/741) | range 0 .. 90; 30(888), 90(97), 0(8), 60(2) |
| `MinRecenterTime` | float | 995 (254/741) | range 0 .. 0.3; 0.3(890), 0(103), 0.1(2) |
| `MaxRecenterTime` | float | 995 (254/741) | range 0 .. 0.5; 0.5(890), 0(103), 0.2(2) |
| `OptimalAimFOV` | float | 995 (254/741) | range 30 .. 360; 30(888), 90(58), 360(47), 60(2) |
| `ShootFOV` | float | 995 (254/741) | range 0 .. 90; 15(706), 25(240), 90(39), 0(8), 50(2) |

### `[Bot Profile]` — 907 sections installed / 3064 workshop, 31 distinct keys

**Bot Profile keys**

| Key | Type | Occurrences (inst/ws) | Observed values / range |
|---|---|---|---|
| `Name` | string | 3971 (907/3064) | 813 distinct; e.g. `target`, `Quaker Bot Long Strafes`, `regen_dot`, `Quaker Bot Fast Strafes` |
| `DodgeProfileNames` | ;-list | 3971 (907/3064) | list; lengths seen: 1, 2, 3, 4, 7, 9, 8, 6, 10, 21, 5, 12, 16, 11, 18, 24 |
| `DodgeProfileWeights` | mixed:numlist/list | 3971 (907/3064) | num-list; lengths seen: 1, 2, 3, 4, 7, 9, 8, 6, 10, 21, 5, 12, 16, 11, 18, 24; types: numlist=3672,list=299 |
| `DodgeProfileMaxChangeTime` | float | 3971 (907/3064) | range 0.1 .. 1000; 39 distinct |
| `DodgeProfileMinChangeTime` | float | 3971 (907/3064) | range 0.025 .. 1000; 31 distinct |
| `WeaponsProfileNames` | ;-list | 2724 (599/2125) | list; lengths seen: 8, 1 |
| `WeaponProfileWeights` | num-list | 3971 (907/3064) | num-list; lengths seen: 8 |
| `AimingProfileNames` | ;-list | 3971 (907/3064) | list; lengths seen: 8, 1 |
| `WeaponSwitchTime` | float | 3971 (907/3064) | range 0.001 .. 60; 3(3696), 60(173), 5(62), 1(23), 0.1(10), 0.3(3), 0.001(2), 1.5(2) |
| `UseWeapons` | bool | 3971 (907/3064) | False=2757, True=1214 |
| `CharacterProfile` | string | 3971 (907/3064) | 744 distinct; e.g. `target`, `Quaker`, `air1_fast`, `air1` |
| `SeeThroughWalls` | bool | 3971 (907/3064) | False=3138, True=833 |
| `NoDodging` | bool | 3894 (883/3011) | False=3431, True=463 |
| `StandStillUntilHurt` | bool | 2990 (673/2317) | False=2897, True=93 |
| `NoAiming` | bool | 3894 (883/3011) | False=3156, True=738 |
| `SpawnGroup` | int | 2559 (558/2001) | range 0 .. 8; 0(2501), 1(50), 4(2), 6(2), 5(1), 8(1), 2(1), 3(1) |
| `AbilityUseTimer` | float | 3738 (852/2886) | range 1e-05 .. 9999; 17 distinct |
| `UseAbilityFrequency` | float | 3738 (852/2886) | range 0 .. 1; 15 distinct |
| `UseAbilityFreqMinTime` | float | 3738 (852/2886) | range 1e-05 .. 9999; 13 distinct |
| `UseAbilityFreqMaxTime` | float | 3738 (852/2886) | range 1e-05 .. 9999; 18 distinct |
| `ShowLaser` | bool | 3738 (852/2886) | False=3736, True=2 |
| `LaserRgb` | vec3 | 2724 (599/2125) | 12 distinct |
| `LaserAlpha` | float | 3738 (852/2886) | range 0 .. 1; 1(3660), 0(78) |
| `RandomizeDodgeProfiles` | bool | 3451 (798/2653) | True=2361, False=1090 |
| `RepeatDodgeProfileEntries` | bool | 3307 (783/2524) | True=2788, False=519 |
| `UseMinimumRespawnTime` | bool | 3238 (778/2460) | True=3127, False=111 |
| `DisableScoring` | bool | 2990 (673/2317) | False=2668, True=322 |
| `RestartDodgeProfileTimerOnRespawn` | bool | 2306 (505/1801) | False=2183, True=123 |
| `Untargetable` | bool | 1942 (407/1535) | False=1455, True=487 |
| `LaserRGB` | vec3 | 1014 (253/761) | X=1 Y=0.3 Z=0(947); X=0 Y=0 Z=0(63); X=0.81 Y=0.2 Z=0(4) |
| `ResetDodgeProfileEntries` | bool | 144 (15/129) | True=144 |

### `[Bot Rotation Profile]` — 111 sections installed / 401 workshop, 5 distinct keys

**Bot Rotation Profile keys**

| Key | Type | Occurrences (inst/ws) | Observed values / range |
|---|---|---|---|
| `Name` | string | 512 (111/401) | 132 distinct; e.g. `ground Rot`, `staticRot`, `R1`, `R2` |
| `ProfileNames` | ;-list | 512 (111/401) | list; lengths seen: 4, 5, 3, 1, 2, 6, 8, 7, 12, 10, 18, 9, 28, 133, 21, 14, 89, 24, 36, 16, 30, 71, 56, 41 |
| `ProfileWeights` | num-list | 512 (111/401) | num-list; lengths seen: 4, 5, 3, 1, 2, 6, 8, 7, 12, 10, 18, 9, 28, 133, 21, 14, 89, 24, 36, 16, 30, 71, 56, 41 |
| `Randomized` | bool | 512 (111/401) | False=466, True=46 |
| `AllowRepeatEntries` | bool | 479 (104/375) | True=405, False=74 |

### `[Character Profile]` — 1252 sections installed / 4263 workshop, 151 distinct keys

**Character Profile keys**

| Key | Type | Occurrences (inst/ws) | Observed values / range |
|---|---|---|---|
| `Name` | string | 5515 (1252/4263) | 821 distinct; e.g. `Player`, `target`, `Quaker`, `A` |
| `MaxHealth` | float | 5515 (1252/4263) | range 1e-05 .. 1000000; 110 distinct |
| `WeaponProfileNames` | ;-list | 5515 (1252/4263) | list; lengths seen: 8, 1, 2, 3, 9 |
| `MinRespawnDelay` | float | 5515 (1252/4263) | range 0 .. 1000; 35 distinct |
| `MaxRespawnDelay` | float | 5515 (1252/4263) | range 0 .. 1000; 36 distinct |
| `StepUpHeight` | float | 5515 (1252/4263) | range 0 .. 100000; 17 distinct |
| `CrouchHeightModifier` | float | 5515 (1252/4263) | range 0 .. 1; 13 distinct |
| `CrouchAnimationSpeed` | float | 5515 (1252/4263) | range 0.1 .. 100; 13 distinct |
| `CameraOffset` | vec3 | 5515 (1252/4263) | 33 distinct |
| `HeadshotOnly` | bool | 5515 (1252/4263) | False=5493, True=22 |
| `DamageKnockbackFactor` | float | 5515 (1252/4263) | range 0 .. 32; 0(3400), 8(1471), 4(500), 32(95), 1(41), 6(5), 2(2), 3(1) |
| `MaxSpeed` | float | 5515 (1252/4263) | range 0 .. 110000; 263 distinct |
| `MaxCrouchSpeed` | float | 5515 (1252/4263) | range 0 .. 100000; 82 distinct |
| `Acceleration` | float | 5515 (1252/4263) | range 0 .. 110000; 217 distinct |
| `CrouchingAcceleration` | float | 3599 (778/2821) | range 0 .. 100000; 190 distinct |
| `Friction` | float | 5515 (1252/4263) | range 0 .. 100000; 43 distinct |
| `BrakingFrictionFactor` | float | 5515 (1252/4263) | range 0 .. 100000; 31 distinct |
| `JumpVelocityMin` | float | 2532 (509/2023) | range 0 .. 100000; 90 distinct |
| `JumpVelocityMax` | float | 2532 (509/2023) | range 0 .. 100000; 90 distinct |
| `Gravity` | float | 5515 (1252/4263) | range 0 .. 100; 124 distinct |
| `AirControl` | float | 5515 (1252/4263) | range 0 .. 1; 25 distinct |
| `CanCrouch` | bool | 5515 (1252/4263) | False=3776, True=1739 |
| `CanPogoJump` | bool | 5515 (1252/4263) | False=5334, True=181 |
| `CanCrouchInAir` | bool | 5515 (1252/4263) | False=4811, True=704 |
| `CrouchInAirRaisesFeet` | bool | 3599 (778/2821) | False=3599 |
| `CanJumpFromCrouch` | bool | 5515 (1252/4263) | False=5379, True=136 |
| `EnemyBodyColor` | vec3 | 5515 (1252/4263) | 14 distinct |
| `EnemyBodyColorOnHit` | vec3 | 4199 (940/3259) | X=1 Y=1 Z=1(4199) |
| `EnemyBodyColorOnLookAt` | vec3 | 4199 (940/3259) | X=1 Y=1 Z=1(4199) |
| `EnemyHeadColor` | vec3 | 5515 (1252/4263) | 15 distinct |
| `EnemyHeadColorOnHit` | vec3 | 4199 (940/3259) | X=1 Y=1 Z=1(4199) |
| `EnemyHeadColorOnLookAt` | vec3 | 4199 (940/3259) | X=1 Y=1 Z=1(4199) |
| `TeamBodyColor` | vec3 | 5515 (1252/4263) | 11 distinct |
| `TeamHeadColor` | vec3 | 5515 (1252/4263) | 11 distinct |
| `MainBBType` | string | 5515 (1252/4263) | `Spheroid`(3138), `Cylindrical`(2239), `Cuboid`(138) |
| `MainBBHeight` | float | 5515 (1252/4263) | range 2e-05 .. 600; 300 distinct |
| `MainBBRadius` | float | 5515 (1252/4263) | range 1e-05 .. 300; 327 distinct |
| `MainBBHasHead` | bool | 5515 (1252/4263) | False=4734, True=781 |
| `MainBBHeadRadius` | float | 5515 (1252/4263) | range 0.004312 .. 270; 93 distinct |
| `MainBBHeadOffset` | float | 5515 (1252/4263) | range -256 .. 300; 37 distinct |
| `MainBBHide` | bool | 5515 (1252/4263) | False=4666, True=849 |
| `ProjBBType` | string | 5515 (1252/4263) | `Cylindrical`(2868), `Spheroid`(2535), `Cuboid`(112) |
| `ProjBBHeight` | float | 5515 (1252/4263) | range 2e-05 .. 600; 98 distinct |
| `ProjBBRadius` | float | 5515 (1252/4263) | range 1e-05 .. 300; 100 distinct |
| `ProjBBHasHead` | bool | 5515 (1252/4263) | False=4345, True=1170 |
| `ProjBBHeadRadius` | float | 5515 (1252/4263) | range 0.01 .. 180; 30 distinct |
| `ProjBBHeadOffset` | float | 5515 (1252/4263) | range -220 .. 50; 22 distinct |
| `ProjBBHide` | bool | 5515 (1252/4263) | True=5405, False=110 |
| `BlockSelfDamage` | bool | 5515 (1252/4263) | False=5180, True=335 |
| `InvinciblePlayer` | bool | 5515 (1252/4263) | False=5161, True=354 |
| `InvincibleBots` | bool | 5515 (1252/4263) | False=5049, True=466 |
| `BlockTeamDamage` | bool | 5515 (1252/4263) | False=4760, True=755 |
| `HasJetpack` | bool | 5515 (1252/4263) | False=5104, True=411 |
| `JetpackActivationDelay` | float | 5515 (1252/4263) | range 0 .. 1; 0.2(5048), 0(182), 0.01(117), 0.001(107), 0.5(33), 0.1(12), 0.8(11), 0.4(2), 1(2), 1e-05(1) |
| `JetpackFullFuelTime` | float | 5515 (1252/4263) | range 0 .. 100000; 20 distinct |
| `JetpackFuelIncPerSec` | float | 5515 (1252/4263) | range 0.01 .. 1000; 12 distinct |
| `JetpackFuelRegensInAir` | bool | 5515 (1252/4263) | False=3631, True=1884 |
| `JetpackThrust` | float | 5515 (1252/4263) | range 100 .. 55200; 66 distinct |
| `JetpackMaxZVelocity` | float | 5515 (1252/4263) | range 150 .. 9999; 20 distinct |
| `JetpackAirControlWithThrust` | float | 5515 (1252/4263) | range 0 .. 1; 0.25(3663), 1(1801), 0(24), 0.6(18), 0.125(4), 0.15(2), 0.8(2), 0.2(1) |
| `AirJumpCount` | int | 5515 (1252/4263) | range 0 .. 10000; 11 distinct |
| `AirJumpVelocity` | float | 5515 (1252/4263) | range 0 .. 4000; 53 distinct |
| `AbilityProfileNames` | ;-list | 5515 (1252/4263) | list; lengths seen: 4, 1, 3, 2 |
| `HideWeapon` | bool | 5515 (1252/4263) | True=3311, False=2204 |
| `AerialFriction` | float | 5515 (1252/4263) | range 0 .. 1000; 21 distinct |
| `AerialVerticalTurningFriction` | float | 3313 (726/2587) | range 0 .. 400000; 20 distinct |
| `AerialVerticalBreakingFriction` | float | 3313 (726/2587) | range 0 .. 100000; 11 distinct |
| `UseAerialVerticalFriction` | bool | 3313 (726/2587) | False=3100, True=213 |
| `StrafeSpeedMult` | float | 5515 (1252/4263) | range 0 .. 10; 15 distinct |
| `BackSpeedMult` | float | 5515 (1252/4263) | range 0 .. 2; 14 distinct |
| `RespawnInvulnTime` | float | 5515 (1252/4263) | range 0 .. 0; 0(5515) |
| `BlockedSpawnRadius` | float | 5515 (1252/4263) | range 0 .. 10000; 61 distinct |
| `BlockSpawnFOV` | float | 5515 (1252/4263) | range 0 .. 360; 36 distinct |
| `BlockSpawnDistance` | float | 5515 (1252/4263) | range 0 .. 1000000; 37 distinct |
| `RespawnAnimationDuration` | float | 5515 (1252/4263) | range 0 .. 0.5; 0(3961), 0.5(1365), 0.1(134), 0.01(38), 0.3(7), 0.075(5), 0.15(4), 0.126(1) |
| `AllowBufferedJumps` | bool | 5493 (1241/4252) | False=3261, True=2232 |
| `BounceOffWalls` | bool | 5493 (1241/4252) | False=5250, True=243 |
| `LeanAngle` | float | 5493 (1241/4252) | range 0 .. 0; 0(5493) |
| `LeanDisplacement` | float | 5493 (1241/4252) | range 0 .. 0; 0(5493) |
| `AirJumpExtraControl` | float | 5493 (1241/4252) | range 0 .. 555; 0(5484), 1(8), 555(1) |
| `ForwardSpeedBias` | float | 5493 (1241/4252) | range 0 .. 1.2; 38 distinct |
| `HealthRegainedonkill` | float | 5493 (1241/4252) | range 0 .. 500; 0(5485), 100(6), 50(1), 500(1) |
| `HealthRegenPerSec` | float | 5493 (1241/4252) | range -131004 .. 10000; 57 distinct |
| `HealthRegenDelay` | float | 5493 (1241/4252) | range 0 .. 0.24; 14 distinct |
| `JumpSpeedPenaltyDuration` | float | 5493 (1241/4252) | range 0 .. 0.25; 0(5491), 0.25(2) |
| `JumpSpeedPenaltyPercent` | float | 5493 (1241/4252) | range 0 .. 1; 0(4639), 0.25(841), 0.9(12), 1(1) |
| `ThirdPersonCamera` | bool | 5443 (1221/4222) | False=5440, True=3 |
| `TPSArmLength` | float | 5443 (1221/4222) | range 155 .. 1200; 300(5193), 1200(110), 450(81), 500(46), 155(6), 600(5), 1000(1), 200(1) |
| `TPSOffset` | vec3 | 5443 (1221/4222) | 8 distinct |
| `BrakingDeceleration` | float | 5441 (1219/4222) | range 0 .. 1000000; 35 distinct |
| `TerminalVelocity` | float | 5215 (1181/4034) | range 0 .. 100000; 118 distinct |
| `CharacterModel` | string | 5215 (1181/4034) | `None`(5037), `Ecto`(91), `Endo`(46), `Pill`(23), `Meso`(10), `Stylized Shape`(3), `Pigeon`(3), `Ghost`(1), `Pumpkin`(1) |
| `CharacterSkin` | string | 5215 (1181/4034) | `Default`(5215) |
| `MeshHitDetection` | bool | 4513 (1069/3444) | False=4458, True=55 |
| `SpawnOffsetMin` | vec3 | 4513 (1069/3444) | 326 distinct |
| `SpawnOffsetMax` | vec3 | 4513 (1069/3444) | 329 distinct |
| `InvertBlockedSpawn` | bool | 5330 (1208/4122) | False=4985, True=345 |
| `ViewBobTime` | float | 5215 (1181/4034) | range 0 .. 0.1; 0(5202), 0.1(13) |
| `ViewBobAngleAdjustment` | float | 5215 (1181/4034) | range -1 .. 0; 0(5202), -1(13) |
| `ViewBobCameraZOffset` | float | 5215 (1181/4034) | range 0 .. 0; 0(5215) |
| `ViewBobAffectsShots` | bool | 5215 (1181/4034) | False=5215 |
| `IsFlyer` | bool | 5215 (1181/4034) | False=4473, True=742 |
| `FlightObeysPitch` | bool | 5215 (1181/4034) | False=4632, True=583 |
| `FlightVelocityUp` | float | 5215 (1181/4034) | range 0 .. 100000; 74 distinct |
| `FlightAccelUp` | float | 4797 (1101/3696) | range 0 .. 100000; 77 distinct |
| `FlightVelocityDown` | float | 5215 (1181/4034) | range 0 .. 100000; 76 distinct |
| `FlightAccelDown` | float | 4797 (1101/3696) | range 0 .. 100000; 77 distinct |
| `IsFlyUpOnJumpAndCrouch` | bool | 4797 (1101/3696) | False=4732, True=65 |
| `DisableCharacterCollision` | bool | 3313 (726/2587) | False=2917, True=396 |
| `LifeStealPercent` | float | 4797 (1101/3696) | range 0 .. 100; 0(4781), 75(9), 50(6), 100(1) |
| `AbilityGlobalCooldown` | float | 4797 (1101/3696) | range 0 .. 5; 0(4778), 5(7), 3(5), 0.35(4), 1(1), 1.13(1), 0.325(1) |
| `BlockAbilityOnStartDuration` | float | 3599 (778/2821) | range 0 .. 5; 1(2524), 0(1036), 1.5(21), 0.666(14), 0.85(1), 3(1), 2(1), 5(1) |
| `DragCoefficient` | float | 4797 (1101/3696) | range 1 .. 100; 22 distinct |
| `AmmoRegainedOnKill` | int | 4513 (1069/3444) | range 0 .. 0; 0(4513) |
| `ContinuousGroundFriction` | float | 4127 (925/3202) | range 0 .. 5.2; 0(4112), 3.8(14), 5.2(1) |
| `ContinuousAirFriction` | float | 4127 (925/3202) | range 0 .. 0; 0(4127) |
| `ScaledGroundAcceleration` | float | 4127 (925/3202) | range 0 .. 5.5; 0(4126), 5.5(1) |
| `ScaledAirAcceleration` | float | 4127 (925/3202) | range 0 .. 36; 0(4126), 36(1) |
| `MaxAirSpeed` | float | 4127 (925/3202) | range 0 .. 30; 0(4126), 30(1) |
| `StopSpeed` | float | 4127 (925/3202) | range 0 .. 80; 0(4126), 80(1) |
| `StopSpeedThreshold` | float | 4127 (925/3202) | range 0 .. 80; 0(4126), 80(1) |
| `ClampVelocityToInputSpeed` | bool | 4127 (925/3202) | True=4125, False=2 |
| `JumpSkipsFriction` | bool | 4127 (925/3202) | False=4126, True=1 |
| `EnableQuakeMovement` | bool | 4127 (925/3202) | False=4114, True=13 |
| `EnableQuakeJump` | bool | 3863 (843/3020) | False=3863 |
| `KtJump` | float | 3863 (843/3020) | range 0 .. 0; 0(3863) |
| `MovementPhysicsTickInterval` | float | 3599 (778/2821) | range 0 .. 0; 0(3599) |
| `MovementPhysicsTickEnabled` | bool | 3599 (778/2821) | False=3599 |
| `TeamGlowUpHead` | float | 4194 (935/3259) | range 0 .. 0; 0(4194) |
| `TeamGlowUpBody` | float | 4194 (935/3259) | range -7.10439e+33 .. 6.39029e+37; 82 distinct |
| `EnemyGlowUpHead` | float | 4194 (935/3259) | range 0 .. 0; 0(4194) |
| `EnemyGlowUpBody` | float | 4194 (935/3259) | range -7.06157e+35 .. 3.28321e+38; 76 distinct |
| `EnemyGlowUpHeadOnHit` | float | 4194 (935/3259) | range 0 .. 0; 0(4194) |
| `EnemyGlowUpBodyOnHit` | float | 4194 (935/3259) | range -1.21117e+38 .. 6.48973e+36; 34 distinct |
| `EnemyGlowUpHeadOnLookAt` | float | 4194 (935/3259) | range 0 .. 0; 0(4194) |
| `EnemyGlowUpBodyOnLookAt` | float | 4194 (935/3259) | range -4.64925e+36 .. 1.10054e+38; 84 distinct |
| `PlaybackOptions.PlaybackMode` | string | 3263 (719/2544) | `Input`(3263) |
| `PlaybackOptions.OverrideRotation` | bool | 3263 (719/2544) | True=3222, False=41 |
| `PlaybackOptions.OverrideAbilities` | bool | 3263 (719/2544) | True=3222, False=41 |
| `PlaybackOptions.OverrideWeapons` | bool | 3263 (719/2544) | True=3222, False=41 |
| `PlaybackOptions.OverrideMovement` | bool | 3263 (719/2544) | True=3245, False=18 |
| `PlaybackOptions.OverrideDodgeTime` | bool | 3263 (719/2544) | False=3263 |
| `PlaybackOptions.LoopUponCompletion` | bool | 3263 (719/2544) | True=3237, False=26 |
| `PlaybackOptions.BreakToInputMode` | bool | 3263 (719/2544) | False=3263 |
| `JumpVelocity` | float | 2983 (743/2240) | range 0 .. 10000; 80 distinct |
| `PlaybackOnSpawn` | string | 553 (118/435) | `""`(550), `AvasiveStrafes`(2), `What the!`(1) |
| `MovementType` | string | 1002 (183/819) | `Base`(1002) |
| `AirAcceleration` | float | 1002 (183/819) | range 5000 .. 16000; 16000(1000), 9000(1), 5000(1) |
| `VerticalSpawnOffset` | float | 928 (150/778) | range -400 .. 3000; 30 distinct |
| `SpawnXOffset` | float | 821 (139/682) | range -1500 .. 768; 0(805), 150(4), -150(4), -1500(2), 768(2), -768(2), 750(1), 250(1) |
| `SpawnYOffset` | float | 821 (139/682) | range -1500 .. 300; 12 distinct |

### `[Dodge Profile]` — 758 sections installed / 2517 workshop, 74 distinct keys

**Dodge Profile keys**

| Key | Type | Occurrences (inst/ws) | Observed values / range |
|---|---|---|---|
| `Name` | string | 3275 (758/2517) | 474 distinct; e.g. `Mimic`, `Long Strafes`, `Long Strafes Jumping`, `no move for blink` |
| `MaxTargetDistance` | float | 3275 (758/2517) | range 0 .. 100000; 113 distinct |
| `MinTargetDistance` | float | 3275 (758/2517) | range 0 .. 100000; 95 distinct |
| `ToggleLeftRight` | bool | 3275 (758/2517) | True=3037, False=238 |
| `ToggleForwardBack` | bool | 3275 (758/2517) | False=1927, True=1348 |
| `MinLRTimeChange` | float | 3275 (758/2517) | range 0.001 .. 1000; 180 distinct |
| `MaxLRTimeChange` | float | 3275 (758/2517) | range 0.009091 .. 1000; 188 distinct |
| `MinFBTimeChange` | float | 3275 (758/2517) | range 0 .. 1171.43; 106 distinct |
| `MaxFBTimeChange` | float | 3275 (758/2517) | range 0 .. 1171.43; 121 distinct |
| `DamageReactionChangesDirection` | bool | 3275 (758/2517) | False=2466, True=809 |
| `DamageReactionChanceToIgnore` | float | 3275 (758/2517) | range 0 .. 1; 17 distinct |
| `DamageReactionMinimumDelay` | float | 3275 (758/2517) | range 0 .. 1; 19 distinct |
| `DamageReactionMaximumDelay` | float | 3275 (758/2517) | range 0 .. 1; 18 distinct |
| `DamageReactionCooldown` | float | 3275 (758/2517) | range 0.01 .. 10; 21 distinct |
| `DamageReactionThreshold` | float | 3275 (758/2517) | range 0 .. 250; 21 distinct |
| `DamageReactionResetTimer` | float | 3275 (758/2517) | range 0 .. 100; 17 distinct |
| `JumpFrequency` | float | 3275 (758/2517) | range 0 .. 1; 30 distinct |
| `CrouchInAirFrequency` | float | 3275 (758/2517) | range 0 .. 1; 13 distinct |
| `CrouchOnGroundFrequency` | float | 3275 (758/2517) | range 0 .. 1; 19 distinct |
| `TargetStrafeOverride` | string | 3275 (758/2517) | `Ignore`(2915), `Mimic`(268), `Oppose`(92) |
| `TargetStrafeMinDelay` | float | 3275 (758/2517) | range 0 .. 0.8; 11 distinct |
| `TargetStrafeMaxDelay` | float | 3275 (758/2517) | range 0 .. 1; 0.25(3164), 0.16(52), 0.18(40), 0.6(4), 1(3), 0.9(3), 0.8(3), 0(2), 0.3(2), 0.02(2) |
| `MinProfileChangeTime` | float | 3275 (758/2517) | range 0 .. 1000; 31 distinct |
| `MaxProfileChangeTime` | float | 3275 (758/2517) | range 0 .. 1000; 36 distinct |
| `MinCrouchTime` | float | 3275 (758/2517) | range 1e-05 .. 100; 22 distinct |
| `MaxCrouchTime` | float | 3275 (758/2517) | range 1e-05 .. 100; 32 distinct |
| `MinJumpTime` | float | 3275 (758/2517) | range 0 .. 100; 40 distinct |
| `MaxJumpTime` | float | 3275 (758/2517) | range 0 .. 100; 50 distinct |
| `AlterateJumpCrouchInput` | bool | 2737 (623/2114) | False=2244, True=493 |
| `ToggleUpDownMinTime` | float | 2737 (623/2114) | range 1e-05 .. 100; 82 distinct |
| `ToggleUpDownMaxTime` | float | 2737 (623/2114) | range 1e-05 .. 100; 89 distinct |
| `UpDownSwapPauseMinTime` | float | 2737 (623/2114) | range 0 .. 6; 30 distinct |
| `UpDownSwapPauseMaxTime` | float | 2737 (623/2114) | range 0 .. 15; 46 distinct |
| `LeftStrafeTimeMult` | float | 3275 (758/2517) | range 1e-05 .. 10000; 32 distinct |
| `RightStrafeTimeMult` | float | 3275 (758/2517) | range 1e-05 .. 10000; 30 distinct |
| `StrafeSwapMinPause` | float | 3275 (758/2517) | range 0 .. 10; 28 distinct |
| `StrafeSwapMaxPause` | float | 3275 (758/2517) | range 0 .. 10; 36 distinct |
| `BlockedMovementPercent` | float | 3275 (758/2517) | range 0 .. 1; 22 distinct |
| `BlockedMovementReactionMin` | float | 3275 (758/2517) | range 0 .. 1; 19 distinct |
| `BlockedMovementReactionMax` | float | 3275 (758/2517) | range 0 .. 1; 20 distinct |
| `WaypointLogic` | string | 3114 (717/2397) | `Ignore`(3030), `FollowAimAtWaypoint`(48), `FollowUntilCombat`(27), `FollowAimAtTarget`(9) |
| `WaypointTurnRate` | float | 3114 (717/2397) | range 0.0001 .. 100000; 200(2915), 100000(104), 90000(41), 0.1(19), 100(19), 700(8), 1(4), 600(2), 0.0001(1), 220(1) |
| `MinTimeBeforeShot` | float | 3114 (717/2397) | range 0.01 .. 0.373702; 19 distinct |
| `MaxTimeBeforeShot` | float | 3114 (717/2397) | range 0.02 .. 0.622837; 19 distinct |
| `IgnoreShotChance` | float | 3114 (717/2397) | range 0 .. 0; 0(3114) |
| `ForwardTimeMult` | float | 3085 (714/2371) | range 1e-05 .. 2; 13 distinct |
| `BackTimeMult` | float | 3085 (714/2371) | range 1e-05 .. 3.3; 14 distinct |
| `DamageReactionChangesFB` | bool | 3085 (714/2371) | False=3031, True=54 |
| `CooldownTime` | float | 2918 (685/2233) | range 0 .. 20; 0(2914), 10(2), 0.5(1), 20(1) |
| `DamageReactionTriggersProfileChange` | bool | 2846 (669/2177) | False=2682, True=164 |
| `LOSReactType` | string | 2737 (623/2114) | `None`(2732), `ReturnToSpawn`(5) |
| `LOSReactInitMin` | float | 2737 (623/2114) | range 1e-05 .. 5; 27 distinct |
| `LOSReactInitMax` | float | 2737 (623/2114) | range 1e-05 .. 5; 25 distinct |
| `LOSReactChanceIgnore` | float | 2737 (623/2114) | range 0 .. 0.5; 0(2731), 0.5(4), 0.25(2) |
| `LOSReactCooldownTime` | float | 2737 (623/2114) | range 1e-05 .. 5; 24 distinct |
| `LOSReactDurationMin` | float | 2737 (623/2114) | range 1e-05 .. 5; 22 distinct |
| `LOSReactDurationMax` | float | 2737 (623/2114) | range 1e-05 .. 5; 21 distinct |
| `LOSReactKillBot` | bool | 2737 (623/2114) | False=2733, True=4 |
| `LOSReactKillBotTimerMin` | float | 2737 (623/2114) | range 0.1 .. 1.24568; 21 distinct |
| `LOSReactKillBotTimerMax` | float | 2737 (623/2114) | range 0.6 .. 1.86851; 20 distinct |
| `InitialForwardMovementState` | string | 2350 (515/1835) | `Forward`(1789), `Random`(543), `Back`(18) |
| `InitialRightMovementState` | string | 2350 (515/1835) | `Right`(1753), `Random`(525), `Left`(72) |
| `CounterStrafeOnCollision` | bool | 2195 (477/1718) | False=1772, True=423 |
| `InitialLeftRightStrafeResetBehavior` | string | 1941 (406/1535) | `InitialSpawn`(1467), `EverySpawn`(413), `SwapDodgeProfile`(61) |
| `InitialForwardBackStrafeResetBehavior` | string | 1941 (406/1535) | `InitialSpawn`(1559), `EverySpawn`(318), `SwapDodgeProfile`(64) |
| `PlaybackOptions.PlaybackMode` | string | 1941 (406/1535) | `Input`(1623), `AbsolutePosition`(318) |
| `PlaybackOptions.OverrideRotation` | bool | 1941 (406/1535) | True=1938, False=3 |
| `PlaybackOptions.OverrideAbilities` | bool | 1941 (406/1535) | True=1938, False=3 |
| `PlaybackOptions.OverrideWeapons` | bool | 1941 (406/1535) | True=1938, False=3 |
| `PlaybackOptions.OverrideMovement` | bool | 1941 (406/1535) | True=1938, False=3 |
| `PlaybackOptions.OverrideDodgeTime` | bool | 1941 (406/1535) | False=1941 |
| `PlaybackOptions.LoopUponCompletion` | bool | 1941 (406/1535) | True=1932, False=9 |
| `PlaybackOptions.BreakToInputMode` | bool | 1941 (406/1535) | False=1623, True=318 |
| `PlaybackProfile` | string | 384 (108/276) | `""`(376), `stop strafe`(8) |

### `[Weapon Profile]` — 610 sections installed / 2130 workshop, 250 distinct keys

**Weapon Profile keys**

| Key | Type | Occurrences (inst/ws) | Observed values / range |
|---|---|---|---|
| `Name` | string | 2740 (610/2130) | 153 distinct; e.g. `LG`, `Track Master 100`, `BB Gun`, `pistol` |
| `Type` | string | 2740 (610/2130) | `Hitscan`(2547), `Projectile`(193) |
| `ShotsPerClick` | int | 2740 (610/2130) | range 1 .. 16; 1(2694), 10(40), 16(3), 4(2), 5(1) |
| `DamagePerShot` | float | 2740 (610/2130) | range 0 .. 100000; 60 distinct |
| `KnockbackFactor` | float | 2740 (610/2130) | range 0 .. 80; 11 distinct |
| `TimeBetweenShots` | float | 2740 (610/2130) | range 0.01 .. 2.5; 56 distinct |
| `Pierces` | bool | 2740 (610/2130) | False=2705, True=35 |
| `Category` | string | 2740 (610/2130) | `FullyAuto`(1535), `SemiAuto`(1201), `SemiAutoNoPrehold`(3), `Charge`(1) |
| `BurstShotCount` | int | 2740 (610/2130) | range 1 .. 3; 1(2297), 3(388), 2(55) |
| `TimeBetweenBursts` | float | 2740 (610/2130) | range 0.1 .. 3; 0.5(2297), 3(387), 0.1(55), 0.15(1) |
| `ChargeStartDamage` | float | 2740 (610/2130) | range 0 .. 12; 10(2684), 0.1(53), 0(2), 12(1) |
| `ChargeStartVelocity` | vec3 | 2740 (610/2130) | X=500 Y=0 Z=0(2659); X=1500 Y=0 Z=0(55); X=2000 Y=0 Z=0(26) |
| `ChargeTimeToAutoRelease` | float | 2740 (610/2130) | range 2 .. 2; 2(2740) |
| `ChargeTimeToCap` | float | 2740 (610/2130) | range 0.75 .. 1; 1(2739), 0.75(1) |
| `MuzzleVelocityMin` | vec3 | 2740 (610/2130) | 21 distinct |
| `MuzzleVelocityMax` | vec3 | 2740 (610/2130) | 21 distinct |
| `InheritOwnerVelocity` | float | 2740 (610/2130) | range 0 .. 1; 0(2686), 1(54) |
| `OriginOffset` | vec3 | 2740 (610/2130) | 6 distinct |
| `MaxTravelTime` | float | 2740 (610/2130) | range 1e-05 .. 10; 5(2187), 10(342), 3(113), 0.3(60), 0.1(20), 0.025(12), 1(3), 2(1), 0.001(1), 1e-05(1) |
| `MaxHitscanRange` | float | 2740 (610/2130) | range 0.1 .. 1000000; 100000(1480), 1000000(736), 0.1(387), 10000(53), 250000(32), 400000(26), 500(15), 100(8), 2500(2), 99999(1) |
| `GravityScale` | float | 2740 (610/2130) | range 0 .. 10; 1(2132), 0(574), 4(26), 10(8) |
| `HeadshotCapable` | bool | 2740 (610/2130) | False=2266, True=474 |
| `HeadshotMultiplier` | float | 2740 (610/2130) | range 0.1 .. 10; 13 distinct |
| `CooldownType` | string | 1667 (353/1314) | `InfiniteUse`(1667) |
| `MagazineMax` | int | 2740 (610/2130) | range 0 .. 10000; 16 distinct |
| `ReloadTimeFromEmpty` | float | 2740 (610/2130) | range 1e-05 .. 5; 33 distinct |
| `ReloadTimeFromPartial` | float | 2740 (610/2130) | range 1e-05 .. 5; 30 distinct |
| `CooldownTimer` | float | 1667 (353/1314) | range 0.8 .. 5; 0.8(1637), 5(30) |
| `MaxCharges` | int | 1667 (353/1314) | range 3 .. 3; 3(1667) |
| `DamageFalloffStartDistance` | float | 2740 (610/2130) | range 0.1 .. 1000000; 100000(2402), 1000000(254), 2500(42), 400000(26), 4000(10), 2200(3), 9000(1), 5000(1), 0.1(1) |
| `DamageFalloffStopDistance` | float | 2740 (610/2130) | range 0.1 .. 1000000; 100000(2401), 1000000(255), 4000(42), 400000(26), 7500(10), 4500(3), 9000(1), 5000(1), 0.1(1) |
| `DamageAtMaxRange` | float | 2740 (610/2130) | range 0 .. 100000; 23 distinct |
| `DelayBeforeShot` | float | 2740 (610/2130) | range 0 .. 0.75; 0(2413), 0.25(55), 0.4(55), 0.35(54), 0.45(54), 0.5(54), 0.3(53), 0.05(1), 0.75(1) |
| `ProjectileGraphic` | string | 2740 (610/2130) | `Ball`(2642), `Rocket`(90), `Orb`(7), `Plasma`(1) |
| `VisualLifetime` | float | 2740 (610/2130) | range 0 .. 1; 11 distinct |
| `Explosive` | bool | 2740 (610/2130) | False=2225, True=515 |
| `Radius` | float | 2740 (610/2130) | range 0 .. 10000; 16 distinct |
| `DamageAtCenter` | float | 2740 (610/2130) | range 0 .. 100000; 100(2095), 1(348), 0(199), 120(39), 2(37), 100000(13), 5(4), 50(2), 25(2), 0.001(1) |
| `DamageAtEdge` | float | 2740 (610/2130) | range 0 .. 100000; 11 distinct |
| `SelfDamageMultiplier` | float | 2740 (610/2130) | range 0 .. 10; 0.5(2201), 1(389), 0(124), 10(26) |
| `ExplodesOnContactWithEnemy` | bool | 2740 (610/2130) | False=2609, True=131 |
| `DelayAfterEnemyContact` | float | 2740 (610/2130) | range 0 .. 0; 0(2740) |
| `ExplodesOnContactWithWorld` | bool | 2740 (610/2130) | False=2685, True=55 |
| `DelayAfterWorldContact` | float | 2740 (610/2130) | range 0 .. 2; 0(2738), 2(2) |
| `ExplodesOnNextAttack` | bool | 2740 (610/2130) | False=2740 |
| `DelayAfterSpawn` | float | 2740 (610/2130) | range 0 .. 5; 12 distinct |
| `BlockedByWorld` | bool | 2740 (610/2130) | False=2628, True=112 |
| `ClearAttackersOnSelfDmg` | bool | 1992 (467/1525) | False=1987, True=5 |
| `BounceOffWorld` | bool | 2740 (610/2130) | False=2685, True=55 |
| `BounceFactor` | float | 2740 (610/2130) | range 0 .. 0.6; 0.5(1936), 0(730), 0.6(55), 0.1(17), 1e-05(2) |
| `BounceCount` | int | 2740 (610/2130) | range 0 .. 0; 0(2740) |
| `HomingProjectileAcceleration` | float | 2740 (610/2130) | range 0 .. 6000; 0(2688), 6000(52) |
| `SpreadSSA` | num-list | 2740 (610/2130) | num-list; lengths seen: 4 |
| `SpreadSCA` | num-list | 2740 (610/2130) | num-list; lengths seen: 4 |
| `SpreadMSA` | num-list | 2740 (610/2130) | num-list; lengths seen: 4 |
| `SpreadMCA` | num-list | 2740 (610/2130) | num-list; lengths seen: 4 |
| `SpreadSSH` | num-list | 2740 (610/2130) | num-list; lengths seen: 4 |
| `SpreadSCH` | num-list | 2740 (610/2130) | num-list; lengths seen: 4 |
| `SpreadMSH` | num-list | 2740 (610/2130) | num-list; lengths seen: 4 |
| `SpreadMCH` | num-list | 2740 (610/2130) | num-list; lengths seen: 4 |
| `MaxRecoilUp` | float | 2740 (610/2130) | range 0 .. 4.5; 0(2713), 0.3(10), 4.5(5), 1(4), 4(3), 0.9(2), 1.6(2), 0.1(1) |
| `MinRecoilUp` | float | 2740 (610/2130) | range 0 .. 4.5; 0(2713), 0.3(10), 1(6), 4.5(5), 4(3), 0.9(2), 0.1(1) |
| `MinRecoilHoriz` | float | 2740 (610/2130) | range -0.3 .. 0.5; 0(2726), -0.3(10), 0.5(2), 0.1(1), -0.25(1) |
| `MaxRecoilHoriz` | float | 2740 (610/2130) | range 0 .. 0.9; 0(2726), 0.3(10), 0.9(2), 0.1(1), 0.25(1) |
| `FirstShotRecoilMult` | float | 2740 (610/2130) | range 0 .. 1; 1(2705), 0(33), 0.5(2) |
| `RecoilAutoReset` | bool | 2740 (610/2130) | False=2614, True=126 |
| `TimeToRecoilPeak` | float | 2740 (610/2130) | range 0 .. 0.3; 0.05(2537), 0(119), 0.1(58), 0.001(11), 0.0001(10), 0.3(2), 0.01(1), 0.04(1), 0.025(1) |
| `TimeToRecoilReset` | float | 2740 (610/2130) | range 0 .. 0.5; 16 distinct |
| `ProjectileWorldHitRadius` | float | 1667 (353/1314) | range 0 .. 1; 0(1046), 1(621) |
| `ProjectileEnemyHitRadius` | float | 2740 (610/2130) | range 1e-05 .. 10; 11 distinct |
| `CanAimDownSight` | bool | 2740 (610/2130) | False=2545, True=195 |
| `ADSZoomSensFactor` | float | 2740 (610/2130) | range 0.1 .. 1; 0.7(2232), 1(325), 0.5(124), 0.38(39), 0.1(11), 0.4(6), 0.379403(3) |
| `ADSMoveFactor` | float | 2740 (610/2130) | range 0.35 .. 1; 1(2652), 0.5(82), 0.76(2), 0.8(2), 0.66(1), 0.35(1) |
| `ADSStartDelay` | float | 2740 (610/2130) | range 0 .. 0.333333; 0(2646), 0.25(80), 0.1(9), 0.333333(3), 0.01(2) |
| `AAMode` | int | 2740 (610/2130) | range 0 .. 2; 0(2554), 2(183), 1(3) |
| `AAPreferClosestPlayer` | bool | 2740 (610/2130) | False=2257, True=483 |
| `AAAlpha` | float | 2740 (610/2130) | range 0 .. 1; 1(1466), 0.05(1028), 0(182), 0.1(50), 0.5(5), 0.25(4), 0.2(3), 0.95(2) |
| `AAMaxSpeed` | float | 2740 (610/2130) | range 0 .. 100000; 32 distinct |
| `AADeadZone` | float | 2740 (610/2130) | range 0 .. 0; 0(2740) |
| `AAFOV` | float | 2740 (610/2130) | range 0.001 .. 720; 30(1409), 360(866), 720(361), 75(42), 180(41), 10(11), 0.001(4), 2(4), 50(2) |
| `AANeedsLOS` | bool | 2740 (610/2130) | True=2695, False=45 |
| `TrackHorizontal` | bool | 2740 (610/2130) | True=2632, False=108 |
| `TrackVertical` | bool | 2740 (610/2130) | True=2344, False=396 |
| `AABlocksMouse` | bool | 2740 (610/2130) | False=2698, True=42 |
| `AAOffTimer` | float | 2740 (610/2130) | range 0 .. 0; 0(2740) |
| `AABackOnTimer` | float | 2740 (610/2130) | range 0 .. 0; 0(2740) |
| `TriggerBotEnabled` | bool | 2740 (610/2130) | False=2606, True=134 |
| `TriggerBotDelay` | float | 2740 (610/2130) | range 0 .. 0.1; 0(2617), 0.01(80), 0.001(39), 0.1(4) |
| `TriggerBotFOV` | float | 2740 (610/2130) | range 0 .. 360; 1(2656), 0.1(62), 360(14), 2(4), 0.5(2), 0(2) |
| `StickyLock` | bool | 2740 (610/2130) | False=2698, True=42 |
| `HeadLock` | bool | 2740 (610/2130) | False=2668, True=72 |
| `VerticalOffset` | float | 2740 (610/2130) | range -25 .. 65; 0(2697), -25(34), 50(4), 65(2), 30(2), 25(1) |
| `DisableLockOnKill` | bool | 2740 (610/2130) | False=2585, True=155 |
| `ShootSoundCooldown` | float | 2740 (610/2130) | range 0 .. 999; 0.08(1930), 0(421), 0.01(159), 0.05(111), 0.1(79), 999(18), 0.001(13), 0.07(9) |
| `HitSoundCooldown` | float | 2740 (610/2130) | range 0 .. 999; 0.08(1930), 0(421), 0.01(215), 0.1(79), 0.05(55), 999(18), 0.001(13), 0.07(9) |
| `ShootSound` | string | 1667 (353/1314) | `Shot`(1667) |
| `HitscanVisualOffset` | vec3 | 2740 (610/2130) | 12 distinct |
| `ADSBlocksShooting` | bool | 2740 (610/2130) | False=2698, True=42 |
| `ShootingBlocksADS` | bool | 2740 (610/2130) | False=2740 |
| `KnockbackFactorAir` | float | 2740 (610/2130) | range 0 .. 100; 14 distinct |
| `RecoilNegatable` | bool | 2740 (610/2130) | False=2646, True=94 |
| `DecalType` | int | 2740 (610/2130) | range 0 .. 1; 0(1426), 1(1314) |
| `DecalSize` | float | 2740 (610/2130) | range 0.1 .. 200; 13 distinct |
| `DelayAfterShooting` | float | 2740 (610/2130) | range 0 .. 5; 0(2738), 5(2) |
| `BeamTracksCrosshair` | bool | 2740 (610/2130) | False=2098, True=642 |
| `AlsoShoot` | string | 2740 (610/2130) | `""`(2719), `Alcove Tracking Effect Helper`(16), `Gain Velocity For Stuck`(4), `BB Gun`(1) |
| `ADSShoot` | string | 2740 (610/2130) | `""`(2575), `BB Gun`(51), `Sniper Rifle`(41), `Zoomed Sniper Rifle`(41), `Semi - Auto Hitscan`(24), `GuardianADS`(6), `Zoomed Spider Rifle`(1), `AR VANDAL ADS`(1) |
| `ChargeMoveSpeedModifier` | float | 2740 (610/2130) | range 1 .. 1; 1(2740) |
| `StunDuration` | float | 2740 (610/2130) | range 0 .. 0.8; 0(2738), 0.8(2) |
| `AmmoPerShot` | int | 2740 (610/2130) | range 0 .. 35; 1(2459), 0(186), 35(38), 20(35), 30(18), 10(2), 3(1), 15(1) |
| `UsePerShotRecoil` | bool | 2740 (610/2130) | False=2728, True=12 |
| `PSRLoopStartIndex` | int | 2740 (610/2130) | range 0 .. 10; 0(2727), 10(12), 8(1) |
| `PSRViewRecoilTracking` | float | 2740 (610/2130) | range 0 .. 1; 0.45(2637), 0(100), 0.6(2), 1(1) |
| `PSRCapUp` | float | 2740 (610/2130) | range 9 .. 90; 9(2727), 90(13) |
| `PSRCapRight` | float | 2740 (610/2130) | range 4 .. 90; 4(2728), 90(12) |
| `PSRCapLeft` | float | 2740 (610/2130) | range 4 .. 90; 4(2728), 90(12) |
| `PSRTimeToPeak` | float | 2740 (610/2130) | range 0.095 .. 0.175; 0.175(1940), 0.095(789), 0.16(10), 0.1(1) |
| `PSRResetDegreesPerSec` | float | 2740 (610/2130) | range 35 .. 100; 40(2727), 35(10), 100(2), 50(1) |
| `CircularSpread` | bool | 2740 (610/2130) | True=2188, False=552 |
| `SpreadStationaryVelocity` | float | 2740 (610/2130) | range 0 .. 390; 0(1755), 300(966), 390(10), 148.5(6), 5(2), 148(1) |
| `PassiveCharging` | bool | 2740 (610/2130) | False=2739, True=1 |
| `BurstFullyAuto` | bool | 2740 (610/2130) | True=2740 |
| `FlatKnockbackHorizontal` | float | 2740 (610/2130) | range -5000 .. 30000; 0(2720), 40(7), 500(3), 45(2), 15(2), 12(2), -5000(1), 30000(1), 8(1), 830(1) |
| `FlatKnockbackVertical` | float | 2740 (610/2130) | range -680 .. 100000; 0(2730), 40(7), 1555(1), 100000(1), -680(1) |
| `HitscanRadius` | float | 2740 (610/2130) | range 0 .. 0.01; 0(2645), 0.01(95) |
| `HitscanVisualRadius` | float | 2740 (610/2130) | range 0.001 .. 60; 13 distinct |
| `TaggingDuration` | float | 2740 (610/2130) | range 0 .. 2; 0(2698), 2(20), 1(16), 0.01(4), 0.25(1), 0.5(1) |
| `TaggingMaxFactor` | float | 2740 (610/2130) | range 0 .. 1; 1(2260), 0(449), 0.5(27), 0.4(3), 0.9(1) |
| `TaggingHitFactor` | float | 2740 (610/2130) | range 0 .. 1; 1(2260), 0(445), 0.85(23), 0.9(4), 0.001(4), 0.2(4) |
| `RecoilCrouchScale` | float | 2740 (610/2130) | range 0 .. 1; 1(2720), 0(20) |
| `RecoilADSScale` | float | 2740 (610/2130) | range 0 .. 1; 1(2719), 0(20), 0.5(1) |
| `PSRCrouchScale` | float | 2740 (610/2130) | range 0.9 .. 1; 1(2738), 0.9(2) |
| `PSRADSScale` | float | 2740 (610/2130) | range 0.8 .. 1; 1(2738), 0.8(2) |
| `ProjectileAcceleration` | float | 2740 (610/2130) | range 0 .. 0; 0(2740) |
| `AccelIncludeVertical` | bool | 2740 (610/2130) | True=1638, False=1102 |
| `AimPunchAmount` | float | 2740 (610/2130) | range 0 .. 0; 0(2740) |
| `AimPunchResetTime` | float | 2740 (610/2130) | range 0 .. 0.2; 0.05(2005), 0.1(405), 0.2(230), 0(100) |
| `AimPunchCooldown` | float | 2740 (610/2130) | range 0 .. 0.5; 0.5(2633), 0(100), 0.1(7) |
| `AimPunchHeadshotOnly` | bool | 2740 (610/2130) | False=2740 |
| `AimPunchCosmeticOnly` | bool | 2740 (610/2130) | True=1638, False=1102 |
| `MinimumDecelVelocity` | float | 2740 (610/2130) | range 0 .. 0; 0(2740) |
| `PSRManualNegation` | bool | 2740 (610/2130) | False=2737, True=3 |
| `PSRAutoReset` | bool | 2740 (610/2130) | True=2739, False=1 |
| `UsePerBulletSpread` | bool | 2740 (610/2130) | False=2640, True=100 |
| `PBS0` | num-list | 2501 (564/1937) | num-list; lengths seen: 2 |
| `AimPunchUpTime` | float | 2740 (610/2130) | range 0.05 .. 0.05; 0.05(2740) |
| `AmmoReloadedOnKill` | int | 2740 (610/2130) | range 0 .. 100; 23 distinct |
| `CancelReloadOnKill` | bool | 2740 (610/2130) | False=2654, True=86 |
| `FlatKnockbackHorizontalMin` | float | 2740 (610/2130) | range -5000 .. 30000; 0(2720), 40(7), 500(3), 45(2), 12(2), 10(2), -5000(1), 30000(1), 8(1), 830(1) |
| `FlatKnockbackVerticalMin` | float | 2740 (610/2130) | range -680 .. 100000; 0(2730), 40(7), 1555(1), 100000(1), -680(1) |
| `ADSScope` | string | 2736 (610/2126) | `No Scope`(2732), `50`(3), `SC_50`(1) |
| `ADSFOVOverride` | float | 2736 (610/2126) | range 10 .. 104; 22 distinct |
| `ADSAllowUserOverrideFOV` | bool | 2736 (610/2126) | True=2480, False=256 |
| `HitscanGraphicOriginAtWeapon` | bool | 1646 (345/1301) | False=1644, True=2 |
| `ProjectileGraphicOriginAtWeapon` | bool | 1646 (345/1301) | False=1644, True=2 |
| `IsChargeWeapon` | bool | 1644 (343/1301) | False=1644 |
| `IsBurstWeapon` | bool | 2625 (577/2048) | False=2625 |
| `ForceFirstPersonInADS` | bool | 2671 (583/2088) | True=2630, False=41 |
| `ZoomBlockedInAir` | bool | 2665 (583/2082) | False=2665 |
| `ADSCameraOffsetX` | float | 2665 (583/2082) | range -90 .. 0; 0(2664), -90(1) |
| `ADSCameraOffsetY` | float | 2665 (583/2082) | range 0 .. 0; 0(2665) |
| `ADSCameraOffsetZ` | float | 2665 (583/2082) | range -20 .. 0; 0(2647), -20(18) |
| `QuickSwitchTime` | float | 2625 (577/2048) | range 0 .. 1; 0.1(1449), 0(1165), 1(11) |
| `WeaponModel` | string | 2473 (553/1920) | `Heavy Surge Rifle`(2054), `KovaaKs Rifle`(281), `Blank`(91), `Spider`(16), `Machine Pistol`(11), `Law Bringer`(7), `Asp`(7), `Outlaws AR`(5), `Heal Rifle`(1) |
| `WeaponAnimation` | string | 2473 (553/1920) | `Primary`(2401), `None`(56), `Charging`(16) |
| `UseIncReload` | bool | 2473 (553/1920) | False=2473 |
| `IncReloadStartupTime` | float | 2473 (553/1920) | range 0 .. 0.1; 0(2054), 0.1(419) |
| `IncReloadLoopTime` | float | 2473 (553/1920) | range 0 .. 0.1; 0(2056), 0.1(417) |
| `IncReloadAmmoPerLoop` | int | 2473 (553/1920) | range 1 .. 1; 1(2473) |
| `IncReloadEndTime` | float | 2473 (553/1920) | range 0 .. 0.1; 0(2056), 0.1(417) |
| `IncReloadCancelWithShoot` | bool | 2473 (553/1920) | True=2473 |
| `WeaponSkin` | string | 2473 (553/1920) | `Default`(2413), `""`(59), `Prime01`(1) |
| `ProjectileVisualOffset` | vec3 | 2473 (553/1920) | X=0 Y=0 Z=0(2374); X=0 Y=0 Z=-50(97); X=0 Y=0 Z=-300(2) |
| `SpreadDecayDelay` | float | 2473 (553/1920) | range 0 .. 0; 0(2473) |
| `ReloadBeforeRecovery` | bool | 2473 (553/1920) | True=1725, False=748 |
| `3rdPersonWeaponModel` | string | 2473 (553/1920) | `Pistol`(2317), `None`(62), `M4`(48), `AK47`(40), `SMG`(4), `Six Shooter`(2) |
| `3rdPersonWeaponSkin` | string | 2473 (553/1920) | `Default`(2473) |
| `ParticleMuzzleFlash` | string | 2473 (553/1920) | `None`(2421), `Stud Gun`(21), `Bullet`(16), `""`(9), `Rifle`(4), `Surge Pistols`(2) |
| `ParticleWallImpact` | string | 2473 (553/1920) | `None`(2108), `Gunshot`(290), `Flare`(54), `""`(10), `Spark`(8), `Fission Dealer`(3) |
| `ParticleBodyImpact` | string | 2473 (553/1920) | `None`(1917), `Flare`(469), `Blood`(58), `Beam`(13), `""`(9), `Gunshot`(6), `Spark`(1) |
| `ParticleProjectileTrail` | string | 2473 (553/1920) | `None`(2333), `""`(107), `Squares`(25), `Spike A`(6), `Circles`(2) |
| `ParticleHitscanTrace` | string | 2473 (553/1920) | `None`(1724), `Tracer`(690), `Bullet`(26), `Beam`(23), `""`(9), `Rifle`(1) |
| `ParticleMuzzleFlashScale` | float | 2473 (553/1920) | range 0.1 .. 30; 11 distinct |
| `ParticleWallImpactScale` | float | 2473 (553/1920) | range 0.1 .. 30; 1(2343), 0.5(91), 4(26), 0.1(10), 30(2), 0.75(1) |
| `ParticleBodyImpactScale` | float | 2473 (553/1920) | range 0.1 .. 30; 1(2305), 0.1(96), 4(26), 0.3(21), 3(18), 0.5(4), 30(2), 2(1) |
| `ParticleProjectileTrailScale` | float | 2473 (553/1920) | range 1e-05 .. 4; 1(2430), 4(26), 0.1(15), 3(1), 1e-05(1) |
| `ADSFOVScale` | string | 2736 (610/2126) | `Overwatch`(1518), `Quake/Source`(736), `Clamped Horizontal`(118), `Horizontal (16:9)`(100), `Valorant`(77), `Vertical (1:1)`(72), `Quake Champions`(55), `Horizontal (4:3)`(38), `Apex Legends`(19), `Custom`(2), `Fortnite Legacy`(1) |
| `ADSCustomFOVAspectX` | int | 2188 (499/1689) | range 16 .. 16; 16(2188) |
| `ADSCustomFOVAspectY` | int | 2188 (499/1689) | range 9 .. 9; 9(2188) |
| `ADSCustomFOVScale` | string | 2188 (499/1689) | `hML`(2188) |
| `ADSResetsCharge` | bool | 1762 (370/1392) | True=1686, False=76 |
| `ADSZoomInDuration` | float | 1803 (385/1418) | range 0 .. 10; 0(1698), 0.05(34), 1e-06(26), 0.1(18), 10(16), 0.15(6), 0.08(3), 0.2(2) |
| `ADSZoomOutDuration` | float | 1803 (385/1418) | range 0 .. 10; 0(1698), 0.05(34), 1e-06(26), 0.1(18), 10(16), 0.15(6), 0.12(3), 0.2(2) |
| `ADSFOVScaleString` | string | 1762 (370/1392) | `Quake/Source`(1705), `Valorant`(56), `Fortnite Legacy`(1) |
| `FullyAutomatic` | bool | 1762 (370/1392) | False=1762 |
| `DelayBeforePassiveCharge` | float | 1762 (370/1392) | range 0 .. 0; 0(1762) |
| `BaseChargeRecoilFactor` | float | 1762 (370/1392) | range 0 .. 0; 0(1762) |
| `AccelSpeedModifier` | float | 1509 (307/1202) | range 0 .. 1; 1(1338), 0(171) |
| `MaxSpeedModifier` | float | 1509 (307/1202) | range 0 .. 1.35; 1(1335), 0(171), 1.35(3) |
| `ADSZoomDelay` | float | 937 (225/712) | range 0 .. 10; 0(840), 0.05(54), 1e-06(19), 10(16), 0.15(8) |
| `HitscanVisualEffect` | string | 267 (57/210) | `None`(174), `Tracer`(89), `Beam`(4) |
| `WallParticleEffect` | string | 267 (57/210) | `None`(175), `Gunshot`(70), `Flare`(22) |
| `HitParticleEffect` | string | 267 (57/210) | `None`(157), `Flare`(78), `Blood`(30), `Gunshot`(2) |
| `ProjectileTrail` | string | 267 (57/210) | `None`(250), `Squares`(15), `Circles`(2) |
| `PBS1` | num-list | 52 (12/40) | num-list; lengths seen: 2 |
| `PBS2` | num-list | 52 (12/40) | num-list; lengths seen: 2 |
| `PBS3` | num-list | 52 (12/40) | num-list; lengths seen: 2 |
| `PBS4` | num-list | 50 (12/38) | num-list; lengths seen: 2 |
| `PBS5` | num-list | 45 (9/36) | num-list; lengths seen: 2 |
| `PBS6` | num-list | 45 (9/36) | num-list; lengths seen: 2 |
| `PBS7` | num-list | 45 (9/36) | num-list; lengths seen: 2 |
| `PBS8` | num-list | 45 (9/36) | num-list; lengths seen: 2 |
| `PBS9` | num-list | 45 (9/36) | num-list; lengths seen: 2 |
| `PBS10` | num-list | 3 (3/0) | num-list; lengths seen: 2 |
| `PBS11` | num-list | 3 (3/0) | num-list; lengths seen: 2 |
| `PBS12` | num-list | 3 (3/0) | num-list; lengths seen: 2 |
| `PBS13` | num-list | 3 (3/0) | num-list; lengths seen: 2 |
| `PBS14` | num-list | 3 (3/0) | num-list; lengths seen: 2 |
| `PBS15` | num-list | 3 (3/0) | num-list; lengths seen: 2 |
| `ADSZoomFactor` | float | 23 (10/13) | range 0.495 .. 1; 0.7(13), 0.5(4), 1(2), 0.495146(2), 0.495(2) |
| `PSR0` | num-list | 13 (3/10) | num-list; lengths seen: 2 |
| `PSR1` | num-list | 13 (3/10) | num-list; lengths seen: 2 |
| `PSR2` | num-list | 13 (3/10) | num-list; lengths seen: 2 |
| `PSR3` | num-list | 13 (3/10) | num-list; lengths seen: 2 |
| `PSR4` | num-list | 13 (3/10) | num-list; lengths seen: 2 |
| `PSR5` | num-list | 13 (3/10) | num-list; lengths seen: 2 |
| `PSR6` | num-list | 13 (3/10) | num-list; lengths seen: 2 |
| `PSR7` | num-list | 13 (3/10) | num-list; lengths seen: 2 |
| `PSR8` | num-list | 13 (3/10) | num-list; lengths seen: 2 |
| `PSR9` | num-list | 12 (3/9) | num-list; lengths seen: 2 |
| `PSR10` | num-list | 12 (3/9) | num-list; lengths seen: 2 |
| `PSR11` | num-list | 12 (3/9) | num-list; lengths seen: 2 |
| `PSR12` | num-list | 12 (3/9) | num-list; lengths seen: 2 |
| `PSR13` | num-list | 12 (3/9) | num-list; lengths seen: 2 |
| `PSR14` | num-list | 12 (3/9) | num-list; lengths seen: 2 |
| `PSR15` | num-list | 12 (3/9) | num-list; lengths seen: 2 |
| `PSR16` | num-list | 12 (3/9) | num-list; lengths seen: 2 |
| `PSR17` | num-list | 12 (3/9) | num-list; lengths seen: 2 |
| `PSR18` | num-list | 12 (3/9) | num-list; lengths seen: 2 |
| `PSR19` | num-list | 12 (3/9) | num-list; lengths seen: 2 |
| `PSR20` | num-list | 12 (3/9) | num-list; lengths seen: 2 |
| `PSR21` | num-list | 12 (3/9) | num-list; lengths seen: 2 |
| `PSR22` | num-list | 12 (3/9) | num-list; lengths seen: 2 |
| `PSR23` | num-list | 12 (3/9) | num-list; lengths seen: 2 |
| `PSR24` | num-list | 12 (3/9) | num-list; lengths seen: 2 |
| `PSR25` | num-list | 10 (3/7) | num-list; lengths seen: 2 |
| `PSR26` | num-list | 10 (3/7) | num-list; lengths seen: 2 |
| `PSR27` | num-list | 10 (3/7) | num-list; lengths seen: 2 |
| `PSR28` | num-list | 10 (3/7) | num-list; lengths seen: 2 |
| `PSR29` | num-list | 10 (3/7) | num-list; lengths seen: 2 |

### `[Weapon Ability Profile]` — 98 sections installed / 300 workshop, 30 distinct keys

**Weapon Ability Profile keys**

| Key | Type | Occurrences (inst/ws) | Observed values / range |
|---|---|---|---|
| `Name` | string | 398 (98/300) | 16 distinct; e.g. `Self Destruct 250ms`, `Self Destruct 400ms`, `Self Destruct 500ms`, `Self Destruct 350ms` |
| `MaxCharges` | float | 398 (98/300) | range 1 .. 1; 1(398) |
| `ChargesOnSpawn` | float | 220 (65/155) | range 0 .. 1; 1(219), 0(1) |
| `ChargeTimer` | float | 398 (98/300) | range 0.01 .. 600; 16 distinct |
| `ChargesRefundedOnKill` | float | 398 (98/300) | range 0 .. 1; 0(397), 1(1) |
| `DelayAfterUse` | float | 398 (98/300) | range 0 .. 0.5; 0(387), 0.01(7), 0.5(2), 0.001(1), 0.1(1) |
| `FullyAuto` | bool | 398 (98/300) | True=387, False=11 |
| `AIUseInCombat` | bool | 398 (98/300) | True=398 |
| `AIUseOutOfCombat` | bool | 398 (98/300) | True=359, False=39 |
| `AIUseOnGround` | bool | 398 (98/300) | True=398 |
| `AIUseInAir` | bool | 398 (98/300) | True=398 |
| `AIReuseTimer` | float | 398 (98/300) | range 0.0001 .. 1; 0.01(350), 1(39), 0.0001(7), 0.1(2) |
| `AIMinSelfHealth` | float | 398 (98/300) | range 0 .. 100; 0(379), 100(18), 50(1) |
| `AIMaxSelfHealth` | float | 398 (98/300) | range 50 .. 100; 100(378), 51(18), 50(1), 99(1) |
| `AIMinTargHealth` | float | 398 (98/300) | range 0 .. 0; 0(398) |
| `AIMaxTargHealth` | float | 398 (98/300) | range 100 .. 100; 100(398) |
| `AIMinTargDist` | float | 398 (98/300) | range 0 .. 7000; 0(361), 4000(17), 7000(17), 2000(1), 5000(1), 1(1) |
| `AIMaxTargDist` | float | 398 (98/300) | range 500 .. 1000000; 900000(350), 10000(18), 7000(17), 200000(7), 500(2), 1000000(2), 5000(1), 99999(1) |
| `AIMaxTargFOV` | float | 398 (98/300) | range 10 .. 360; 360(360), 10(36), 15(2) |
| `AIDamageReaction` | bool | 398 (98/300) | False=397, True=1 |
| `AIDamageReactionIgnoreChance` | float | 398 (98/300) | range 0 .. 0; 0(398) |
| `AIDamageReactionMinDelay` | float | 398 (98/300) | range 0 .. 0.125; 0.125(395), 0(2), 0.01(1) |
| `AIDamageReactionMaxDelay` | float | 398 (98/300) | range 0 .. 0.25; 0.25(395), 0(2), 0.01(1) |
| `AIDamageReactionCooldown` | float | 398 (98/300) | range 0.1 .. 10; 1(396), 0.1(1), 10(1) |
| `AIDamageReactionThreshold` | float | 398 (98/300) | range 0 .. 1; 0(397), 1(1) |
| `AIDamageReactionResetTimer` | float | 398 (98/300) | range 0.1 .. 1; 0.1(395), 1(3) |
| `WeaponProfile` | string | 398 (98/300) | 20 distinct; e.g. `explode250ms`, `explode400ms`, `explode500ms`, `explode350ms` |
| `BlockAttackTimer` | float | 398 (98/300) | range 0 .. 0; 0(398) |
| `AbilityBlockedWhenAttacking` | bool | 398 (98/300) | False=391, True=7 |
| `AmmoPerShot` | int | 398 (98/300) | range 0 .. 1; 0(397), 1(1) |

### `[Movement Ability Profile]` — 52 sections installed / 212 workshop, 47 distinct keys

**Movement Ability Profile keys**

| Key | Type | Occurrences (inst/ws) | Observed values / range |
|---|---|---|---|
| `Name` | string | 264 (52/212) | 54 distinct; e.g. `Approach`, `ground jump`, `Blink`, `Dash` |
| `MaxCharges` | float | 264 (52/212) | range 1 .. 100; 1(195), 2(33), 3(18), 100(14), 10(4) |
| `ChargeTimer` | float | 264 (52/212) | range 0.0001 .. 60; 25 distinct |
| `ChargesRefundedOnKill` | float | 264 (52/212) | range 0 .. 1; 0(234), 1(30) |
| `DelayAfterUse` | float | 264 (52/212) | range 0 .. 9; 20 distinct |
| `FullyAuto` | bool | 264 (52/212) | False=239, True=25 |
| `AbilityDuration` | float | 264 (52/212) | range 0 .. 1; 22 distinct |
| `LockDirectionForDuration` | bool | 264 (52/212) | True=184, False=80 |
| `NegateGravityForDuration` | bool | 264 (52/212) | True=179, False=85 |
| `MainVelocity` | float | 264 (52/212) | range -10000 .. 30000; 52 distinct |
| `MainVelocityCanGoVertical` | bool | 264 (52/212) | False=141, True=123 |
| `MainVelocitySetToMovementKeys` | bool | 264 (52/212) | True=171, False=93 |
| `UpVelocity` | float | 264 (52/212) | range -10000 .. 10000; 28 distinct |
| `EndVelocityFactor` | float | 264 (52/212) | range 0 .. 2; 13 distinct |
| `Hurtbox` | bool | 264 (52/212) | False=253, True=11 |
| `HurtboxRadius` | float | 264 (52/212) | range 50 .. 300; 50(223), 300(25), 100(16) |
| `HurtboxDamage` | float | 264 (52/212) | range 0 .. 100; 50(245), 1(16), 0(2), 100(1) |
| `HurtboxGroundKnockbackFactor` | float | 264 (52/212) | range 0 .. 1; 1(248), 0(16) |
| `HurtboxAirKnockbackFactor` | float | 264 (52/212) | range 0 .. 1; 1(248), 0(16) |
| `AbilityBlocksTurning` | bool | 264 (52/212) | False=245, True=19 |
| `AbilityBlocksMovement` | bool | 264 (52/212) | True=161, False=103 |
| `AbilityBlocksAttack` | bool | 264 (52/212) | False=236, True=28 |
| `AttackCancelsAbility` | bool | 264 (52/212) | False=264 |
| `AbilityReloadsWeapon` | bool | 264 (52/212) | False=260, True=4 |
| `HealthRestore` | float | 264 (52/212) | range -100 .. 0; 0(238), -20(10), -48(10), -40(4), -5(1), -100(1) |
| `AIUseInCombat` | bool | 264 (52/212) | True=248, False=16 |
| `AIUseOutOfCombat` | bool | 264 (52/212) | False=192, True=72 |
| `AIUseOnGround` | bool | 264 (52/212) | True=248, False=16 |
| `AIUseInAir` | bool | 264 (52/212) | True=196, False=68 |
| `AIReuseTimer` | float | 264 (52/212) | range 0.001 .. 10; 12 distinct |
| `AIMinSelfHealth` | float | 264 (52/212) | range 0 .. 0; 0(264) |
| `AIMaxSelfHealth` | float | 264 (52/212) | range 50 .. 100; 100(225), 50(20), 90(11), 99(5), 95(3) |
| `AIMinTargHealth` | float | 264 (52/212) | range 0 .. 0; 0(264) |
| `AIMaxTargHealth` | float | 264 (52/212) | range 25 .. 100; 100(260), 25(4) |
| `AIMinTargDist` | float | 264 (52/212) | range 0 .. 2000; 0(194), 1500(34), 2000(33), 1750(2), 1000(1) |
| `AIMaxTargDist` | float | 264 (52/212) | range 10 .. 1000000; 1000000(122), 10000(45), 20000(32), 2000(19), 1000(17), 1750(10), 10(9), 4000(5), 100000(5) |
| `AIMaxTargFOV` | float | 264 (52/212) | range 1 .. 360; 360(121), 15(40), 1(33), 180(22), 10(18), 60(15), 30(10), 45(4), 2(1) |
| `AIDamageReaction` | bool | 264 (52/212) | False=185, True=79 |
| `AIDamageReactionIgnoreChance` | float | 264 (52/212) | range 0 .. 0.75; 0(201), 0.75(58), 0.25(2), 0.2(2), 0.7(1) |
| `AIDamageReactionMinDelay` | float | 264 (52/212) | range 0 .. 0.25; 0.125(203), 0.01(35), 0(22), 0.25(2), 0.2(1), 0.15(1) |
| `AIDamageReactionMaxDelay` | float | 264 (52/212) | range 0 .. 1; 0.25(203), 0.01(35), 0(18), 0.44(2), 1(2), 0.1(2), 0.2(1), 0.3(1) |
| `AIDamageReactionCooldown` | float | 264 (52/212) | range 0.001 .. 10; 1(205), 0.01(23), 0.001(12), 10(12), 0.25(5), 0.1(4), 0.125(1), 0.2(1), 0.7(1) |
| `AIDamageReactionThreshold` | float | 264 (52/212) | range 0 .. 300; 12 distinct |
| `AIDamageReactionResetTimer` | float | 264 (52/212) | range 0.001 .. 1; 0.1(147), 1(63), 0.01(35), 0.001(13), 0.25(5), 0.2(1) |
| `ChargesOnSpawn` | float | 214 (35/179) | range 0 .. 100; 1(124), 0(44), 2(24), 100(11), 0.01(4), 10(4), 3(2), 0.95(1) |
| `CancelDashOnGreaterThan45Collisions` | bool | 169 (28/141) | False=168, True=1 |
| `CancelDashVelocityFactor` | float | 169 (28/141) | range 1 .. 1; 1(169) |

### `[Melee Ability Profile]` — 65 sections installed / 240 workshop, 38 distinct keys

**Melee Ability Profile keys**

| Key | Type | Occurrences (inst/ws) | Observed values / range |
|---|---|---|---|
| `Name` | string | 305 (65/240) | 22 distinct; e.g. `Repel Up`, `Repel Down`, `knockback 2`, `knockback 3` |
| `MaxCharges` | float | 305 (65/240) | range 1 .. 100; 1(292), 100(11), 2(2) |
| `ChargesOnSpawn` | float | 300 (63/237) | range 0 .. 100; 1(286), 100(10), 2(2), 0(2) |
| `ChargeTimer` | float | 305 (65/240) | range 1e-05 .. 2.98; 0.01(217), 0.02(38), 0.1(17), 0.25(12), 1e-05(12), 0.001(5), 1(2), 2.98(2) |
| `ChargesRefundedOnKill` | float | 305 (65/240) | range 0 .. 1; 0(302), 1(3) |
| `DelayAfterUse` | float | 305 (65/240) | range 0 .. 600; 13 distinct |
| `AIUseInCombat` | bool | 305 (65/240) | True=305 |
| `AIUseOutOfCombat` | bool | 305 (65/240) | True=299, False=6 |
| `AIUseOnGround` | bool | 305 (65/240) | True=305 |
| `AIUseInAir` | bool | 305 (65/240) | True=305 |
| `AIReuseTimer` | float | 305 (65/240) | range 1e-05 .. 1; 0.01(225), 0.05(57), 0.25(9), 1(7), 1e-05(3), 0.001(2), 0.1(1), 0.0001(1) |
| `AIMinSelfHealth` | float | 305 (65/240) | range 0 .. 0; 0(305) |
| `AIMaxSelfHealth` | float | 305 (65/240) | range 100 .. 100; 100(305) |
| `AIMinTargHealth` | float | 305 (65/240) | range 0 .. 0; 0(305) |
| `AIMaxTargHealth` | float | 305 (65/240) | range 100 .. 100; 100(305) |
| `AIMinTargDist` | float | 305 (65/240) | range 0 .. 0; 0(305) |
| `AIMaxTargDist` | float | 305 (65/240) | range 500 .. 1000000; 1000000(216), 80000(57), 200000(25), 600(3), 2000(2), 500(2) |
| `AIMaxTargFOV` | float | 305 (65/240) | range 0.1 .. 360; 360(279), 0.1(20), 15(6) |
| `AIDamageReaction` | bool | 305 (65/240) | False=286, True=19 |
| `AIDamageReactionIgnoreChance` | float | 305 (65/240) | range 0 .. 0; 0(305) |
| `AIDamageReactionMinDelay` | float | 305 (65/240) | range 1e-05 .. 0.125; 0.125(287), 1e-05(18) |
| `AIDamageReactionMaxDelay` | float | 305 (65/240) | range 1e-05 .. 0.25; 0.25(287), 1e-05(18) |
| `AIDamageReactionCooldown` | float | 305 (65/240) | range 1e-05 .. 1; 1(288), 1e-05(17) |
| `AIDamageReactionThreshold` | float | 305 (65/240) | range 0 .. 0; 0(305) |
| `AIDamageReactionResetTimer` | float | 305 (65/240) | range 1e-05 .. 0.1; 0.1(288), 1e-05(17) |
| `AbilityDuration` | float | 305 (65/240) | range 1e-05 .. 1; 0.01(242), 0.02(38), 0.25(9), 0.001(5), 0.15(4), 1e-05(3), 0.1(1), 0.2(1), 0.0001(1), 1(1) |
| `HurtboxRadius` | float | 305 (65/240) | range 80 .. 4000; 20 distinct |
| `HurtboxDamage` | float | 305 (65/240) | range 0 .. 10000; 0(280), 99(17), 1(3), 30(2), 0.1(1), 10(1), 10000(1) |
| `HurtboxGroundKnockbackFactor` | float | 305 (65/240) | range 0 .. 50; 1(214), 0(90), 50(1) |
| `HurtboxAirKnockbackFactor` | float | 305 (65/240) | range 0 .. 1; 1(214), 0(91) |
| `FullyAuto` | bool | 305 (65/240) | True=292, False=13 |
| `BlockAttackTimer` | float | 305 (65/240) | range 0 .. 0.5; 0(302), 0.5(3) |
| `AbilityBlockedWhenAttacking` | bool | 305 (65/240) | False=305 |
| `AmmoPerShot` | int | 305 (65/240) | range 0 .. 1; 0(304), 1(1) |
| `FlatKnockbackHorizontal` | float | 305 (65/240) | range 0 .. 100000; 18 distinct |
| `FlatKnockbackVertical` | float | 305 (65/240) | range -2000 .. 2500; 51 distinct |
| `FlatKnockbackHorizontalMin` | float | 305 (65/240) | range -1500 .. 100000; 19 distinct |
| `FlatKnockbackVerticalMin` | float | 305 (65/240) | range -2000 .. 2000; 51 distinct |

### `[Sprint Ability Profile]` — 9 sections installed / 15 workshop, 36 distinct keys

**Sprint Ability Profile keys**

| Key | Type | Occurrences (inst/ws) | Observed values / range |
|---|---|---|---|
| `Name` | string | 24 (9/15) | `Run`(8), `rasp_css_fst1`(5), `rasp_css_slw3`(3), `rasp_css_slw2`(3), `rasp_css_blink`(2), `rasp_css_fst1_goated`(2), `rasp_css_slw1`(1) |
| `MaxCharges` | float | 24 (9/15) | range 1 .. 25; 1(18), 25(2), 12(2), 2(1), 4(1) |
| `ChargeTimer` | float | 24 (9/15) | range 0.001 .. 60; 0.25(11), 0.001(5), 0.05(4), 7(2), 0.125(1), 60(1) |
| `ChargesRefundedOnKill` | float | 24 (9/15) | range 0 .. 0; 0(24) |
| `DelayAfterUse` | float | 24 (9/15) | range 0.1 .. 12; 0.6(11), 1(4), 0.1(4), 5(2), 0.3(1), 0.5(1), 12(1) |
| `FullyAuto` | bool | 24 (9/15) | False=24 |
| `AbilityDuration` | float | 24 (9/15) | range 0 .. 6; 0.325(9), 0.05(6), 0.025(2), 5(2), 0.55(2), 0.1625(1), 0(1), 6(1) |
| `BlockAttackWhileSprinting` | bool | 24 (9/15) | False=24 |
| `AbilityBlockedWhenAttacking` | bool | 24 (9/15) | False=22, True=2 |
| `SpeedModifier` | float | 24 (9/15) | range 0.45 .. 500; 11 distinct |
| `45DegreeSprint` | bool | 24 (9/15) | False=16, True=8 |
| `90DegreeSprint` | bool | 24 (9/15) | False=17, True=7 |
| `135DegreeSprint` | bool | 24 (9/15) | False=17, True=7 |
| `180DegreeSprint` | bool | 24 (9/15) | False=17, True=7 |
| `TapToSprint` | bool | 24 (9/15) | False=23, True=1 |
| `Block45DegreesWhenSprinting` | bool | 24 (9/15) | False=24 |
| `AIUseInCombat` | bool | 24 (9/15) | True=24 |
| `AIUseOutOfCombat` | bool | 24 (9/15) | True=17, False=7 |
| `AIUseOnGround` | bool | 24 (9/15) | True=24 |
| `AIUseInAir` | bool | 24 (9/15) | True=23, False=1 |
| `AIReuseTimer` | float | 24 (9/15) | range 0.1 .. 12; 0.6(11), 3(4), 0.1(4), 1(3), 0.3(1), 12(1) |
| `AIMinSelfHealth` | float | 24 (9/15) | range 0 .. 0; 0(24) |
| `AIMaxSelfHealth` | float | 24 (9/15) | range 100 .. 100; 100(24) |
| `AIMinTargHealth` | float | 24 (9/15) | range 0 .. 0; 0(24) |
| `AIMaxTargHealth` | float | 24 (9/15) | range 100 .. 100; 100(24) |
| `AIMinTargDist` | float | 24 (9/15) | range 0 .. 0; 0(24) |
| `AIMaxTargDist` | float | 24 (9/15) | range 1000 .. 999999; 20000(20), 999999(2), 2000(1), 1000(1) |
| `AIMaxTargFOV` | float | 24 (9/15) | range 15 .. 360; 360(17), 180(4), 15(3) |
| `AIDamageReaction` | bool | 24 (9/15) | True=23, False=1 |
| `AIDamageReactionIgnoreChance` | float | 24 (9/15) | range 0 .. 0.5; 0.5(11), 0(8), 0.25(3), 0.15(2) |
| `AIDamageReactionMinDelay` | float | 24 (9/15) | range 0.05 .. 0.125; 0.125(14), 0.1(5), 0.05(4), 0.115(1) |
| `AIDamageReactionMaxDelay` | float | 24 (9/15) | range 0.125 .. 0.25; 0.125(11), 0.175(5), 0.15(4), 0.25(3), 0.16(1) |
| `AIDamageReactionCooldown` | float | 24 (9/15) | range 0.1 .. 1; 0.25(11), 0.3(4), 1(4), 0.1(2), 0.15(2), 0.175(1) |
| `AIDamageReactionThreshold` | float | 24 (9/15) | range 0 .. 3; 0(23), 3(1) |
| `AIDamageReactionResetTimer` | float | 24 (9/15) | range 0.05 .. 0.9; 0.25(11), 0.1(5), 0.05(4), 0.075(2), 0.175(1), 0.9(1) |
| `ChargesOnSpawn` | float | 20 (7/13) | range 1 .. 25; 1(14), 25(2), 12(2), 2(1), 4(1) |
