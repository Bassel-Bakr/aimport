# KovaaKs shipping exe — decompilation findings (partial)

Target: `ghidra/input/FPSAimTrainer-Win64-Shipping.exe` (UE4.27 shipping, 88.2 MB), Ghidra 12.1.4 project
`D:\Projects\aimbeast-reverse-engineer\ghidra\KovaaKs`. All addresses are image VAs. This pass was time-boxed;
every item carries a confidence label. Labels: **confirmed** = read directly in decompiled code;
**inferred** = follows from code shape/nearby evidence but not fully traced; **unresolved** = not settled.

The `.sce` format is a line-oriented `Key=Value` map with sections (`[Map Data]`, ...), joined with CRLF
and saved with `.sce` extension.

---

## 1. `.sce` save (writer) — confirmed

### 1.1 File pipeline

- `FUN_14130dfd0` — save entry. Builds a filename with literal `".sce"` (`0x144120a7c`, len 5), joins the line array
  with `DAT_143e088a8` = `L"\r\n"`, writes via `FUN_1412f5f80`, and gets the line list from `FUN_141366100`.
  Caller: `FUN_14159f860`.
- `FUN_141366100(param_1_out_lines, param_2_ScenarioProfileNative, param_3)` — top-level assembler.
  Append order to `param_1` (as decompiled; **this call order does not match the emitted on-disk line
  order** — see the correction box after the list):
  1. `local_68` ← `FUN_141320d40(&local_res20=param_2, &local_68)` — ChallengeProfile block (§1.2)
  2. `local_78` ← `FUN_14131c590(&local_128=param_2, &local_78)` — header/meta lines; `FUN_141366100` then appends
     into `local_78`: `PlayerCharacters` (array `param_2+0x20` via `FUN_14136d140`), `BotCharacters`
     (`param_2+0x30`), `IsChallenge` (bool `param_2+0xa0`), `OvershotProtectionTimer` (float `param_2+0xa4`).
     (Where `Name` is emitted was not re-verified this pass; earlier notes place `Name` FString at `+0x00`.)
  3. `GameVersion` ← `FUN_141244cc0(&local_128, 1)` (see §1.4)
  4. `ScenarioVersion` ← field `param_2+0x2c8` (`char`): `1` → `"Initial"`, otherwise `"Invalid"` (EScenarioFeatureVersion)
  5. 11 sub-profile blocks from `param_2+0x40, +0x50, +0x60, +0x70, +0x80, +0x90, +0x1f8, +0x208, +0x218, +0x228, +0x238`
     via `FUN_1413115f0, FUN_1413118b0, FUN_141311b70, FUN_141311e30, FUN_141312120, FUN_1413131d0, FUN_1413126d0,
     FUN_141312f10, FUN_141312410, FUN_141312990, FUN_141312c50` (contents not analyzed this pass)
  6. `"[Map Data]"` literal header, then raw lines appended from `param_2+0x188` (FString).

> **Order correction (verified against the corpus)**: the decompiled append sequence above puts the
> ChallengeProfile block (`local_68`) before the metadata block (`local_78`), but every real `.sce`
> file does the reverse. All 1,885 real files start with `Name`, `PlayerCharacters`, `BotCharacters`,
> `IsChallenge`, then `OvershotProtectionTimer`, then the ChallengeProfile block (§1.2, starting at
> `Timelimit`, with the 33 scoring keys between `BotTeams` and `MapName`), followed by the
> adaptive-difficulty/meta keys, `AimTypeTag`…`DifficultyTag`, `SearchTags`, `Description`,
> `GameVersion`, `ScenarioVersion`. How `FUN_141366100`'s two line arrays are reordered/merged into
> that emitted order is **unresolved**; writers must follow the observed file order, not the append
> order above.

### 1.2 ChallengeProfileNative block — `FUN_141320d40` (writer)

Emits key lines in this exact order. `FUN_1413229a0(&local_res10, local_58)` is called first to build the scoring
lines, which are appended to the output array via `FUN_141310c30(param_2, local_58)` **immediately after `BotTeams`
and before `MapName`**:

```
Timelimit, PlayerProfile, AddedBots, PlayerMaxLives, BotMaxLives, PlayerTeam, BotTeams,
<33 scoring keys from FUN_1413229a0, §1.3>,
MapName, MapScale, BlockProjectilePredictors, BlockCheats, InvinciblePlayer, InvincibleBots, Timescale,
BlockHealthbars, TimeRefilledByKill, BlockHitMarkers, BlockHitSounds, BlockMissSounds, BlockFCT,
LockFOVRange, LockedFOVMin, LockedFOVMax, LockedFOVScale, EndChallengeAfterKills, EndChallengeAfterDamage,
ForceParticleEffectsOn
```

After `ForceParticleEffectsOn`, the writer appends extra lines converted from field `*param_1+0x1c8` via
`FUN_140ecf5b0` + `FUN_14088c0a0` (key/semantics of `+0x1c8` not identified; **unresolved**).
(Reader order for the 27 keys matches this list.)

Field offsets relative to `ScenarioProfileNative` base (`*param_1` in the writer):

| Field | Off | Type |
|---|---|---|
| Timelimit | 0xa8 | float |
| PlayerProfile | 0xb0 | FString |
| AddedBots | 0xc0 | TArray\<FString\> (stride 0x10) |
| PlayerMaxLives | 0xd0 | int32 |
| BotMaxLives | ~0xd8 (helper) | array/int (via helper; exact type unresolved) |
| PlayerTeam | 0xe8 | int32 |
| BotTeams | 0xf0 | array (helper `FUN_14136ced0`) |
| ScoringProfile | 0x100 | struct (see §1.3) |
| MapName | 0x170 | FString |
| MapScale | 0x180 | float |
| Map Data body | 0x188 | FString |
| BlockProjectilePredictors | 0x198 | bool |
| BlockCheats | 0x199 | bool |
| InvinciblePlayer | 0x19a | bool |
| InvincibleBots | 0x19b | bool |
| Timescale | 0x19c | float |
| BlockHealthbars | 0x1a0 | bool |
| TimeRefilledByKill | 0x1a4 | float |
| BlockHitMarkers | 0x1a8 | bool |
| BlockHitSounds | 0x1a9 | bool |
| BlockMissSounds | 0x1aa | bool |
| BlockFCT | 0x1ab | bool |
| LockFOVRange | 0x1ac | bool |
| LockedFOVMin | 0x1b0 | float |
| LockedFOVMax | 0x1b4 | float |
| LockedFOVScale | 0x1b8 | byte enum |
| EndChallengeAfterKills | 0x1bc | int32 |
| EndChallengeAfterDamage | 0x1c0 | float/int |
| ForceParticleEffectsOn | 0x1c4 | bool |
| unknown extra lines | 0x1c8 | container (helper) |

### 1.3 ScoringProfile block — `FUN_1413229a0` (writer) = `FUN_141319610` (reader)

Both writer and reader use exactly this 33-key order:

```
ScoreToWin, ScorePerDamage, ScorePerHit, ScorePerKill, ScorePerMidairDirect, ScorePerAnyDirect,
ScoreLossPerDamageTaken, ScoreLossPerDeath, ScoreLossPerMidairDirected, ScoreLossPerAnyDirected,
ScoreMultAccuracy, ScoreMultDamageEfficiency, ScoreMultKillEfficiency, ScorePerTime, ScorePerDistance,
MBSEnable, MBSTime1, MBSTime2, MBSTime3, MBSTime1Mult, MBSTime2Mult, MBSTime3Mult, MBSFBInstead,
MBSRequireEnemyAlive, MaxDistanceTraveledScore, MaxMBSScore, DistanceScoreCondition,
DistScoreCondAcceptTime, ScoreLossPerMiss, ScoreLossPerReload, MultSqrtAcc, MultSqrtDamageEff, EnableOverDamage
```

Offsets relative to `ScenarioProfileNative` base (writer) = scoring-relative + 0x100; reader reads defaults from
`source_base + 0xa68 + rel` where `source_base = ScenarioProfileNative − 0x968`:

| Key | Abs off | Rel | Type |
|---|---|---|---|
| ScoreToWin | 0x100 | 0x00 | float |
| ScorePerDamage | 0x104 | 0x04 | float |
| ScorePerHit | 0x108 | 0x08 | float |
| ScorePerKill | 0x10c | 0x0c | float |
| ScorePerMidairDirect | 0x110 | 0x10 | float |
| ScorePerAnyDirect | 0x114 | 0x14 | float |
| ScoreLossPerDamageTaken | 0x118 | 0x18 | float |
| ScoreLossPerDeath | 0x11c | 0x1c | float |
| ScoreLossPerMidairDirected | 0x120 | 0x20 | float |
| ScoreLossPerAnyDirected | 0x124 | 0x24 | float |
| ScoreMultAccuracy | 0x128 | 0x28 | bool |
| ScoreMultDamageEfficiency | 0x129 | 0x29 | bool |
| ScoreMultKillEfficiency | 0x12a | 0x2a | bool |
| ScorePerTime | 0x12c | 0x2c | float |
| ScorePerDistance | 0x130 | 0x30 | float |
| MBSEnable | 0x134 | 0x34 | bool |
| MBSTime1 | 0x138 | 0x38 | float |
| MBSTime2 | 0x13c | 0x3c | float |
| MBSTime3 | 0x140 | 0x40 | float |
| MBSTime1Mult | 0x144 | 0x44 | float |
| MBSTime2Mult | 0x148 | 0x48 | float |
| MBSTime3Mult | 0x14c | 0x4c | float |
| MBSFBInstead | 0x150 | 0x50 | bool |
| MBSRequireEnemyAlive | 0x151 | 0x51 | bool |
| MaxDistanceTraveledScore | 0x154 | 0x54 | float |
| MaxMBSScore | 0x158 | 0x58 | float |
| DistanceScoreCondition | 0x15c | 0x5c | byte enum |
| DistScoreCondAcceptTime | 0x160 | 0x60 | float |
| ScoreLossPerMiss | 0x164 | 0x64 | float |
| ScoreLossPerReload | 0x168 | 0x68 | float |
| MultSqrtAcc | 0x16c | 0x6c | bool |
| MultSqrtDamageEff | 0x16d | 0x6d | bool |
| EnableOverDamage | 0x16e | 0x6e | bool |

### 1.4 `GameVersion` — `FUN_141244cc0` — confirmed

```c
FUN_14160e480(out, L"%d.%d.%d", 3, 9, 10);   // -> "3.9.10"
if (param_2 != 0) return out;                // writer calls with param_2 = 1
// param_2 == 0: append ".<buildstamp>"
FUN_14160e480(out, L"%s.%s", out, "2026-09-28-11-58-12-6935f347dcca");
```
So files written by this build carry `GameVersion=3.9.10` (the build stamp variant is built only when `param_2 == 0`).

---

## 2. `.sce` load (reader) — confirmed

### 2.1 Call graph

- `FUN_141353cb0` — load/copy orchestrator (callers `FUN_1413d64f0`, `FUN_141309260`). Initializes several local
  structs, then calls in order:
  `FUN_141353240(&local_328, param_3, param_2)` (top-level/meta keys: `PlayerCharacters`, `BotCharacters`,
  `IsChallenge`, `OvershotProtectionTimer`, ...), `FUN_1413548d0(&local_328, param_3, param_4)`,
  `FUN_14133fcc0`, `FUN_140ed08c0`, `FUN_1413151a0(param_1, &local_328)`.
- `FUN_14131ae60` — ChallengeProfile reader (30.5k chars). Caller: `FUN_141353240`.
- `FUN_141319610` — ScoringProfile reader (28k chars).

### 2.2 Map lookup semantics (all readers)

The file lines are parsed into a `TMap<FString,FString>` (`param_1`). Lookup helper (`FUN_1407d9620`, using hash
`FUN_1407bd110` and compare `FUN_141624890`). Every key block follows this pattern:

```
default = source_struct[offset]           // value currently in the destination/source struct
if (key found in map) { parse value; store into output[out_offset]; }   // else keep default
```

- `FUN_14131ae60` source base = `param_1[2]` (offsets `0xa10 + (field - 0xa8)`, i.e. ScenarioProfileNative − 0x968);
  output `param_2` base is `Timelimit` (PlayerMaxLives out `+0x28`, MapScale out `+0xd8`,
  BlockProjectilePredictors out `+0xf0`, EndChallengeAfterKills `+0x114`, EndChallengeAfterDamage `+0x118`).
- `FUN_141319610` source base = `param_1[1]`, scoring defaults at `0xa68..0xad6`; output stored directly at
  `param_2 + rel` (e.g. ScoreToWin: `_wtof` then `*param_2 = fVar15`).
- **No clamping / range validation / NaN handling in the readers** (confirmed): decompiled reader bodies use
  `_wtof`/`_wtoi`/helpers and store directly; no `fmin`/`fmax`/`_isnan` calls; no conditional comparisons on parsed
  numbers other than helper array/string internals. (Any clamping must happen outside these readers — see §5.)

### 2.3 Value parsing helpers — confirmed

| Helper | Behavior |
|---|---|
| `FUN_14133e9e0(map, key, default)` | float: returns `default` if key absent; if present `_wtof(value)` cast to float (empty string → `_wtof(L"")` = 0.0). No clamp/NaN check. |
| `FUN_14133bc50(map, out_bool)` | bool: returns 0 if key absent; present: `L"true"` → 1, `L"false"` → 0, otherwise `FUN_141610240(value)` (numeric/non-zero test). Caller stores only when return != 0. |
| `FUN_14133ed30(...)` | int array: splits value into elements, `_wtoi` each element into a `TArray<int32>`. |
| `FUN_14133f8f0(...)` | string array (used e.g. for `AddedBots`/`BotTeams`/string lists). |
| `_wtoi` / `_wtof` (inline) | scalar ints and floats; empty string → 0. |

Key lookup is order-independent (map), so reader key order matching the writer is incidental.

---

## 3. Runtime scoring access (getters) — confirmed (partial)

Getters registered in the table around `0x144200f00..0x144201200`; thin wrappers call tiny read functions that
access a global singleton `DAT_14532a740` at `+0x1b8` (current scenario object pointer) and return 0 when null:

| Getter (wrapper) | Target | Read |
|---|---|---|
| `GetScoreToWin` (`0x1415ae0a0`) | `FUN_141468b20` | `scenario + 0x130` |
| `GetScorePerDamage` (`0x1415adfe0`) | `FUN_141468aa0` | `scenario + 0x134` |
| `GetScorePerTimeRemaining` (`0x1415ae070`) | `FUN_141468b00` | `scenario + 0x15c` |

Relative offsets `0x00`, `0x04`, `0x2c` match ScoringProfile's `ScoreToWin`, `ScorePerDamage`, `ScorePerTime`, so the
runtime scenario embeds a ScoringProfile-shaped block at `+0x130` (**inferred** from the three confirmed getters;
the other getters were not traced).

---

## 4. End-of-challenge / timer functions (partial) — confirmed shape, meaning inferred

- `FUN_14138d300(param_1)` — scope string `"ScenarioManager.Tick"` (`0x1441227e8`). If `*(char*)(param_1+0x4f0) != 0`
  and `*(char*)(param_1+0x4f1) == 0`, checks `*(double*)(param_1+0x4e0) <= QPC * DAT_145383ed8 + DAT_143e07af8`;
  when the deadline passes, calls `FUN_1413844f0(param_1 - 0xb8)`.
- `FUN_1413844f0(manager)` — if `*(manager+0x1b8)` (current scenario) non-null, `FUN_14137d6c0(scenario)` true,
  `*(char*)(scenario+0x312) != 0`, `*(char*)(manager+0x578) == 0` and game not paused: calls `FUN_141383c00`
  (completion path: logs `L"Challenge completed broadcast: '%s'"`, clears `manager+0x590..0x5a8`, sets `manager+0xc0 = 0`,
  calls `FUN_14137d8c0(scenario, 0)`); otherwise calls `FUN_141383960` (cancel path: logs
  `L"Challenge canceled broadcast: '%s'"`).
- `FUN_14137d6c0(scenario)` — reads byte `scenario+0x311`; returns 0 for values 1 or 3+ (condition:
  `c != 0 && (c == 1 || c != 2)`), returns 1 for 0 or 2.
- **Not found this pass:** score accumulation formulas (`ScorePerKill`, `ScorePerHit`, `ScorePerDamage`, accuracy /
  damage-efficiency / kill-efficiency multipliers, `MultSqrtAcc`, `ScorePerTime`, `ScorePerDistance`, MBS bonuses,
  `DistanceScoreCondition`, `ScoreToWin`, `EndChallengeAfterKills`/`EndChallengeAfterDamage`,
  `OvershotProtectionTimer`, `TimeRefilledByKill`, `Timescale` vs `Timelimit`, `PlayerMaxLives=0`/`BotMaxLives=0`).
  None of these formulas are in the profile reader/writer; the runtime scenario object looks like a Blueprint-exposed
  class (getters are BlueprintPure-style), so the scoring/end-condition graphs are likely in Blueprint assets (`.pak`),
  not in the exe.

---

## 5. Defaults and validation

- **Omitted-key default model (confirmed):** a missing key leaves the destination field equal to whatever value the
  source profile struct already held; keys are not reset to hardcoded constants by the readers.
- **Where those defaults come from: unresolved.** `FUN_141353cb0` initializes stack locals with constants before
  calling the readers: `0.25f`, `60.0f`, `0.5f`, `1.0f`, `0.2f`, `0.05f`, `1.5f`, `1.0f`, `60.0f`, `120.0f`, `7`,
  `0x100`, plus copies of globals `_DAT_1441221b0/_UNK_1441221b8`, `_DAT_144011620/628`, `_DAT_144011630/638`.
  Their offsets do not match the ScenarioProfileNative field offsets above, so they appear to be defaults for other
  sub-profiles/widgets and could not be mapped to Challenge/Scoring fields this pass.
- **Clamping/sanitising: unresolved.** No clamp in the `.sce` readers/writers; any UI or Blueprint clamp happens
  elsewhere (not located).

---

## 6. Unresolved items (summary)

1. Score accumulation formulas and all runtime end conditions listed at the end of §4; where they live (probably
   Blueprint assets in `.pak`).
2. `FUN_14131c590` (header/meta block writer, including `Name`) contents and `FUN_141366100` 11 sub-profile block
   writers were not decompiled; `+0x1c8` extra lines and `FUN_14131c590` key list unknown.
3. Default values for Challenge/Scoring fields when absent from a file (which constructor/CDO supplies them, and
   whether any are sanitised before save/load).
4. Version migration: `FUN_14136abb0` references `GameVersion` and `"0.0.0"` (`0x144122148`), callers
   `FUN_1412f6a60`, `FUN_1412f4e90`, `FUN_1412f6c30` — not analyzed.
5. `FUN_14133fcc0`, `FUN_1413151a0`, `FUN_1413548d0`, `FUN_14137d6c0` state-enum meaning, and runtime layout of the
   scenario object beyond the three getter offsets.
6. `BotMaxLives` field type/offset (helper-based; not fully traced).

---

## 7. Reproducible commands

Ghidra headless (one process at a time, ~8–30 s per run). `DecompFn.java`'s numeric `maxChars` argument had no
effect in practice (output still truncated near 6000 chars), so the pass used a temp copy `DecompFull.java` with
`int maxChars = 60000;` in a scratch script dir outside the repo, plus `Callers.java` (callers/callees via
`getCallingFunctions`/`getCalledFunctions`). Commands actually used:

```bash
# decompile functions (full bodies up to 60k chars) -> temp log
"C:/Tools/ghidra_12.1.4_PUBLIC/support/analyzeHeadless" "D:/Projects/aimbeast-reverse-engineer/ghidra" KovaaKs \
  -process FPSAimTrainer-Win64-Shipping.exe -noanalysis -readOnly \
  -scriptPath "%TEMP%/kvdecomp/scripts;D:/Projects/aimbeast-reverse-engineer/scripts/ghidra" \
  -postScript DecompFull.java 0x14131ae60 0x141319610 0x141320d40 0x1413229a0 0x141366100 0x141353cb0 \
  0x141353240 > run5.log 2>&1

# list references/callers for string literals or functions
... -postScript DecompRefs.java 0x144121fa8 0x144121ff8 0x144122008 0x144122020 0x144122120 0x144122138 1 > run4refs.log 2>&1
# (trailing numeric arg = maxChars; use 1 to only get refs/callers)

# scan .text for register memory operands with displacement in a range (used to look for scoring consumers)
... -postScript FindOffsets.java 0xa60 0xae0 25 > offs1.log 2>&1
```

Notes:
- `.rdata` ASCII string literals are mapped to VAs with a small PE section mapper (`pefind.py`, temp), and 16-byte
  `{char* name, fnptr}` tables (getter registry) with `pairs.py`.
- `-readOnly` was used on the existing project so no project lock or save occurred. No repo files other than this
  document were created or modified.

---

## 8. Score computation, end conditions, MBS, and omitted-key defaults (native C++) — second pass

Supersedes the "not found / probably Blueprint" conclusions at the end of §4 and §6. Binary is the same
`FPSAimTrainer-Win64-Shipping.exe` as §1–§7 (Ghidra project `D:/Projects/aimbeast-reverse-engineer/ghidra/KovaaKs`,
program `FPSAimTrainer-Win64-Shipping.exe`, 92,450,816 bytes). All addresses are VAs in that image.

**Blueprint route checked first — dead end (confirmed).** Extracted the only candidate BP assets from the pak
(`FirstPersonGameMode`, `KovGameState`, `Arena`) plus the profile UDS assets (`ChallengeProfile`, `ScoringProfile`,
`Score`, `ProfileDefaults`). The three Blueprints are tiny stubs (`.uasset` 2.4–5.6 KB, `.uexp` 0.7–0.9 KB) with no
scoring logic; the four profile assets are UDS data structs only (field schemas + CDO defaults, no bytecode). All
score/end-condition evaluation is native C++, as below.

### 8.1 Runtime object layout (confirmed)

- `DAT_14532a740` is the global scenario/manager singleton; `*(longlong*)(DAT_14532a740 + 0x1b8)` is the current
  scenario object pointer (null when no scenario active). Confirmed by every helper below.
- Runtime scenario field `X` = `scenario + 0x30 + X`, i.e. `ChallengeProfileNative` (and `ScenarioProfileNative`)
  begins at `scenario + 0x30`: `Timelimit` 0xa8 → `scenario+0xd8` (confirmed by `FUN_14141bca0` and by
  `FUN_14121cb00`/`FUN_14121b240` timer reads at `+0xd8`); `EndChallengeAfterKills` 0x1bc → `+0x1ec`;
  `EndChallengeAfterDamage` 0x1c0 → `+0x1f0`; `OvershotProtectionTimer` 0xa4 → `+0xd4`.
- `ScoringProfile` sits at `scenario + 0x130` (= `scenario + 0x30 + 0x100`); relative offsets match §1.3 exactly.
  Fields referenced directly by the score formula and MBS code (confirmed by disassembly):
  `ScoreToWin 0x130`, `ScorePerDamage 0x134`, `ScorePerHit 0x138`, `ScorePerKill 0x13c`,
  `ScorePerMidairDirect 0x140`, `ScorePerAnyDirect 0x144`, `ScoreLossPerDamageTaken 0x148`, `ScoreLossPerDeath 0x14c`,
  `ScoreLossPerMidairDirected 0x150`, `ScoreLossPerAnyDirected 0x154`, `ScoreMultAccuracy 0x158`,
  `ScoreMultDamageEfficiency 0x159`, `ScoreMultKillEfficiency 0x15a`, `ScorePerTime 0x15c`, `ScorePerDistance 0x160`,
  `MBSEnable 0x164`, `MBSTime1 0x168`, `MBSTime2 0x16c`, `MBSTime3 0x170`, `MBSTime1Mult 0x174`, `MBSTime2Mult 0x178`,
  `MBSTime3Mult 0x17c`, `MBSFBInstead 0x180`, `MBSRequireEnemyAlive 0x181`, `MaxDistanceTraveledScore 0x184`,
  `MaxMBSScore 0x188`, `DistanceScoreCondition 0x18c`, `DistScoreCondAcceptTime 0x190`, `ScoreLossPerMiss 0x194`,
  `ScoreLossPerReload 0x198`, `MultSqrtAcc 0x19c`, `MultSqrtDamageEff 0x19d`, `EnableOverDamage 0x19e`.
- Challenge fields (shift +0x30 from §2): `PlayerMaxLives` 0xd0 → `scenario+0x100`; `BotMaxLives` ~0xd8 →
  `~scenario+0x108` (still type-unresolved); `Timescale` 0x19c → `+0x1cc`; `TimeRefilledByKill` 0x1a4 → `+0x1d4`;
  `LockedFOVRange/Min/Max` 0x1ac/0x1b0/0x1b4 → `+0x1dc/+0x1e0/+0x1e4` (confirmed by `FUN_14137d1d0` reading exactly
  these three in `(scenario, out_min, out_max)` form); `LockedFOVScalar` 0x1b8 → `+0x1e8`.
- Per-player MBS tracker object: `*(longlong*)(component + 0x590)` where component comes from
  `FUN_142deb160(player, 0)` (confirmed: score formula adds `*(float*)(tracker + 0x100)`, and AddScore/Update below
  operate on the same +0x100/+0xd8 fields). Tracker layout: `+0xd8` tier timer, `+0x100` accumulated MBS score,
  `+0x104` active flag, `+0x108` last-bucket value, `+0x110` pointer to a small struct, `+0x120..+0x19e` copy of
  ScoringProfile (so tracker+0x158 = MBSTime1, +0x15c = MBSTime2, +0x160 = MBSTime3, +0x164/+0x168/+0x16c = mults,
  +0x171 = MBSRequireEnemyAlive copy, +0x170 = MBSFBInstead copy), `+0x190/+0x198/+0x1a0` three cue pointers,
  `+0xb0` delegate, `+0xf0/+0xf8` bot array (begin/end) used by the "enemy alive" check.

### 8.2 Scoring helper functions (confirmed)

| Function | Behavior (decompiled) |
|---|---|
| `FUN_14141bb20(p1, dist)` (thunk `0x14151e9b0`) `CalculateDistanceTraveledScore` | `s = dist * scenario[0x160]` (`ScorePerDistance`). `m = scenario[0x184]` (`MaxDistanceTraveledScore`). If `0.0 < |m|`: result = `clamp(s, 0, m)` (negative `s` → 0); else result = `max(s, 0)` (no upper cap). Null scenario → 0. |
| `FUN_14141bb40(p1, t)` (thunk `0x14151ea40`) `CalculateTimeRemainingScore` | `t * scenario[0x15c]` (`ScorePerTime`); null scenario → 0. |
| `FUN_14141bca0()` (thunk `0x14151ead0`) | returns raw dword `scenario[0xd8]` (`Timelimit`); null → 0. |
| `FUN_14137d070(scenario, dist)` / `FUN_14137d0b0(scenario, t)` / `FUN_14137d1d0(scenario, &a, &b)` (thunks `0x1415a3550/5e0/670`) | scenario-argument twins of the three above; `d1d0` returns `scenario[0x1dc]` (`LockFOVRange`) and writes `scenario[0x1e0]`, `scenario[0x1e4]` (`LockedFOVMin/Max`). |
| `FUN_14121b900()` (thunk `0x1415850e0`) `GetMBSScore` | reads `scenario[0x188]` (`MaxMBSScore`): `<= 0` → 0; if `|v| <= 0.0` (i.e. `v == 0`) → `FLT_MAX` (`DAT_143e22fc0`); null scenario → 0. |

### 8.3 Final score formula — `FUN_141423c70` (confirmed; stat names partly inferred)

Call chain: UFunction thunk `0x1415b8580` → `FUN_14141fdb0` (BP-callable "get score breakdown"; builds a struct
matching the UDS `Score` fields) → `FUN_141423c70(manager, out_struct)`. `FUN_141423c70` is also called directly by
`FUN_14141f180`, `FUN_14142cfd0`, `FUN_1414f11b0`. `pcVar17 = scenario+0x130` (ScoringProfile), `pcVar14` = player
state object, `pcVar16 = scenario+0x1f8` (= `ScenarioProfileNative+0x1c8`, the "unknown extra lines" region of §2).
Core computation (`fn: fn_FUN_141423c70.txt` lines 155–203):

```
base =  stat_0xa18 * P[0x10]        // ScorePerMidairDirect * midair count
      + kills(0x9c8) * P[0x0c]      // ScorePerKill
      + P[0x04] * DamageDone(0xa20) // ScorePerDamage
      + P[0x08] * hits              // ScorePerHit  (FUN_14120bab0 out[3])
      + stat_0xa10 * P[0x14]        // ScorePerAnyDirect
      + P[0x2c] * FUN_141387520(DAT_14532a740)  // ScorePerTime * time-remaining (inferred)
      + FUN_14137d070(scenario, dist_local_140) // distance score
      + *(float*)(tracker + 0x100)  // accumulated MBS score
      - ( (FUN_14120bab0 out[2] - out[3]) * P[0x64]   // misses * ScoreLossPerMiss
        + stat_0xa30 * P[0x68]                          // reloads * ScoreLossPerReload (name inferred)
        + stat_0xa14 * P[0x24]                          // ScoreLossPerAnyDirected
        + DamageTaken(0xa24) * P[0x18]                  // ScoreLossPerDamageTaken
        + stat_0xa18 * P[0x20]                          // ScoreLossPerMidairDirected, for the player's own hits
        + deaths(0x9cc) * P[0x1c] );                    // ScoreLossPerDeath

if P[0x28] != 0: score *= (P[0x6c] ? sqrt(f2) : f2)     // ScoreMultAccuracy, MultSqrtAcc (f2 = 2nd FUN_142e9ca00)
if P[0x29] != 0: score *= (P[0x6d] ? sqrt(f1) : f1)     // ScoreMultDamageEfficiency, MultSqrtDamageEff (f1 = 1st)
if P[0x2a] != 0: score *= f3                            // ScoreMultKillEfficiency (f3 = 3rd FUN_142e9ca00)
if pcVar16[1] != 0: score /= fVar1                      // scenario+0x1f9
if pcVar16[0] != 0: score *= fVar27                     // scenario+0x1f8
*(float*)(manager + 0x210) = score;  out_struct gets (f1, f2, f3, fVar1, fVar27, score)
```

- **Confirmed**: arithmetic, field indices (all match §1.3 offsets), the three optional multiplier flags and the two
  sqrt variants (only accuracy and damage-efficiency have sqrt switches; kill-efficiency has none).
- **Confirmed**: the multiplier totals are three separate results of `FUN_142e9ca00()` (decompiled as a no-arg float
  return; real calling convention is not shown), assigned to accuracy (2nd result), damage efficiency (1st result),
  kill efficiency (3rd result) solely from the flag order in the code.
- **Inferred**: `kills` = `*(int*)(player+0x9c8)` (confirmed by the EndChallengeAfterKills compare on the same offset),
  `DamageTaken` = `*(float*)(player+0xa24)` (confirmed by EndChallengeAfterDamage compare), `DamageDone` =
  `*(float*)(player+0xa20)`, `deaths` = `*(int*)(player+0x9cc)`, `midair count` = `*(int*)(player+0xa18)`,
  `stat_0xa10`/`stat_0xa14` = the "any direct" counts (`ScorePerAnyDirect` vs `ScoreLossPerAnyDirected`; which of the
  two offsets is Direct vs Directed is not distinguishable), `stat_0xa30` = reload count (`ScoreLossPerReload`).
  `FUN_14120bab0(player, &buf)` returns 4 ints; slots [2],[3] behave as ShotsFired/ShotsHit (their difference is
  charged `ScoreLossPerMiss`, [3] earns `ScorePerHit`).
- **Inferred**: `FUN_141387520(DAT_14532a740)` is the remaining-time getter, so `P[0x2c] * that` is the
  `ScorePerTimeRemaining` term (the explicit twin `FUN_14137d0b0(scenario, t)` multiplies by `scenario+0x15c`).
- **Confirmed (the last two factors)**: `pcVar16 = scenario+0x1f8` is the adaptive difficulty. Byte `+0x00` is
  `IsTimeDilationActive` and byte `+0x01` `IsTargetSizeActive` (the setters of the properties, 0x1407cf610 and 0x1407f1680
  in 3.9.10), `+0x20` is `TimeDilationBaseMultiplier` and `+0x24` `TargetSizeBaseMultiplier` (the offsets of the
  properties). With `IsTargetSizeActive` the score is divided by `fVar1`, and with `IsTimeDilationActive` multiplied by
  `fVar27`. `fVar1 = (FUN_140eb4b90(param_3)+0x2fc ? *(float*)(lVar12+0x2f8) : *(float*)(pcVar16+0x24))`;
  `fVar27 = (lVar12+0x31c ? *(float*)(lVar12+0x318) : *(float*)(pcVar16+0x20))`: a value of the run if there is one,
  else the base value. That the value of the run is the mean is [inferred] from the statistics (docs/porting-followup.md,
  C-086).
- `ScoreToWin` (`scenario+0x130`) has only the getter (`0x1415ae0a0` → `FUN_141468b20`; no static
  callers — called through the UFunction table). No comparison of the calculated score against `ScoreToWin` was
  located, and recorded runs of 820 scenarios have more points, so it does not end a run [confirmed].

### 8.4 MBS — movement-based scoring (confirmed; cue selection unresolved)

`FUN_14121b240(tracker, force)` = AddScore (thunk `0x141584fe0`):

- `force == 0`: tier from timer `t = *(float*)(tracker+0xd8)`: `t < MBSTime1(+0x158)` → mult = `MBSTime1Mult(+0x164)`;
  else `t < MBSTime2(+0x15c)` → `MBSTime2Mult(+0x168)`; else mult = `MBSTime3Mult(+0x16c)` (with the `< MBSTime3(+0x160)`
  branch only affecting which cue pointer is chosen).
- `force != 0`: `mult = *(float*)(*(tracker+0x110) + 8)` and cue = `*(tracker+0x190)`.
- Cue selection compares the chosen mult against `*(float*)(*(tracker+0x110)+4)` and `+8` to pick one of the three
  pointers `tracker+0x190/0x198/0x1a0`; what those pointers are (sound/particle/event assets) is **unresolved**.
- Cap: `cap = scenario[0x188]` (`MaxMBSScore`); `cap <= 0` → 0 → `|cap| <= 0` → `FLT_MAX`; then
  `score(0x100) = min(score + t*mult, cap)`; zero the timer; broadcast on `tracker+0xb0`;
  if `|t| > 0` call `FUN_1407bf620(tracker+0xc0)`; spawn event object (`FUN_141640960(0,0x30)` + `FUN_1431b3f30(cue,
  tracker+0x1b0, ...)`).

`FUN_14121cb00(tracker, delta)` = per-frame update:

- Only when `tracker+0x104 != 0` (MBS active). Compares `floor(FUN_14121b950(tracker) + 0.5)` with `tracker+0x108`
  (integer second bucket; `FUN_14121b950` result is float-rounded before compare).
- Bucket unchanged → `AddScore(tracker, 0)` and clear active (`+0x104 = 0`).
- Bucket changed → if `FUN_14121b6b0(tracker)` (MBSRequireEnemyAlive gate: if byte `+0x171 != 0`, scans bot array
  `[+0xf0,+0xf8)` and returns 1 if any live bot; if the flag is 0 returns 1 unless another condition in that
  function, not fully read) returns true → accumulate `timer = min(delta + timer, MBSTime3 tracker+0x160)` and
  broadcast; otherwise `AddScore(tracker, 1)` and clear active. Then `FUN_14121c3c0(tracker)` on every path.
- **Inferred**: timer accumulates only while the "enemy alive" gate allows, is capped at `MBSTime3`, and is converted
  to score via the tier multiplier when the bucket changes (or forced on gate failure).
- **Unresolved**: `FUN_14121b950`, `FUN_14121c3c0`, `FUN_1407bf620`, `FUN_14121b6b0` full bodies; meaning of
  `*(tracker+0x110)+4/+8`; `MBSFBInstead` (`scenario+0x180`) consumer not located (the forced branch may be it —
  not proven).

### 8.5 End conditions (confirmed control flow)

| Function | Callers | Logic |
|---|---|---|
| `FUN_1413899f0(manager, player)` `EndChallengeAfterKills` | `FUN_1415aa730` | gets `scenario = manager[0x1b8]`; if scenario active (`FUN_14137d6c0(scenario) != 0`) and `scenario+0x312 != 0`: `f = scenario[0x1ec]`; if `0.0 < f && f <= (float)*(int*)(player+0x9c8)` → `FUN_1413844f0(manager)`. Otherwise (no scenario / inactive) calls `FUN_141247db0(manager)` → `FUN_141247c70(manager)`. |
| `FUN_141389970(manager, player)` `EndChallengeAfterDamage` | `FUN_14120c3a0`, `FUN_1415aa6a0` | if `player != 0`, scenario active and `scenario+0x312 != 0`: `f = scenario[0x1f0]`; if `0.0 < f && f < *(float*)(player+0xa24)` → `FUN_1413844f0(manager)`. Note strict `<` on threshold, i.e. ends once `DamageTaken > EndChallengeAfterDamage`. |
| `FUN_141389820(manager, player)` | `FUN_141205860`, `FUN_1415aa610` | requires scenario active and `scenario+0x312 != 0`; if `FUN_14120a040(player) == 0` or `*(int*)(player+0x550) != 0`: polls `FUN_1413819f0(...,5)` for `*(char*)(obj+0x528)==0` (5-try wait), and unless the wait succeeded calls `FUN_1413844f0(manager)`. In 3.9.16 (0x1411f1e60), the run ends if the player has no life left, or if no bot is left that is not being removed [read]. |
| `FUN_14138d300(manager)` `"ScenarioManager.Tick"` | engine tick | deadline check (§4): `*(double*)(mgr+0x4e0) <= QPC*DAT_145383ed8 + DAT_143e07af8` with flags `mgr+0x4f0 != 0 && mgr+0x4f1 == 0` → `FUN_1413844f0(mgr - 0xb8)`. |
| `FUN_1413844f0(manager)` | above + Tick | completion funnel: valid/active scenario (`FUN_14137d6c0`) & `scenario+0x312 != 0` & not paused → `FUN_141383c00(manager)` (completion broadcast, resets, `FUN_14137d8c0(scenario, 0)`); otherwise `FUN_141383960(manager)` (cancel broadcast). Details in §4. |

- **Confirmed**: `EndChallengeAfterKills` read as float at `scenario+0x1ec`; `EndChallengeAfterDamage` read as float at
  `scenario+0x1f0`; both guarded by `FUN_14137d6c0(scenario)` (§4: byte `scenario+0x311` in {0,2}) and a second byte
  `scenario+0x312 != 0`. The meaning of `+0x311` / `+0x312` remains **unresolved** (scenario state enum / "challenge
  started" flag by inference).
- **Unresolved**: `PlayerMaxLives` (`scenario+0x100`), `BotMaxLives` (`~scenario+0x108`) consumers and 0-semantics;
  `OvershotProtectionTimer` (`scenario+0xd4`), `Timescale` (`scenario+0x1cc`) vs `Timelimit`, `TimeRefilledByKill`
  (`scenario+0x1d4`), `DistanceScoreCondition` (`0x18c`), `DistScoreCondAcceptTime` (`0x190`), `EnableOverDamage`
  (`0x19e`) consumers — none of these fields is read in the functions decompiled this pass (no `0xd4`, `0x100`,
  `0x108`, `0x1cc`, `0x1d4`, `0x18c`, `0x190`, `0x19e` reads appear in the score/MBS/end-check bodies; a full-text
  displacement scan of the exe (`Disps.java`) produced too many stack-offset false positives to be used as evidence).
  Note `FUN_14137d1d0` proves the LockedFOV fields ARE consumed natively (getter exists), so the unlocated ones are
  probably consumed in the gameplay tick / damage path, not in the score formula.

### 8.6 Defaults for keys absent from a `.sce` (confirmed values; provenance partly unresolved)

Two independent sources were extracted; they agree on every `.sce`-relevant key except `MultSqrtDamageEff`:

1. **UDS CDO defaults** — `StructData` of the pak UDS assets `ScoringProfile.uasset`, `ChallengeProfile.uasset`
   (the same defaults are duplicated in `ChallengeProfile.ScoreProfile` and `Score.ScoredProfile`). This is what an
   uncooked/editor-side struct starts as.
2. **Native loader stack defaults** — `FUN_141353cb0` zeroes a stack `ScenarioProfileNative`-sized struct and sets
   constants at the *runtime offsets* of §8.1 before calling the `.sce` reader (`FUN_141353240` → ChallengeProfile
   reader `FUN_14131ae60(&tmp, defaults)` then `FUN_1412fff10(scenario+0xa8, ...)`). This is the object the game
   actually ships in the exe. `FUN_141353240` also reads default-source inputs `param_4+0xa08` (`IsChallenge`),
   `+0xa0c` (`OvershotProtectionTimer`), `+0xea0` (`ScenarioVersion`), `+0xea8/+0xeb0` (`GameVersion`),
   `+0x10/+0x20` (`PlayerCharacters`/`BotCharacters`); Ghidra shows a call-site arg-count mismatch, so whether the
   default source is the stack struct or a caller-supplied object/CDO is **unresolved**.

| Key (`.sce` / field) | Runtime offset | UDS CDO default | Native stack default (`FUN_141353cb0`) | Confidence |
|---|---|---|---|---|
| `ScoreToWin` | scenario+0x130 | 0.0 | 0.0 | confirmed |
| `ScorePerDamage` | +0x134 | 0.0 | 0.0 | confirmed |
| `ScorePerHit` | +0x138 | 0.0 | 0.0 | confirmed |
| `ScorePerKill` | +0x13c | 0.0 | 0.0 | confirmed |
| `ScorePerMidairDirect` | +0x140 | 0.0 | 0.0 | confirmed |
| `ScorePerAnyDirect` | +0x144 | 0.0 | 0.0 | confirmed |
| `ScoreLossPerDamageTaken` | +0x148 | 0.0 | 0.0 | confirmed |
| `ScoreLossPerDeath` | +0x14c | 0.0 | 0.0 | confirmed |
| `ScoreLossPerMidairDirected` | +0x150 | 0.0 | 0.0 | confirmed |
| `ScoreLossPerAnyDirected` | +0x154 | 0.0 | 0.0 | confirmed |
| `ScoreMultAccuracy` | +0x158 | false | 0 | confirmed |
| `ScoreMultDamageEfficiency` | +0x159 | false | 0 | confirmed |
| `ScoreMultKillEfficiency` | +0x15a | false | 0 | confirmed |
| `ScorePerTime` (`ScorePerTimeRemaining`) | +0x15c | 0.0 | 0.0 | confirmed |
| `ScorePerDistance` (`ScorePerDistanceTraveled`) | +0x160 | 0.0 | 0.0 | confirmed |
| `MBSEnable` | +0x164 | false | 0 | confirmed |
| `MBSTime1` | +0x168 | 0.5 | 0.5 (`local_1f0 = 0x3f000000`) | confirmed |
| `MBSTime2` | +0x16c | 1.0 | 1.0 (`local_1ec = 0x3f800000`) | confirmed |
| `MBSTime3` | +0x170 | 1.5 | 1.5 (`_DAT_1441221b0[0]`) | confirmed |
| `MBSTime1Mult` | +0x174 | 1.0 | 1.0 (`_DAT_1441221b0[1]`) | confirmed |
| `MBSTime2Mult` | +0x178 | 2.0 | 2.0 (`_DAT_1441221b0[2]`) | confirmed |
| `MBSTime3Mult` | +0x17c | 3.0 | 3.0 (`_DAT_1441221b0[3]`) | confirmed |
| `MBSFBInstead` | +0x180 | false | 0 | confirmed |
| `MBSRequireEnemyAlive` | +0x181 | false | 0 | confirmed |
| `MaxDistanceTraveledScore` | +0x184 | 0.0 | 0.0 | confirmed |
| `MaxMBSScore` | +0x188 | 0.0 | 0.0 | confirmed |
| `DistanceScoreCondition` | +0x18c | `None` (enum) | 0 | confirmed (enum name from UDS) |
| `DistScoreCondAcceptTime` | +0x190 | 0.2 | 0.2 (`local_1c8 = 0x3e4ccccd`) | confirmed |
| `ScoreLossPerMiss` | +0x194 | 0.0 | 0.0 | confirmed |
| `ScoreLossPerReload` | +0x198 | 0.0 | 0.0 | confirmed |
| `MultSqrtAcc` | +0x19c | false | 0 | confirmed |
| `MultSqrtDamageEff` | +0x19d | **absent from UDS** | 0 | confirmed absent in asset; native default 0 from zeroed struct (inferred) |
| `EnableOverDamage` | +0x19e | **true** | **1** (`local_1ba = 1`) | confirmed |
| `OvershotProtectionTimer` | scenario+0xd4 | (not a UDS field) | 0.25 (`local_284 = 0x3e800000`) | native only — confirmed |
| `Timelimit`/`TimeLimit` | +0xd8 | 60.0 | 60.0 (`local_280 = 0x42700000`) | confirmed |
| `PlayerMaxLives` | +0x100 | 0 | 0 (zeroed) | default confirmed; 0-semantics unresolved |
| `BotMaxLives` | ~+0x108 | `[]` (array) | 0 | value confirmed; type/offset unresolved |
| `PlayerTeam` / `BotTeams` | +0x118 / ~+0x120 | 0 / `[]` | 0 | confirmed |
| `MapScale` | +0x1b0 | 0 | 0 | confirmed |
| `BlockProjectilePredictors` | +0x1c8 | false | 0 | confirmed |
| `BlockCheats` | +0x1c9 | **true** | **1** (`local_190 = 0x100` covers +0x198..+0x19b in stack coords = scenario+0x1c8..0x1cb) | confirmed |
| `InvinciblePlayer` | +0x1ca | false | 0 | confirmed |
| `InvincibleBots` | +0x1cb | false | 0 | confirmed |
| `Timescale` | +0x1cc | 1.0 | 1.0 (`local_18c = 0x3f800000`) | confirmed |
| `BlockHealthbars` | +0x1d0 | false | 0 | confirmed |
| `TimeRefilledByKill` | +0x1d4 | 0.0 | 0.0 (`local_184`) | confirmed |
| `BlockHitMarkers/HitSounds/MissSounds/FCT` | +0x1d8..+0x1db | false | 0 | confirmed |
| `LockFOVRange` | +0x1dc | false | 0 (`local_17c`) | confirmed |
| `LockedFOVMin` | +0x1e0 | 60.0 | 60.0 (`local_178 = 0x42700000`) | confirmed |
| `LockedFOVMax` | +0x1e4 | 120.0 | 120.0 (`local_174 = 0x42f00000`) | confirmed |
| `LockedFOVScalar` | +0x1e8 | `EFovScaleTarget::ClampedHorizontal` | 7 (`local_170`) | values confirmed; 7 = ClampedHorizontal inferred |
| `EndChallengeAfterKills` | +0x1ec | 0 | 0 (`local_16c`) | confirmed |
| `EndChallengeAfterDamage` | +0x1f0 | 0 | 0 | confirmed |
| `ForceParticleEffectsOn` | +0x1f4 | false | 0 | confirmed |
| `AdaptiveDifficultyProfile` region — stack offsets 0x1d0..0x1dc (ScenarioProfileNative+0x1d0; runtime scenario+0x200..+0x20c): `MaxTargetSizeMultiplier`, `MinTargetSizeMultiplier`, `MaxTargetSpeedMultiplier`, `MinTargetSpeedMultiplier` | stack 0x1d0..0x1dc | 2.0, 0.1, 2.0, 0.1 | `_DAT_144011620` (16 bytes) = 2.0, 0.1, 2.0, 0.1 | mapping inferred (order matches UDS) |
| same: `PerformanceTarget`, `PerformanceThreshold`, `TimeDilationBaseMultiplier`, `TargetSizeBaseMultiplier` | stack 0x1e0..0x1ec | 0.5, 0.025, 1.0, 1.0 | `_DAT_144011630` (16 bytes) = 0.5, 0.01, 1.0, 1.0 | mapping inferred; **values differ** (0.01 vs 0.025) — version drift |
| same: `AdjustmentRate`, `AdjustmentInterval` | stack 0x1f0, 0x1f4 | 0.025, 1.5 | 0.05 (`0x3d4ccccd`), 1.5 (`0x3fc00000`) | mapping inferred; **AdjustmentRate differs** (0.05 vs 0.025) |

- **Confirmed (reader semantics, from §5):** a missing `.sce` key leaves the destination equal to the default
  struct's value; the reader does not hardcode constants itself.
- **Version/time dependence:** the UDS assets in the installed pak are current (Dec-2025 install) while the Ghidra
  binary is the earlier (Sep-2025, 92 MB) build; the ScoringProfile UDS lacks `MultSqrtDamageEff` entirely, and the
  adaptive-difficulty constants in the old binary's stack constructor differ from the current UDS asset
  (0.01 vs 0.025 threshold, 0.05 vs 0.025 rate). For all core scoring/end-condition keys both sources match.
- **`.sce` written by this game vs omitted keys:** the keys the `.sce` writer emits (§1.3) are exactly the 33
  ScoringProfile fields incl. `MultSqrtDamageEff`; when a key is absent on load, the value it takes is the
  default-struct value above (most likely the native stack struct from `FUN_141353cb0`, inferred).

### 8.7 What remains open (unresolved)

1. What `ScoreToWin` is for (only getter located; it does not end a run).
2. `PlayerMaxLives` / `BotMaxLives` (esp. 0 = unlimited?) and their consumers; `FUN_141389820`'s exact trigger.
3. `Timescale` vs `Timelimit` / `TimeRefilledByKill`; `TimeRefilledByKill` consumer.
4. `OvershotProtectionTimer` is read by `KilledMob` (`FUN_141231550`), see docs/porting-followup.md, C-028.
   Open: `DistanceScoreCondition` +
   `DistScoreCondAcceptTime` consumer; `EnableOverDamage` is read at 0x141084a50 of 3.9.16 (C-069); `MBSFBInstead` consumer.
5. Meaning of scenario bytes `+0x311`/`+0x312`; semantics of `FUN_14121b950`, `FUN_14121c3c0`, `FUN_14121b6b0`
   edge case, `FUN_1407bf620`.
6. Names of player-state stat offsets `+0xa10` vs `+0xa14`; layout of `FUN_14120bab0`'s 4-int output; which of the
   three `FUN_142e9ca00()` results is accuracy/damage-eff/kill-eff; exact semantics of `FUN_141387520`.
7. `scenario+0x1f8` struct (ScenarioProfileNative `+0x1c8`): flag bytes `+0/+1` and floats `+0x20/+0x24`, plus the
   override source `FUN_140eb4b90(param_3)` at `+0x2f8/+0x2fc/+0x318/+0x31c`.
8. Which default object the loader passes to the readers (`FUN_141353240` arg mismatch), i.e. whether missing-key
   defaults come from the stack constructor or a caller CDO/data asset at runtime.
9. Tracker cue pointers `+0x190/+0x198/+0x1a0`, `*(tracker+0x110)+4/+8`, forced AddScore branch trigger.

### 8.8 Reproducible commands (second pass)

Temp dir used: `%TEMP%/kov-score/` (deleted at end of pass). Scripts in
`.../kov-score/scripts/`: `DecompFull.java` (decompile args, maxChars 60000), `Xrefs.java` (refs + callers/callees via
`getReferencesTo` / `getCallingFunctions` / `getCalledFunctions`), `Disps.java` (instruction displacement scan).

```bash
# 1) extract candidate assets from the pak (repak get writes to stdout -> redirect in bash, not PowerShell)
PAK="C:/Program Files (x86)/Steam/steamapps/common/FPSAimTrainer/FPSAimTrainer/Content/Paks/FPSAimTrainer-WindowsNoEditor.pak"
"…/tools/repak/repak" list "$PAK" | grep -i -E "Blueprints/(Scenarios|DataAssets)/(ScoringProfile|ChallengeProfile|ProfileDefaults|Score)|FirstPersonGameMode|KovGameState|Arena"
"…/tools/repak/repak" get "$PAK" "<path-from-list>" > assets/ScoringProfile.uasset        # etc.

# 2) UDS asset -> JSON, then dump the CDO defaults (StructData) incl. nested AdaptiveDifficultyProfile
DOTNET_ROLL_FORWARD=LatestMajor "…/tools/uassetgui/UAssetGUI.exe" tojson assets/ScoringProfile.uasset assets/ScoringProfile.json VER_UE4_27
DOTNET_ROLL_FORWARD=LatestMajor "…/tools/uassetgui/UAssetGUI.exe" tojson assets/ChallengeProfile.uasset assets/ChallengeProfile.json VER_UE4_27
python - <<'EOF'
import json
for fn in ("ScoringProfile.json","ChallengeProfile.json","Score.json"):
    e=json.load(open("assets/"+fn,encoding="utf-8-sig"))["Exports"][0]
    def rec(l,ind=0):
        for p in l:
            v=p.get("Value")
            if isinstance(v,list) and v and isinstance(v[0],dict): print(" "*ind+p["Name"]+" {"); rec(v,ind+2); print(" "*ind+"}")
            else: print(" "*ind+p["Name"]+" = "+repr(v))
    rec(e["StructData"])
EOF

# 3) Ghidra headless decompile (full bodies) of the score/MBS/end-condition/loader functions
"C:/Tools/ghidra_12.1.4_PUBLIC/support/analyzeHeadless.bat" "D:/Projects/aimbeast-reverse-engineer/ghidra" KovaaKs \
  -process FPSAimTrainer-Win64-Shipping.exe -noanalysis -readOnly \
  -scriptPath "%TEMP%/kov-score/scripts;D:/Projects/aimbeast-reverse-engineer/scripts/ghidra" \
  -postScript DecompFull.java 0x141353cb0 0x141353240 0x14121b240 0x14137d6c0 0x14137d8c0 0x141383c00 0x141383960 \
  0x1413844f0 0x14138d300 0x141389820 0x141389970 0x1413899f0 0x1413885e0 0x14138a7d0 0x14121cb00 0x141423c70 \
  0x14141fdb0 0x14141bb20 0x14141bb40 0x14141bca0 0x14137d070 0x14137d0b0 0x14137d1d0 0x14121b900 > full.log 2>&1

# 4) references/callers/callees for the getters and score functions
".../analyzeHeadless.bat" "D:/Projects/aimbeast-reverse-engineer/ghidra" KovaaKs -process FPSAimTrainer-Win64-Shipping.exe \
  -noanalysis -readOnly -scriptPath "…/kov-score/scripts;D:/Projects/aimbeast-reverse-engineer/scripts/ghidra" \
  -postScript Xrefs.java 0x141468b20 0x141468aa0 0x141468b00 0x14141bb20 0x141423c70 0x14141fdb0 > xrefs3.log 2>&1

# 5) check whether the getter thunks themselves have any static callers
#    (they do not: UFunction dispatch table only -> "no static consumer" for ScoreToWin)
```

Notes:
- Ghidra logs for pass 2: `full1.log`/`fn2.clean.txt` (helpers `FUN_14141bb20/bb40/bca0`, `FUN_14137d070/d0b0/d1d0`,
  `FUN_14121b900`, `FUN_14141fdb0`), `fn_FUN_141353cb0.txt` (loader stack defaults), `fn_FUN_141423c70.txt` (score
  formula), `fn_FUN_14121b240.txt` (AddScore), `fn_FUN_14121cb00.txt` (MBS update), `fn_FUN_141389*.txt` (end checks),
  `fn_FUN_141383*.txt`/`fn_FUN_1413844f0.txt` (completion/cancel paths), `xrefs3.log`.
- `DecompFull.java` is a copy of `DecompFn.java` with the truncation limit lifted to 60,000 chars (the numeric arg of
  `DecompFn.java` had no effect — see §7). All temp files lived under `%TEMP%/kov-score/` and were removed after
  this section was written; only this document was modified in the repo.

---

## 9. Timelimit/Timescale, TimeRefilledByKill, PlayerMaxLives/BotMaxLives (third pass)

Scope: the two open questions from §8.7 items 2 and 3 plus the `TimeRefilledByKill` consumer. Labels: **confirmed**
= read directly in decompiled code (or measured by the corpus script); **inferred** = follows from code shape or
nearby evidence but a link is untraced; **unresolved** = not settled. Runtime scenario pointer is
`*(longlong*)(DAT_14532a740 + 0x1b8)` (the manager global is `DAT_14532a740`); profile base is `scenario + 0x30`.
Runtime offsets used here (§8.6): `Timelimit` +0xd8 (profile +0xa8), `IsChallenge` byte +0xd0 (profile +0xa0),
`PlayerMaxLives` +0x100 (profile +0xd0), `BotMaxLives` data/Num/Max +0x108/+0x110/+0x114 (profile
+0xd8/+0xe0/+0xe4), `AddedBots` +0xf0/+0xf8, `BotTeams` +0x120/+0x128, `PlayerCharacters` +0x50/+0x58, `BotCharacters` +0x60/+0x68,
`Timescale` +0x1cc (profile +0x19c), `TimeRefilledByKill` +0x1d4 (profile +0x1a4). Raw decompiles and scans are
in `%TEMP%/kov-timer/` (see §9.5).

### 9.1 Answer: `Timelimit` is in `Timescale`-scaled game seconds

**Answer (confirmed):** the run's real wall-clock duration is `Timelimit / Timescale`, i.e. `Timelimit` counts
game seconds at the current `Timescale`. `Timelimit=60` with `Timescale=2` ends after **30 real seconds** (= 60
game seconds at 2x speed). `Timelimit=60` with `Timescale=1` ends after 60 real seconds.

Evidence:

- **Timer start `FUN_1413827a0(manager, ...)` (confirmed):** guards active scenario (`FUN_14137d6c0(scenario)`),
  then calls `FUN_142dfd880(*manager, *(undefined4*)(scenario + 0x1cc))` to apply `Timescale`, and reads
  `fVar5 = *(float*)(scenario + 0xd8)`. Code: `if (scenario + 0x1cc != 0) fVar5 /= scenario + 0x1cc; if (fVar5 <= 0)
  fVar5 = 0;` then stores `(double)fVar5` as the **total real duration** at `manager + 0x590`, and stores the wall-clock
  deadline `QPC * DAT_145383ed8 + DAT_143e07af8 + total` at `manager + 0x598`; sets active byte `manager + 0x5a8 = 1`
  and snapshots frozen-remaining `manager + 0x5a0`.
- **Timer layout (confirmed):** base `manager + 0x590`: `+0x0` total real duration (double), `+0x8` QPC deadline
  (double), `+0x10` frozen remaining (double, `+0x5a0`), `+0x18` active byte (`+0x5a8`), `+0x19` paused byte
  (`+0x5a9`). Wall clock is `QueryPerformanceCounter * DAT_145383ed8 + DAT_143e07af8`.
- **Remaining time `FUN_141387940(timer)` (confirmed):** returns 0 if inactive; returns frozen value `+0x10` when
  paused; otherwise `deadline - (QPC * scale + offset)`, clamped `>= 0`. All in real seconds.
- **Expiry tick `FUN_14138d300` (`"ScenarioManager.Tick"`, confirmed; §4):** when active and not paused compares
  `manager + 0x598` deadline against current QPC wall clock and calls `FUN_1413844f0(manager)` when the deadline
  passes. The tick does **not** scale any per-frame delta by `Timescale`; the division happened once at timer start.
- **Pause/unpause `FUN_141387d20(manager, char pause)` (confirmed):** pause (`param_2 == 1`) copies remaining
  (`FUN_141387940`) into `+0x5a0` and sets `+0x5a9 = 1`; in the same branch, if the scenario is active with
  `+0x312 == 0`, it reads config float `FUN_1411dca20(FUN_1414bbae0(), DAT_14532f230)` and, when `> 0`, calls
  `FUN_14138c320(manager, value, 0, 0)`. Unpause (`param_2 != 1`) clears `+0x5a9` and recomputes the QPC deadline
  `+0x598` as `now + frozen remaining (+0x5a0)`.
- **`Timescale` application `FUN_142dfd880(object, float timescale)` (inferred meaning):** resolves
  `FUN_1431cfd20(DAT_145533750, object, 1)` then `FUN_143228f70(..., 0, 1)` and calls engine virtual
  `(**(code**)(*plVar2 + 0x650))(plVar2, timescale)`. Called from `FUN_1413827a0` (timer start) among other
  callers. This is engine-level time dilation (gameplay/world speed), not the challenge wall-clock timer; the
  challenge timer always runs on real QPC time with the pre-divided duration.
- **Getter mapping (confirmed; BlueprintPure wrappers resolve to these impls):**

| UFunction | impl | returns |
|---|---|---|
| `GetChallengeTimeLimit` | `FUN_14141bca0` | raw `scenario+0xd8` (game seconds) |
| `GetRealTimeTimeLimit` | `FUN_14141bd40` | `scenario+0xd8 / scenario+0x1cc` (real seconds) |
| `GetChallengeTotalTime` | `FUN_141387580` | `Timelimit / Timescale` (real seconds) |
| `GetChallengeTimeRemaining` | `FUN_141387500` | remaining real seconds (`FUN_141387940`) |
| `GetGameplayDisplayTime` | `FUN_141387500` | remaining real seconds |
| `GetChallengeTimeElapsed` | `FUN_1413874d0` | `total - remaining` real seconds |
| `GetRealtimeChallengeTimeLength` | `FUN_141387900` / `FUN_141241cb0` | tracker `*(double*)(obj+0x220)` if flag `+0x228` (`FUN_141387900`); `*(double*)(param+0x40) / Timescale` (`FUN_141241cb0`) |
| `GetTimeLimitText` | `FUN_141468b40` | text: `Timelimit / Timescale` |
| `FUN_141387520(manager)` (score side) | — | `remaining_real * Timescale` (game seconds; callers `FUN_141423c70`, `FUN_14141fdb0`) |

- **Display (confirmed):** `FUN_141468b40` (`GetTimeLimitText`) computes `fVar3 = scenario+0x1cc`;
  `fVar12 = fVar3 != 0 ? scenario+0xd8 / fVar3 : 0`. If `fVar3 == 1.0f` (`DAT_143e07ae0`) it shows the plain
  number (`FUN_141670980`); otherwise it formats `"{0}*"` with FText namespace `"SandboxUI"`, key
  `"TimeLimitTextScaled"` (string `0x144133db0`) — the trailing `*` marks a `Timescale`-scaled display. The UI
  info struct builder `FUN_14141b660` likewise stores `scenario+0xd8 / scenario+0x1cc` as the real limit (and
  `PlayerMaxLives` `+0x100`, bot-life sum `FUN_14137d370`, bot names `FUN_14137d410`).
- **Corpus verification of the "319 scenarios" note (measured; one-file difference unresolved):** reusable script
  `scripts/kov_scen_timescale.py` (uses `kov_scen_dump.load` over the same roots as `check_kovaaks.DEFAULT_PATHS`)
  finds **1885** `.sce` files total, **320** with `Timescale != 1.0` (not 319): 65 of 413 in
  `Saved/SaveGames/Scenarios` (installed/local), 255 of 1470 in the Steam Workshop root `content/824270`, 0 of 2
  in `ModelTest.sce`/`Saved/tmp`. The 1-file discrepancy from the owner's 319 is **unresolved** (corpus drift or
  a counting convention); `Timescale` ranges 0.25..2.0 with 1565 files at `1.0`. Most non-unit scenarios keep
  `Timelimit ≈ 60 × Timescale` (e.g. `0.85×51`, `0.9×54`, `0.8×48`, `0.75×45`, `0.7×42`, `0.95×57`, `1.8×108`,
  `2.0×120`; exceptions like `0.7×60`, `2.0×60`, `2.0×200000` exist) — consistent with authors keeping ~60 s real
  time while `Timelimit` stores game seconds (confirmed formula + confirmed corpus pattern).
- **`AddChallengeTime(float)` (confirmed):** impl `FUN_141383140(manager, float delta)` does
  `dVar1 = remaining_real + (double)delta; if (dVar1 <= 0) dVar1 = 0;`, writes it back as the new total, recomputes
  the QPC deadline when unpaused (or frozen `+0x5a0` when paused) and sets active `+0x5a8 = 1`. It adds **raw real
  seconds** (no `Timescale` divide or multiply). Its only static caller is UFunction wrapper `FUN_1415a94a0`
  (entry `0x1441fc770`; a second `AddChallengeTime` wrapper is `FUN_1415a72a0`, entry `0x1441fb0d8`), so it is
  invoked from reflection/Blueprint.

### 9.2 `TimeRefilledByKill` — native consumer not found

- **Unresolved:** no native gameplay reader of `scenario+0x1d4` / profile `+0x1a4`. Scan of all 212 functions
  referencing the manager global `DAT_14532a740` for displacement `0x1d4`: **0 hits**. Whole-module displacement
  scans found only `.sce` serializer/writer paths, profile copy helpers, and unrelated struct offsets (e.g.
  `FUN_14145b6d0` copies a settings struct, `FUN_141203740` reads an unrelated object at `+0x1d4`). The exe
  contains the `TimeRefilledByKill` field plumbing (profile `+0x1a4` loader/writer/copy → runtime `+0x1d4`) but
  not the kill→time application; likely Blueprint or reflection-side (exe has `AddChallengeTime` and getters only).
- **Native piece that exists (confirmed):** `AddChallengeTime` impl `FUN_141383140` (§9.1) adds the supplied delta as
  **real seconds** unscaled by `Timescale`; if Blueprint passes `TimeRefilledByKill` raw, it is real seconds; whether
  the Blueprint side scales it by `Timescale` is **unresolved**.
- **Corpus (measured):** all 11 `.sce` files with `TimeRefilledByKill != 0` have `Timescale == 1.0`, so the
  scaled-refill case is not exercised by the corpus (unresolved by observation as well). The `mechanics.md`
  empirical formula (`run length = Timelimit / (1 − refill · killrate)`, Speed Build 20 + 143×0.27) holds with
  `Timescale = 1`.

### 9.3 Answer: `PlayerMaxLives = 0` / `BotMaxLives = 0` mean unlimited lives

**Answer (confirmed):** `0` means **unlimited lives** for both players and bots (and `BotMaxLives` entries `0`
likewise mean unlimited for that bot slot). The lives counter is an `int` that starts at the configured value and
is decremented on each death; a `0` start becomes `-1` on the first death and therefore never hits `0`, which is
the only value that triggers the lives-exhausted gate. Display text for `0` is `"∞"` (`L"∞"`, U+221E, bytes at
`DAT_144133de4`). A nonzero `PlayerMaxLives = N` or `BotMaxLives[i] = N` starts the character's lives counter at `N`.

Key functions and offsets:

- **Lives counter is character field `+0x550`** (`FUN_1412128c0` = `SetLives` impl:
  `*(undefined4*)(param_1 + 0x550) = param_2; return;`). `SetLives` UFunction wrapper `FUN_141573dd0` (entry
  `0x1441bef90`; lazy thunk `FUN_14156c570` / entry `0x1441ba348`); other callers: spawn `FUN_1411d4d00` and
  cancel `FUN_141383960` (sets 0).
- **`PlayerMaxLives` consumers:**
  - `FUN_141214080(character)` (state reset; sole caller is `FUN_1412111d0` Respawn): if `character+0x5f0 != 0`
    and `FUN_1413890e0(DAT_14532a740) == '\0'` and current scenario `!= 0`, it sets
    `uVar7 = (scenario+0xd0 != 0) ? *(undefined4*)(scenario + 0x100) : 0; *(undefined4*)(character + 0x550) = uVar7;`
    i.e. lives are initialised to `PlayerMaxLives` only when the challenge is **not** active (`FUN_1413890e0` returns
    1 iff scenario active and `scenario+0x312 != 0`, confirmed). During an active run this reset does **not** run;
    the decrement persists across deaths.
  - `FUN_14120e130(player, ...)` (called from `FUN_141203d80`, scenario/player init): when `FUN_141247db0()` true,
    scenario non-null, `player+0x5f0 != 0`: if `scenario+0xd0 != 0` sets `player+0x550 = scenario+0x100` (then loops
    `player+0x940/+0x948` via `FUN_141234100`).
  - `FUN_141205860(player, ...)` death handler (confirmed): calls cleanup/events (`FUN_141215b80`, `FUN_14156e070`
    "SetColors", `FUN_14120bbf0`), then `piVar1 = (int*)(player + 0x550); *piVar1 += -1;`
    `if ((*piVar1 == 0) && (cVar4 = FUN_14156df60(player), cVar4 == '\0')) return;` (`FUN_14156df60` is UFunction
    `"RanOutOfLives"`, bool return; FName `DAT_1453365d0`, string `0x1441b2f08`). If it does not return:
    `*(int*)(player + 0x9cc) += 1; FUN_141389820(DAT_14532a740, player);` then cleanup
    (`FUN_141220af0`, `FUN_14156dee0` "InputJumpReleased", reset mesh fields `0xc4/0xcc/0x150`, `FUN_141212770`,
    `FUN_14156e170` "UpdateVisibility", `FUN_14156e0b0` "SpawnDummyCameraBP" branch, etc.) and respawn scheduling
    (`FUN_141213aa0(player)` or `FUN_141204630` + `FUN_1411caa70(*(player+0x8c8))` when `player+0x8c8 != 0`; a
    delayed delegate uses floats `player+0x63c/+0x638` and flag `player+0x556`).
  - `FUN_141389820(manager, character)` (called from the death handler and UFunction wrapper `FUN_1415aa610`):
    requires scenario active and `scenario+0x312 != 0`; `lVar3 = FUN_14120a040(character)` (returns component at
    `character+0x258` when class `FUN_14157d360` matches, else 0). If `lVar3 == 0 || *(int*)(character+0x550) != 0`
    it polls `FUN_1413819f0(..., 5)` waiting for an object with byte `+0x528 == 0`; if that wait succeeds it returns
    without ending the challenge, else it calls `FUN_1413844f0(manager)` (end challenge). If `lVar3 != 0 && lives == 0`
    it skips the poll and calls `FUN_1413844f0(manager)` immediately — so a player with a valid component whose lives
    reached 0 ends the challenge at that death. Trigger resolved: this is the lives-exhausted end path (pending the
    exact meaning of the polled `+0x528` flag, unresolved).
  - `FUN_141468460` (`GetLivesDisplayText`): `iVar7 = *(int*)(scenario + 0x100)`; builds numeric text, and if
    `iVar7 == 0` returns the `"∞"` text (`DAT_144133de4`).
  - `FUN_14141b660` (UI info struct): copies `scenario+0x100` into `local_210`.
  - `FUN_14120c0e0(character)`: sets `character+0x550 = 0` (character reset/deactivate path; static callers none,
    reflection/virtual use).
- **`BotMaxLives` consumers:**
  - `FUN_14137d370(scenario)`: SIMD-unrolled sum of `*(int*)(scenario+0x108)` for `*(int*)(scenario+0x110)` elements.
    Callers: `FUN_14141b660` and `FUN_141468230`.
  - `FUN_14137ebc0(profile)`: same sum over profile `+0xd8/+0xe0`, returns `sum > 0`. Sole caller UFunction wrapper
    `FUN_1415a4990` (`Get_HasLimitedBotLives`, entry `0x1441f72a0`; second lazy thunk `FUN_1415a4440`, entry
    `0x1441f71a8`). So `HasLimitedBotLives` is true iff any `BotMaxLives` entry is positive.
  - `FUN_141468230` (`GetBotLifeCountText`): default text is `"∞"`; if scenario active and `FUN_14137d370(scenario) > 0`
    shows numeric text, else `"∞"`.
  - `FUN_14137dc60(scenario)` — **gameplay spawn-slot consumer**: returns early if `FUN_141247db0() == 0`. Reads
    `cVar1 = *(char*)(scenario + 0x311)`:
    - if `cVar1 == 1` and `scenario+0xd0 == 0`: spawns one slot from `BotCharacters` (`scenario+0x60` ptr /
      `+0x68` count; when count < 1 passes an empty string) via `FUN_1411d7e20(scenario, name, 0, 0)` (team 0,
      lives 0) and returns.
    - if `cVar1 == 0` or `cVar1 == 2` (or `1` with `scenario+0xd0 != 0`): loops `i = 0 .. scenario+0xf8 - 1`
      (`AddedBots` count); `if (scenario+0x110 <= i) return;` (`BotMaxLives` Num bounds the loop — extra
      `AddedBots` slots beyond the array are not spawned); `if (scenario+0x128 <= i) return;` (`BotTeams` count);
      calls `FUN_1411d7e20(scenario, AddedBots[i] = i*0x10 + *(scenario+0xf0), *(int*)(*(scenario+0x120) + i*4),
      *(int*)(*(scenario+0x108) + i*4))`. The 4th arg is `BotMaxLives[i]` → lives for that bot slot.
    - any other `cVar1` returns.
    Callers: `FUN_14137d8c0` (challenge start; invoked at end of timer start `FUN_1413827a0` as
    `FUN_14137d8c0(scenario, 1)`), `FUN_14137d9b0` (when setting `scenario+0x311` to 1), `FUN_141385100`.
  - `FUN_1411d7e20(owner, FString name, team, lives)` (slot factory): creates the slot object
    (`FUN_1431cfd20(DAT_145533750, param_1, 1)`, `FUN_142ebb1c0`, class check `FUN_1415c4790`), sets
    `*(lVar1 + 0x470) = name`, `*(lVar1 + 0x510) = team`, `*(lVar1 + 0x340) = lives` and calls `FUN_142b62730`.
    Callers: `FUN_14137dc60`, `FUN_141448800`, `FUN_1415c8810`, `FUN_141448ac0`.
  - `FUN_1411d4d00(owner)` (character spawn): `FUN_141240410(DAT_145326308, L"FPSCharacter", 0)` + `FUN_142ebb1c0`;
    applies profile `owner+0x418` (`FUN_14120ff10(character, owner+0x418)`), then
    `FUN_1412128c0(character, *(int*)(owner + 0x340))` — the spawned bot's lives `+0x550` = slot lives
    (`BotMaxLives[i]`). Callers: bot spawner init/selection `FUN_1411cb5e0`, `FUN_1411d2b70`, `FUN_1411d32b0`
    (they call it when `*(owner + 0x508) == 0`).
  - Slot constructor `FUN_1411c4630` initialises `owner+0x340 = 0` and `owner+0x550 = 0`; slot setter
    `FUN_1411d7e20` writes `+0x340`.
- **`scenario+0xd0` (profile `+0xa0`) = `IsChallenge` byte (confirmed):** reader `FUN_141353240` reads
  `uVar19 = *(undefined1*)(param_4 + 0xa08)` (source `ScenarioProfile`'s `IsChallenge`; key string `"IsChallenge"`),
  then writes `*(undefined1*)(param_1 + 0xa0) = uVar11` (override from the key/value map if present, else `uVar19`).
  Loader stack defaults `FUN_141353cb0`: `local_288 = 0` (offset `0xa0`, the byte; adjacent `local_284 = 0.25f` at
  `0xa4` = `OvershotProtectionTimer`, `local_280[0] = 60.0f` at `0xa8` = `Timelimit`); writer `FUN_141366100`
  emits `IsChallenge` from `param_2+0xa0` (§1.1). Readers of the runtime byte: `FUN_141214080`, `FUN_14120e130`,
  `FUN_141248920`, `FUN_14137dc60`. All 413 installed corpus `.sce` files have `IsChallenge=true`, so in normal
  play `scenario+0xd0 == 1` and the lives mechanisms apply.
- **Role of `scenario+0x311` / `+0x312` (partly resolved):** `+0x312` is the challenge-running flag:
  `FUN_1413890e0(scenario)` returns 1 iff `FUN_14137d6c0(scenario)` (scenario active: byte `+0x311` in {0,2}) and
  `scenario+0x312 != 0`; consumed by `FUN_141214080`, `FUN_141389820`, `FUN_1413899f0`, `FUN_141389970`,
  `FUN_141248920`. `FUN_14137d9b0(scenario, byte)` is the `+0x311` setter (clears `+0x312` on change, calls
  `FUN_1412111d0(respawn)` and, when the new value is 1, `FUN_14137dc60`). The state enum's state names remain
  **unresolved**.
- **Respawn chain (confirmed):** `FUN_1412111d0(player, flag)` (`Respawn` impl; callers include `FUN_141213aa0`,
  `FUN_141203d80`, `FUN_14137d9b0`, UFunction wrapper `FUN_141573480`) branches on
  `FUN_141247db0(player)` (a sandbox/“kovaaksandbox” mode predicate, confirmed by string read in `FUN_141247db0`):
  normal branch resets state, then calls `FUN_141214080(player)` (conditional lives reset above) and
  `FUN_141204b10(player, flag)`. It does not write `+0x550` directly.
- **Unresolved details of bot lives:** the per-death decrement uses the same character field `+0x550` and handler
  `FUN_141205860`. It brings a bot with remaining lives back as the same actor: `FUN_141213aa0` calls
  `FUN_1412111d0`, at once or after a timer, and the controller at `+0x8c8` stays (`FUN_1411caa70`). The exact
  object/flag `+0x528` polled by `FUN_141389820` was not traced.

### 9.4 Status of §8.7 open items after this pass

- Item 2 (`PlayerMaxLives`/`BotMaxLives` + `FUN_141389820` trigger): **resolved** (§9.3): 0 = unlimited; nonzero N =
  N lives; decrement in `FUN_141205860`; end path `FUN_141389820` → `FUN_1413844f0` when lives reach 0; bot lives
  handed to slot spawner via `FUN_14137dc60` → `FUN_1411d7e20` → `FUN_1411d4d00` → `FUN_1412128c0`.
- Item 3 (`Timescale` vs `Timelimit` / `TimeRefilledByKill`): **Timelimit resolved** (§9.1: real duration =
  `Timelimit / Timescale`); **TimeRefilledByKill consumer unresolved** (§9.2: no native reader; `AddChallengeTime`
  adds raw real seconds; all nonzero-refill corpus files have `Timescale = 1.0`).
- Remaining open from this pass: `scenario+0x311` state enum meaning; `+0x528` polled flag; bot respawn lifecycle
  after non-fatal death; Blueprint-side kill→`AddChallengeTime` wiring (and any `Timescale` factor on
  `TimeRefilledByKill`); 319-vs-320 corpus count difference.

### 9.5 Reproducible commands (third pass)

Temp dir used: `%TEMP%/kov-timer/` (scripts kept there during the pass; repo additions:
`scripts/kov_scen_timescale.py`, this section, and cross-reference notes in `docs/kovaaks-semantics.md`). Helper
scripts in `.../kov-timer/scripts/`: `DecompFull.java` (`[maxChars:N] [out:path] 0xA 0xB ...`), `Xref.java`
(`[nodecomp] [maxChars:N] [out:path] 0x... ...`), `DispFns.java` (`[global:0xADDR] [lo:ADDR] [hi:ADDR]
[need:0xN] [any:0xN] [out:path] [lines] [decomp]`), `pefind.py` (PE section/VA + string helper). Note:
`analyzeHeadless` splits script arguments on commas, so multi-value `need:`/`any:` lists do not reach the script as
one argument (pass one value per invocation); in `DispFns.java` the `need:` and `any:` filters are effectively ORed.
`scriptPath` must be a single directory (a `;`-separated list breaks the `.bat` argument parsing).

```bash
# 1) corpus Timescale / Timelimit / TimeRefilledByKill statistics (reusable script)
python scripts/kov_scen_timescale.py
python scripts/kov_scen_timescale.py --json out.json

# 2) Ghidra headless: decompile timer, getters, display, lives, loader, spawner functions
HL="C:/Tools/ghidra_12.1.4_PUBLIC/support/analyzeHeadless.bat"
PRJ="D:/Projects/aimbeast-reverse-engineer/ghidra"
SP="%TEMP%/kov-timer/scripts"
"$HL" "$PRJ" KovaaKs -process FPSAimTrainer-Win64-Shipping.exe -noanalysis -readOnly -scriptPath "$SP" \
  -postScript DecompFull.java maxChars:40000 out:batch5.txt 0x141353cb0 0x1413827a0 0x141387940 0x141383140 \
  0x141468b40 0x14141bd40 0x141387580 0x141205860 0x141214080 0x14120e130 0x14137d370 0x14137ebc0 0x14137dc60 \
  0x1411d7e20 0x1411d4d00 0x141353240 0x1412111d0 0x141213aa0 0x1413890e0 0x141247db0 0x14120a040

# 3) displacement scans (single value per any: arg)
"$HL" "$PRJ" KovaaKs -process FPSAimTrainer-Win64-Shipping.exe -noanalysis -readOnly -scriptPath "$SP" \
  -postScript DispFns.java global:0x14532a740 any:0x1d4 lines out:refill_scen.txt
"$HL" "$PRJ" KovaaKs -process FPSAimTrainer-Win64-Shipping.exe -noanalysis -readOnly -scriptPath "$SP" \
  -postScript DispFns.java global:0x14532a740 any:0xd0 lines out:challengeflag.txt
"$HL" "$PRJ" KovaaKs -process FPSAimTrainer-Win64-Shipping.exe -noanalysis -readOnly -scriptPath "$SP" \
  -postScript DispFns.java lo:0x141000000 hi:0x141800000 any:0x110 lines out:off110.txt
"$HL" "$PRJ" KovaaKs -process FPSAimTrainer-Win64-Shipping.exe -noanalysis -readOnly -scriptPath "$SP" \
  -postScript DispFns.java lo:0x1411c0000 hi:0x1411d8000 any:0x340 lines out:spawn340.txt
"$HL" "$PRJ" KovaaKs -process FPSAimTrainer-Win64-Shipping.exe -noanalysis -readOnly -scriptPath "$SP" \
  -postScript DispFns.java lo:0x141000000 hi:0x141800000 any:0x550 lines out:off550.txt

# 4) FName lookup for UFunction names (LEA RDX,[utf16]; LEA RCX,[FNameGlobal]; JMP FName ctor) + string check
python - <<'EOF'   # run from .../kov-timer/scripts (uses pefind.py)
import pefind
d=open(pefind.EXE,'rb').read()
for s in ["TimeRefilled","AddChallengeTime","TimeLimitTextScaled"]:
    for enc in ("ascii","utf-16-le"):
        b=s.encode(enc); p=d.find(b)
        if p>=0: print(s, enc, hex(p))
EOF
```

Notes:
- Raw evidence files from this pass (in `.../kov-timer/`): `batch2.txt` (death handler/`FUN_141389820`),
  `batch3.txt` (`FUN_1411d4d00`, `FUN_141213aa0`, UFunction wrappers), `batch4.txt` (`FUN_141214080`,
  `FUN_14120e130`), `batch5.txt` (loader `FUN_141353cb0` + spawner callers), `batch6.txt` (`FUN_14137d370`,
  `FUN_14137ebc0`, `FUN_141248920`), `batch7.txt` (`FUN_1411d05f0`, `FUN_1411d3520`), `batch8.txt`
  (`FUN_141353240` `IsChallenge` read/write), `batch9.txt` (`FUN_1411d7e20`, `FUN_14137dc60`,
  `FUN_141381c50`), `batch10.txt` (`FUN_14120c0e0`, `FUN_14137d9b0`, `FUN_141385100`), `batch11.txt`
  (`FUN_1413890e0`, `FUN_141247db0`, `FUN_14120a040`), `challengeflag.txt`, `off550.txt`, `spawn340.txt`,
  `off110.txt`, `botlives_all.txt`, `refill_scen.txt`, `refill_game_all.txt`, `refill_all.txt`, `fnames.txt`,
  `table.txt` (UFunction name → wrapper thunk table), `a08.txt`.

---

## 10. Recordings (playback)

A character or a movement profile can repeat what somebody did in the game. All of this was read in the code of the
component that records and plays (`MetaInputRecordingComponent`, `0x1411e7000`-`0x1411eb400`), and the files were
checked with the four different recordings of the installed scenarios. The game's own code for loading and playing also ran
in an emulator with files that AimPort's authors made (C-089). Nothing of it was tried in the game yet.

### 10.1 Files [confirmed]

- `<name of the scenario>.bin` is next to the `.sce`, also in workshop items, and has every recording that the scenario
  uses (`FUN_1412f5fd0`). All nine installed scenarios with a recording have one.
- A movement profile looks for its recording by its name in this file (`FUN_14134d640`). One that is not there is left out.
- `Saved/SaveGames/Playbacks/*.plbck` are the player's own recordings. Such a file is a single recording without the
  frame around it.

All numbers are little-endian. A text is an i32 with its length, then its characters and a 0, which counts.

| `.bin` | Type | Value |
|---|---|---|
| start mark | u32 | `0x4eeefa5e` |
| count | i32 | number of recordings |
| for each: name, recording | text, see below | the name that the profiles use |
| size | i64 | bytes of the part above without the start mark, or 0 if the next part is not there |
| the same part again | Unreal's compressed form (zlib) | u64 `0x9e2a83c1`, i64 131072 as the size of a chunk, i64 compressed and i64 plain size of all, both sizes of each chunk, then the chunks |
| end mark | u32 | `0x2bc73598`; without it, the file counts as broken |

The game reads the recordings from the plain part, then once more from the compressed one if there is one, and adds the
bytes of that to a sum over the scenario [inferred: the hash that tells versions of a scenario apart].

| Recording | Type | Value |
|---|---|---|
| start mark | u32 | `0x54bea945` |
| version | i32 | 1 |
| name | text | |
| count | i32 | number of steps |
| steps | below | |

| Step (`MetaPlaybackFrame`) | Type | Value |
|---|---|---|
| `CurrentPathTime` | f32 | seconds since the start, which grow |
| `Turn`, `LookUp` | 2 f32 | |
| `MoveForward`, `MoveRight` | 2 f32 | -1, 0 or 1 |
| `WeaponKeys` | 4 keys, i32 count, that many keys with a slot | 8 slots, one for each weapon |
| `AbilityKeys` | i32 count, that many keys with a slot | 4 slots, one for each ability |
| `MovementKeys` | 4 keys | the first one crouches, the second one jumps, and the other two do nothing [confirmed: `140d09680` reads a step, `140d009a0` plays the keys in this order, and they call `14106de10` and `14106de40`]. A key is only pressed as often as its press count says (`140d007f0`), so one that is held with a count of 0 does nothing |
| place, view, speed | 3 × 3 f32 | in the map; the view is pitch, yaw and roll |
| `MovementMode` | u8 | 1 on the ground, 3 in the air |

A key is an i32 that tells whether it is held and an i32 that counts how often it was pressed since the step before. One
with a slot has the number of the slot after them. With 8 weapons and 4 abilities, a step takes 273 bytes. The game
writes one for each picture, about 240 to 280 in a second. The places fit the speeds, with a median error below 0.1 cm.

### 10.2 When a recording plays [confirmed]

- **`PlaybackOnSpawn`** of a character starts when it appears (`FUN_14120dad0`).
- **`PlaybackProfile`** of a movement profile starts whenever the bot changes to this profile (`FUN_1411d5eb0`), also if
  it had the same one before. The change first stops the recording that plays. So the time of the profile
  (`MinProfileChangeTime`, `MaxProfileChangeTime`, or those of the bot if the largest is 0) cuts a recording off.
- It always starts at the first step (`FUN_1411e9310`). So every bot and every run sees the same movement from the same
  recording, and only the choice between several profiles is random.
- After the last step, it starts again with `LoopUponCompletion`. If not, the bot goes on with its own movement
  (`FUN_1411e9c10`). It also ends when the bot dies.
- `OverrideDodgeTime` is never read in 3.9.16. While the recording of `PlaybackOnSpawn` plays (`+0x590`, 0x14106d320), the bot does not change
  its profile [read].
- A bot chooses one of its movement profiles anew (`FUN_1411cd460`, `FUN_14120dad0`, `FUN_1411d8050`), and so its recording too, when it
  appears for the first time, with a bot rotation, when its profile has a recording and it has no `PlaybackOnSpawn`, and when the recording of its
  spawn ends [read in 3.9.16].

### 10.3 What a recording does [confirmed]

`PlaybackOptions.*` choose what it takes over: the view (`OverrideRotation`), the abilities, the weapons and the movement.

- **`PlaybackMode=Input`** presses the recorded keys. `MoveForward` and `MoveRight` of a step hold until the next step.
  They go through the same two functions as the directions of a movement profile (`FUN_14120e290`, `FUN_14120e3f0`), which
  do nothing by themselves meanwhile. So a direction in a recording is the same as that direction in a profile: it is
  seen from the bot, and speed, acceleration, walls and pushes are those of the character. Turns at walls, distances and
  reactions of the movement profile have no effect on its keys while it plays. A reaction still turns the side for later, and with
  `DamageReactionTriggersProfileChange` it changes the profile and ends the recording (0x141027920 in 3.9.16) [read]. The recorded view turns with the one that the bot had
  at the start. Without `OverrideRotation`, the bot looks where it aims.
- A dash with `MainVelocitySetToMovementKeys` reads the pressed keys that these two functions write (`FUN_1411deca0`, `+0xda4` and
  `+0xda8`), so it leads in the recorded direction.
- With `OverrideMovement`, jumping by chance (`JumpFrequency`, `FUN_1411d0b30`) and crouching by chance (`FUN_1411cd1a0`) stop
  meanwhile too. `AlterateJumpCrouchInput` goes on (`FUN_1411c98e0`), because it never asks whether a recording plays. But its
  presses are only wanted until the recording ends (0x14106e740 in 3.9.16), so a flying bot does not go up and down meanwhile [read] (C-089).
- **`PlaybackMode=AbsolutePosition`** puts the character at the recorded places, which are places in the map and not seen
  from its spawn point (`FUN_1411e7ee0`). Between two steps, it follows the cubic curve that fits the places and speeds of
  both. The movement physics are off (`FUN_1411e6440`), and nothing stops it at a wall [inferred: the place is set without
  a sweep]. If the first step has a time above 0, it glides there from where it is.
- **`BreakToInputMode`** goes over from places to keys as soon as something else changes the speed, such as a push. The recording stays like that
  for all later plays (0x141048c90 in 3.9.16) [read].

`stop strafe` of the Plaza Palace scenarios has neither a direction nor a changing place. The bot stands still for as long as
the profile lasts, and presses its second ability for the first 0.09 s.
