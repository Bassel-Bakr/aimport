# Porting Profiles: KovaaKs <-> Aimbeast

This document records the reverse-engineered mapping between a KovaaKs scenario's
`[Map Data]` (JSON maps v1.0.0 / v0.0.7 and Reflex Arena v8 text maps) and an Aimbeast
`.map` (`Map_C`) file, plus the numeric checks performed against real scenarios and
maps installed on the authoring machine. Part 1 covers maps; bot movement is Part 2.

Every claim carries one of three tags:

- **[confirmed]** - directly verified from a format document, an extracted game
  asset/blueprint, a decompiled function, a corpus statistic, or a reproducible
  script measurement; evidence is named next to the claim.
- **[inferred]** - supported by the cited evidence or by arithmetic from confirmed
  rules, but not directly executed or validated in the running game.
- **[unresolved]** - cannot be decided from the available evidence; the missing
  evidence is named next to it. Nothing in this document is fabricated to fill a gap.

Evidence sources used below: `docs/kovaaks-sce-format.md` (§4.8, §5.1, §5.2, §6),
`docs/kovaaks-semantics.md` (§2.4), `docs/kovaaks-decompiled.md` (§2, §8.6),
`docs/aimbeast-sgo-format.md` (§9, §10.3, §11, §12.5),
`docs/aimbeast-scen-format.md` (§7), `docs/aimbeast-semantics.md` (§1.3, §4, §6),
`docs/aimbeast-decompiled-gaps.md` (§2.6, §4.4), the extracted UE assets from
pakchunk 104 (`Editor/Blocks`, `Editor/Meshes`, parsed with UAssetGUI and
`scripts/kismet_pretty.py`), and `scripts/porting_map_scale.py` (corpus and geometry
measurements; full output in §5.7).

## Part 1 — Maps: KovaaKs [Map Data] <-> Aimbeast .map

### 1. Coordinate systems and transforms

#### 1.1 Summary

| Property | KovaaKs JSON map (v1.0.0, v0.0.7) | KovaaKs Reflex v8 map | Aimbeast `.map` (`Map_C`) |
|---|---|---|---|
| Units | cm (uu); a scale-1 `Cube` brush is 100 uu per axis [confirmed: `docs/kovaaks-sce-format.md` §5.1] | cm; same numeric units as UE/JSON, validated by identical AABB and spawn coordinates across same-`MapName` JSON/Reflex variants [confirmed: `scripts/porting_map_scale.py` cross-format check, §5.6] | cm; Transform Translation and mesh bounds are in cm [confirmed: `docs/aimbeast-sgo-format.md` §9.4; mesh `ExtendedBounds` assets] |
| Axes | UE frame: +X forward/depth (player to target wall), +Y right/lateral, +Z up [confirmed: measured maps, §5.4; `docs/kovaaks-sce-format.md` §5.1] | `Xr` lateral right -> UE `+Y`, `Yr` up -> UE `+Z`, `Zr` forward/depth -> UE `+X`; mapping `(Xj,Yj,Zj) = (Zr,Xr,Yr)` is a cyclic permutation, determinant +1, no sign flips or mirror [confirmed: cross-format same-AABB comparisons, §5.6] | UE frame: +X forward, +Y right, +Z up [confirmed: `docs/aimbeast-sgo-format.md` §9.4; map measurements, §5.4] |
| Handedness | UE left-handed frame with +yaw rotating +X toward +Y [confirmed: UE FRotator convention, validated by the self-test of `porting_map_scale.py`] | left-handed frame under the axis mapping above; no mirror/negation relative to UE [confirmed: numeric vertex equality on cross-format maps, §5.6] | UE left-handed frame; quaternion right-hand-rule formula over the same axes [confirmed: `docs/aimbeast-decompiled-gaps.md` §2.6 rotations; script self-test] |
| Origin | per-map authored world origin, arbitrary; no global origin shared between maps or games [confirmed: map measurements, §5.4] | per-map authored world origin, arbitrary [confirmed: §5.6] | per-map authored world origin, arbitrary [confirmed: §5.4] |
| Rotation field | `rotation` string `"rx, ry, rz"` = UE FRotator `(Roll, Pitch, Yaw)` in degrees [confirmed: component 3 = yaw from paired JSON/Reflex spawns (§4.1, §5.6); UE FRotator field order]; Roll vs Pitch assignment for components 1/2 inferred from the UE convention | `Vector3 angles a0 a1 a2` on entities, degrees; `a0` is yaw [confirmed: corpus distribution and paired yaw examples, §4.2]; `a1` pitch axis/sign and `a2` roll are [unresolved] | `Rotation` quaternion `(x, y, z, w)` in the 253-byte Transform tag list [confirmed: `docs/aimbeast-sgo-format.md` §9.4] |
| Scale field | per-object `scale` string `"sx, sy, sz"`, non-uniform allowed; top-level scenario `MapScale` float also exists [confirmed: `docs/kovaaks-sce-format.md` §4.1, §5.1; §5.2 of this doc] | none; vertices are world-space and all sizes are baked in [confirmed: `docs/kovaaks-sce-format.md` §5.2] | per-actor `Scale3D (x, y, z)`, non-uniform allowed [confirmed: `docs/aimbeast-sgo-format.md` §9.4] |
| Local geometry | `brush` `location` = min corner; local box `[0,100*sx] x [0,100*sy] x [0,100*sz]` around that corner [confirmed for `Cube`: `docs/kovaaks-sce-format.md` §5.1; other meshes unresolved, §7] | convex polyhedron (6-8 vertices typical: 8x24866, 6x2137, 7x37 brushes) in world coordinates [confirmed: `docs/kovaaks-sce-format.md` §5.2] | block local AABB from mesh `ExtendedBounds` (catalog in §2); world = `T + R(q) * (S * local)` [confirmed: assets + `docs/aimbeast-sgo-format.md` §9.4] |

#### 1.2 KovaaKs JSON maps (v1.0.0 and v0.0.7)

- **[confirmed]** Both JSON versions use the same top-level schema (`materialSets`,
  `objects`, `version`) and the same per-object grammar (`type`, `name`, `location`,
  `rotation`, `scale`, plus optional `group`, `materialSets`, `mesh`, `procedural`,
  `properties`); evidence: `docs/kovaaks-sce-format.md` §5.1 and the corpus scan in
  `scripts/porting_map_scale.py` (§5.7). The only noted version difference is that
  older objects can omit `Weight` on spawn points (§4.1) [confirmed:
  `docs/kovaaks-sce-format.md` §4.8, §5.1].
- **[confirmed]** Corpus counts as measured by `scripts/porting_map_scale.py`:
  1885 scanned `.sce` files; 919 JSON v1.0.0 maps, 151 JSON v0.0.7 maps, 815 Reflex
  v8 maps. `docs/kovaaks-sce-format.md` §5.1/§5.2 lists 919 v1.0.0, 150 v0.0.7 and
  814 Reflex; the 2-file difference is [unresolved] (docs snapshot vs current
  collected corpus; it does not affect any conclusion here).
- **[confirmed]** A JSON map may be wrapped in a 12-byte binary prefix (24 files)
  and some files end with a NUL plus a 76-byte footer (10 files). Readers must
  strip the prefix and parse only the first JSON value; writers emit neither
  (`docs/kovaaks-sce-format.md` §5.1, §6 item 6).
- **[confirmed]** Object types in the corpus: `brush` 28237 (37 mesh names; `Cube`
  21671, `Cylinder` 1064, `DoubleRamp` 841, `Tube` 656, `Ramp` 625, ...),
  `gameObject` 66109 (11 names), `prop` 867 (60 model names) (`docs/kovaaks-sce-format.md`
  §5.1).
- **[confirmed]** A `Cube` brush with `location=L`, `rotation=(rx,ry,rz)`,
  `scale=(sx,sy,sz)` covers the world points

  ```
  P_world = L + M_json(rx, ry, rz) * (100 * (sx, sy, sz) * p),   p in [0,1]^3
  ```

  where `location` is the minimum corner along each local axis and `scale 1` is
  100 cm (`docs/kovaaks-sce-format.md` §5.1; measured using the `Cube` unit box).
- **[confirmed]** Rotation matrix convention:

  ```
  M_json(rx, ry, rz) = Rz(rz) * Ry(-ry) * Rx(-rx)

  Rx(t) = [[1,0,0],[0,cos t,-sin t],[0,sin t,cos t]]
  Ry(t) = [[cos t,0,sin t],[0,1,0],[-sin t,0,cos t]]
  Rz(t) = [[cos t,-sin t,0],[sin t,cos t,0],[0,0,1]]
  ```

  This is the UE FRotator matrix for `(Roll, Pitch, Yaw) = (rx, ry, rz)`:
  +yaw maps +X toward +Y, +pitch maps +X toward +Z, +roll maps +Y toward -Z.
  It is equivalent to the UE quaternion formula in §1.5; `porting_map_scale.py`
  `self_test()` verifies the equivalence numerically for 7 samples x 4 probe
  vectors, including gimbal lock (`Pitch = 90`).
- **[unresolved]** Base mesh dimensions and pivots for all 36 non-`Cube` JSON brush
  meshes (`Cylinder`, `DoubleRamp`, `Tube`, ...): the format doc confirms only the
  `Cube` 100 uu unit (`docs/kovaaks-sce-format.md` §5.1). `porting_map_scale.py`
  therefore treats every JSON collision brush as a unit `Cube` box scaled by
  `scale`; this is exact for `Cube` and an approximation for other meshes (the
  script reports `NonCubeBrushes` when present). Missing evidence: mesh bounds in
  the KovaaKs assets. `procedural` custom meshes (15739 items) carry raw
  vertices/indices/normals, so their AABB could be derived per map, but no
  batch conversion of their base meshes was done.
- **[confirmed]** Brush `name` is the collision role: `Default` (solid), `Clip`
  (blocks player only), `DefaultNoCollision` (visual only), `FullClip`,
  `WeaponClip` (blocks shots only) (`docs/kovaaks-sce-format.md` §5.1).
- **[inferred]** Top-level scenario `MapScale` scales the whole map at runtime
  (`docs/kovaaks-sce-format.md` §4.1, §5.1 state "scales the map"), but the exact
  formula/order in the native code is [unresolved]: the value is stored in the
  native scenario struct at offset `+0x1b0` (`docs/kovaaks-decompiled.md` §8.6),
  and no geometry-scaling routine has been identified. Corpus values (script,
  §5.7): top counts `4`x765, `6`x284, `10`x133, `3.8125`x132, `1`x87, `2`x69,
  `5`x66, `3.8`x57; range 0.2..10 (`docs/kovaaks-sce-format.md` MapScale field stats).
  All geometry comparisons in §5 use stored (pre-`MapScale`) coordinates and
  report the stored `MapScale` separately.
- **[confirmed]** `gameObject` types and properties that matter for maps:
  `SpawnPoint` (`Name`, `TeamMask`, `Path`, `LoopingPath`,
  `PermittedCharacterProfiles`, `Weight`), `SpawnVolume` (same six keys),
  `Waypoint` (`Name`, `BotPauseTimeMin`, `BotPauseTimeMax`), `Hurt` (`Kill`,
  `Damage`, `Cooldown`), `JumpPad` (`Target`), `Teleporter` (`Target`,
  `TeleportDelay`), `Water`, `TextLabel` (decoration) and legacy markers
  `SmileyPoint`, `SmilePoint`, `Eye` (`docs/kovaaks-sce-format.md` §4.8).
- **[confirmed]** `prop` objects (60 names) carry optional `EnableCollision`;
  they are decoration unless `EnableCollision=true` (`docs/kovaaks-sce-format.md` §5.1).

#### 1.3 Reflex v8 maps

- **[confirmed]** Grammar: header `reflex map version 8`, then under `global` a
  flat sequence of `entity` blocks (property lines `<UType> <name> <values...>`,
  `String32 name end` is `end`-terminated) and `brush` blocks (`vertices` lines of
  `"x y z"` 6-decimal floats, then `faces` lines: normal `nx ny nz`, two floats,
  `k` vertex indices, hex flag; 10/11 tokens dominate; flag `0x00000000` always in
  the corpus). Brushes are world-space convex polyhedra; all brushes are collision
  and all faces are visual (`docs/kovaaks-sce-format.md` §5.2).
- **[confirmed]** The numeric mapping between Reflex and UE coordinates is
  `(Xj,Yj,Zj) = (Zr,Xr,Yr)` (Reflex X = lateral right -> UE +Y, Reflex Y = up ->
  UE +Z, Reflex Z = forward -> UE +X); inverse `(Xr,Yr,Zr) = (Yj,Zj,Xj)`.
  Evidence: JSON/Reflex variants sharing `MapName` `cube_1wall_dense` and `boxer`
  produce identical solid AABBs (e.g. boxer: JSON `X[-784..272] Y[-592..464]
  Z[-16..720]` = Reflex after mapping `X[-784..272] Y[-592..464] Z[-16..720]`;
  player `(-256,-64,0)` in both) and identical axis-aligned box vertex sets after
  the permutation; axis-aligned box scales permute as `(sx,sy,sz)_UE =
  (sz,sx,sy)_Reflex` (`scripts/porting_map_scale.py`, §5.6).
- **[confirmed]** Entity types in the 814-map corpus doc snapshot: `PlayerSpawn`
  447824, `WorldSpawn` 819, `CameraPath` 795, `Target` 590, `Effect` 410
  (`docs/kovaaks-sce-format.md` §5.2). All are `PlayerSpawn` for spawning
  purposes; `Target`'s role in KovaaKs is unverified (`docs/kovaaks-sce-format.md`
  §6 item 10).
- **[confirmed]** `PlayerSpawn` has `Vector3 position` (447813 lines),
  optional `Vector3 angles` (387456 lines), team keys `teamA`/`TeamA` and
  `teamB`/`TeamB` (casings both occur), optional `initialSpawn`, `path`,
  `loopingPath`, and mode booleans (`docs/kovaaks-sce-format.md` §5.2). A missing
  `angles` line defaults to yaw 0 is [inferred] (paired JSON player spawns at yaw 0
  match; no other default evidence).
- **[confirmed]** `angles` component 0 is yaw in degrees: a scan of the 388,045
  `angles` lines gives component 0 values 180x307327, 90x54738, 270x15418,
  225x3927, 135x3679, -180x534, -135x354, -45x300 (top values); component 1 is
  0 in 387413 lines and otherwise only 30x353, -90x80, 90x80, 45x63, -45x56;
  component 2 is always 0.0. Mapping to UE yaw is `UE_yaw = angles[0]` modulo 360
  with identity facing Reflex +Z = UE +X: 180 -> 180 (a JSON variant stores
  -179.999954), 270 -> -90, 90 -> +90. Evidence: paired JSON/Reflex scenarios
  (§4.2, §5.6). The pitch axis/sign encoded by component 1 and a possible roll in
  component 2 are [unresolved] (no paired non-zero example exists in the corpus).
- **[confirmed]** Reflex `PlayerSpawn` team keys encode the team mask, with
  mapping `teamB`/`TeamB` key = team 1 = JSON `TeamMask 1`, and
  `teamA`/`TeamA` key = team 2 = JSON `TeamMask 2`. In the corpus
  `teamA`/`TeamA` appears on ~443k lines and `teamB`/`TeamB` on ~4.3k lines; values
  are always `"0"`; only one team key occurs per spawn (13 corrupted footer-suffix
  lines excluded). Evidence: paired scenarios in §4.2 (`boxer.map`,
  `thecube.map`, `cube_1wall_dense.map`) [confirmed].
- **[confirmed]** Reflex maps have no brush transform or scale: rotation and size
  are baked into world-space vertices. Converting to Aimbeast therefore requires
  recovering a box/OBB and a quaternion from vertex data, or using an AABB fit
  (lossy, §3.4). Face flags/materials and `Target` entities carry no confirmed
  semantics (`docs/kovaaks-sce-format.md` §6 item 10) [unresolved].

#### 1.4 Aimbeast `.map` transforms

- **[confirmed]** Every placed actor record stores a 253-byte `Transform` tag list:
  `Rotation` = quaternion `(x, y, z, w)` (4 x f32, 16 bytes), `Translation` =
  `(x, y, z)` in cm (3 x f32, 12 bytes), `Scale3D` = `(x, y, z)` factors (3 x f32,
  12 bytes) (`docs/aimbeast-sgo-format.md` §9.4). The local-to-world rule used
  throughout this document and in `porting_map_scale.py` is

  ```
  v' = v + 2*w*(q x v) + 2*(q x (q x v))          (quaternion rotation, UE right-hand formula)
  world = T + R(q) * (S * local)
  ```

  where `q = (x, y, z, w)` is applied directly to local vectors.
- **[confirmed]** The UE FRotator `(Roll, Pitch, Yaw)` to quaternion formula
  (used only for conversion to/from Euler/JSON; Aimbeast files store quaternions)
  is, with `CR=cos(Roll/2)`, `SR=sin(Roll/2)`, `CP=cos(Pitch/2)`, `SP=sin(Pitch/2)`,
  `CY=cos(Yaw/2)`, `SY=sin(Yaw/2)`:

  ```
  qx = CR*SP*SY - SR*CP*CY
  qy = -CR*SP*CY - SR*CP*SY
  qz = CR*CP*SY - SR*SP*CY
  qw = CR*CP*CY + SR*SP*SY
  ```

  This is UE4's `FRotator::Quaternion` composition; it reproduces the same
  rotation as `M_json(Roll, Pitch, Yaw)` above, verified by the script self-test.
  For an Aimbeast quaternion the inverse (script `frotator_from_quat`) is:

  ```
  Pitch = asin(clamp(2*(x*z - w*y), -1, 1))
  Yaw   = atan2(2*(x*y + w*z), 1 - 2*(y*y + z*z))
  Roll  = atan2(-2*(y*z + w*x), 1 - 2*(x*x + y*y))
  ```

  and the JSON `rotation` string is `"Roll, Pitch, Yaw"`. At gimbal lock
  (`Pitch = +-90`) the returned Roll/Yaw pair may differ from the authored pair
  while representing the same rotation (e.g. `(0, 90, 0)` round-trips as
  `(-180, 90, 180)`), so the self-test compares rotated probe vectors rather than
  raw angles [confirmed: script self-test].
- **[confirmed]** Map-level `MapScale`: all 43 Aimbeast `.scen` files in the
  corpus have `MapScale = 1.0` (script §5.7). Among decompiled Blueprints,
  `MapScale` is read and written only by `Scenario_Settings` spin-box code (UI);
  no consumer was found in `AI_Spawner_Manager`, `AB_M_BOT`, `AB_C_Trainer`,
  `AB_C_Trainer_Bot`, `T_HUD`, `Main_GI`, `End_Session`, `Pause_Menu`,
  `Aimbeast_Functions_Lib`, and the byte scan hit only `Scenario`, `Scenario_Settings`
  and `New_Scenario` assets; pakchunks 108/114 were not scanned
  (`docs/aimbeast-decompiled-gaps.md` §4.4). Whether a native consumer exists is
  [unresolved]. Geometry comparisons in §5 therefore do not apply a scale to
  either game's coordinates.

### 2. Aimbeast block catalog

#### 2.1 Serialization of map records and objects

- **[confirmed]** `.map` is a RamaSave SGO of class `/Game/Aimbeast/SGOs/Map.Map_C`
  (44 files: 3 game, 41 workshop; 38 unique payloads; 38 unique files). Canonical
  records 0..14: `Objects` (class-path array, AC), `ObjectsTransform`
  (Array<Struct>), `InvisibleWalls` (AC), `InvisibleWallsTransform`,
  `AISpawnPoints` (AC), `AISpawnPointsTransform`, `AISpawnPointsGroups` (Array<int32>),
  `PSpawnPoints` (AC), `PSpawnPointsTransform`, `JumpPads` (Array<`Jump_Pad_Struct`>),
  `Teleporters` (Array<`Teleporter_Struct`>), `Containers`
  (Array<`Container_Struct`>), `Image Planes` (Array<`Image_Block_Settings`>),
  `LastEdited` (FString), `GameVersion` (f32 last). `Image Planes` (#12) is never
  serialized; `Containers` (#11) exists only in the 14-record variant (10 files are
  13-record: all 4.26.1, `GameVersion 1.0`; 34 files are 14-record) and is always
  empty. Record order is a strictly increasing subsequence of canonical order with
  `GameVersion` last (`docs/aimbeast-sgo-format.md` §9.1, §9.2).
- **[confirmed]** An object element is a class-path FString
  `/Game/Aimbeast/Editor/Blocks/<Name>.<Name>_C` in the AC value (`u32 count` + FStrings);
  element `i` pairs index-wise with element `i` of the matching `<Field>Transform`
  record (equal lengths are enforced by the format validator; pairing across the two
  arrays is inferred from the parallel layout). All four `*Transform` records are
  top-level `Array<Struct>` values whose elements are the 253-byte Transform tag
  lists (`docs/aimbeast-sgo-format.md` §9.3, §9.4). There is no per-object settings
  payload for ordinary `SM_*` blocks: only the class path and Transform;
  `Invisible_Block`, `Kill_Block` and `End_Game_Block` have no settings struct
  either.
- **[confirmed]** The `Objects` catalog in the corpus totals 1869 elements from 17
  distinct classes (`SM_Wall_4x4` 697, `SM_Platform_4x4` 622, `SM_Cube_1x1` 196,
  ...; full counts in the catalog table below). `InvisibleWalls` totals 293 elements,
  all `Invisible_Block`; `AISpawnPoints` totals 11748, all `AI_Spawn`;
  `PSpawnPoints` totals 44, always exactly one `P_Spawn` per map (constraint:
  `len(PSpawnPoints) == 1`) (`docs/aimbeast-sgo-format.md` §9.1, §9.3).
- **[confirmed]** `AISpawnPointsGroups` is an `Array<int32>` whose count equals
  `len(AISpawnPoints)`; value `i` is the spawn group of AI spawn `i`
  (`AI_Spawn.LoadSettings(Settings)` sets `GroupID` and `SpawnID`;
  `AI_Spawner.GetNextSpawnPoint(GroupID)` matches the scenario's `BotsGroups`
  entry). Corpus: 23 distinct groups, 1x9703, 2x322, 3x281, 4x128, 5x107, 7x91,
  8x91, 19x90, plus 15 more (`docs/aimbeast-sgo-format.md` §9.2; §4.3 below).
- **[confirmed]** Other per-type records (fields per `docs/aimbeast-sgo-format.md`
  §9.5-§9.8):
  - `JumpPads` (`Jump_Pad_Struct`, 1178 bytes): `Transform`, `ShowinGame?` bool
    (always false), `MinHeight`, `MaxHeight` (corpus values equal in each pad:
    1200 x126 and 1800 x144), `MinAngleX/MaxAngleX/MinAngleY/MaxAngleY` (all 0),
    `DirectionX/Y/Z` (all 0); 270 pads total, 135 each in
    `3535368254\pressure v3.map` and `3535622942\PRESSURE.map`, 42 maps empty;
    transforms use scale (1,1,1) x126 and (0.1,0.1,1) x144.
  - `Teleporters` (`Teleporter_Struct`, 959 bytes): `Transform`, `ShowInGame` true,
    `ResetVelocity` false, `RandomizeOutIds` false, `ResetRotation` true, `ID` i32=1,
    `OutIDs` Array<Int> empty, `OutWeights` Array<Float> empty; single element in
    `3561470921\APEXField.map` at translation `(1878,0,1530)`, scale `(0.95,0.08,0.58)`,
    identity rotation; 43 maps empty.
  - `Containers` (`Container_Struct`): 24-tag Blueprint layout, empty in
    these 34 maps; read since then in 4 maps of the Workshop
    (`docs/aimbeast-sgo-format.md` §9.7).
  - `Image Planes` (`Image_Block_Settings`: `Transform` + `ImageBytes` Array<Byte>):
    declared but never serialized in the corpus (`docs/aimbeast-sgo-format.md` §9.8).
- **[confirmed]** Map metadata: `LastEdited` 33 distinct strings in `DD/MM/YYYY`
  form; `GameVersion` values 1.0x25, 1.8x11, 1.1x3, 1.5x3, 1.3x1, 1.7x1
  (`docs/aimbeast-sgo-format.md` §9.2; script corpus).

#### 2.2 Block table: bounds, pivot, base size, default scale

The local AABBs below are the exact `ExtendedBounds` Origin/BoxExtent values read
from the mesh assets in pakchunk 104 `Editor/Meshes` (`SM_*.json` for the 32
`SM_*` meshes and `Terrain_Block_4x4_*.json` for the 3 terrain blocks)
[confirmed: mesh asset JSON; bounds copied into `scripts/porting_map_scale.py`
`BLOCK_BOUNDS_CM`]. "Default scale" is the relative scale of the block blueprint's
StaticMeshComponent: all 35 mesh block blueprints reference their same-named mesh
with no relative transform or scale override, so the default relative scale is
`(1, 1, 1)` (asset JSON: `Editor/Blocks/SM_*` StaticMeshComponent; mesh names
`SM_Terrain_4x4_X` map to `Terrain_Block_4x4_X`) [confirmed]. The initial scale
of a newly placed editor instance is therefore `(1, 1, 1)`; serialized maps store
arbitrary Scale3D per instance (observed usage in §2.4). Pivot conventions:

- **corner**: local origin is a footprint corner; mesh occupies X `[0, +L]`,
  Y `[-W, 0]`, Z `[0, +H]` (not centered in X/Y).
- **centered-XY, base Z=0**: mesh occupies X `[-R, +R]`, Y `[-R, +R]`, Z `[0, +H]`.
- **centered-XYZ**: mesh bounds are centered on the local origin in all three axes.

The bounds are AABB extents; for shaped blocks (`SM_Angle_*`, `SM_Terrain_*`,
`SM_Sphere_2x2`, `SM_Torus_2x2`, `SM_Wall_Corner_1x4`, `SM_Platform_*_R_In/_R_Out`)
the rendered/collision shape is not a full box. See §3.4 and §7.

**The names of the largest corner pieces are the other way round [confirmed].** Of the pieces with 2x2 and 4x4, `R_Out` is a quarter of a pillar and `R_In` is what is left of
the box without it. Of those with 8x8, `R_In` is the quarter and `R_Out` the rest, as their meshes show. The shapes of all blocks but the uneven ground were compared with the
meshes of the game at 3,000 random places around each (2026-12-28). They are the same but for the corners of round sides, except the ring, which is simplified on purpose like
the uneven ground. `SM_Cylinder_4x4_C` is a bowl: its upper side slopes down from a height of 100 at the inner edge of its rim to 25 in its middle.

**Round blocks are turned on a lathe [confirmed]** by the number and the places of the corners in all of their meshes. An outline goes around the axis in 64 even steps, and a ball has 43 steps from pole to pole. The quarters of a pillar have
9, 18 and 36 steps with 2x2, 4x4 and 8x8, and the quarter of a cone (`SM_Angle_1x1_D`) has 25. The numbers of sides are in `constants/aimbeast/blocks.json` as those of a full circle, and `core/geometry/src/rounds.rs` reckons the corners from them.
Played scenarios use these sides, because the games only know the triangles. Conversions still take 16, because a block of KovaaKs costs more with each side.
All corners are where the game has them, at most 0.001 cm beside, and there are as many corners and triangles. The hollow corners have as many steps as the quarters, but the game bends them a little less than a circle: in their middle, theirs is
up to 1% of the radius beside ours, which is 2, 4 and 8 cm with 2x2, 4x4 and 8x8.

**How the flat sides are cut into triangles** is only known for the five plain boxes. For the others, AimPort begins at the axis or at the first corner of each side. In 4,000 cases each with 13 kinds of blocks, compared with the library of the game and its
meshes (2026-12-28), that never changed what a look meets (3 of 52,000 were beside an edge). A capsule or a ball on a way stops at the same place in 93 to 99.7% of the cases, and else mostly within 1 cm: of two triangles that are almost equally far, the library takes the one that is more against the
way, and then the first one in its tree (0x18010ebd0). The way out of a body that is already in a block differs in 2 to 15%, because that begins with the triangle in which it is the deepest.

| Class | Local AABB min -> max (cm) | Base size X x Y x Z (cm) | Pivot | Def. scale | Objects n |
|---|---|---|---|---|---:|---:|
| `SM_Angle_1x1_A` | (0,-100,0) -> (100,0,100) | 100 x 100 x 100 | corner | (1,1,1) | 2 |
| `SM_Angle_1x1_B` | (0,-100,0) -> (100,0,100) | 100 x 100 x 100 | corner | (1,1,1) | 11 |
| `SM_Angle_1x1_C` | (0,-100,0) -> (100,0,100) | 100 x 100 x 100 | corner | (1,1,1) | 0 |
| `SM_Angle_1x1_D` | (0,-100,0) -> (100,0,100) | 100 x 100 x 100 | corner | (1,1,1) | 0 |
| `SM_Angle_1x1_E` | (0,-100,0) -> (100,0,100) | 100 x 100 x 100 | corner | (1,1,1) | 0 |
| `SM_Angle_2x2` | (0,-200,0) -> (200,0,100) | 200 x 200 x 100 | corner | (1,1,1) | 134 |
| `SM_Angle_4x4` | (0,-400,0) -> (400,0,100) | 400 x 400 x 100 | corner | (1,1,1) | 16 |
| `SM_Cube_1x1` | (0,-100,0) -> (100,0,100) | 100 x 100 x 100 | corner | (1,1,1) | 196 |
| `SM_Cube_1x1_P` | (0,-100,0) -> (100,0,200) | 100 x 100 x 200 | corner | (1,1,1) | 0 |
| `SM_Cylinder_2x2` | (-100,-100,0) -> (100,100,100) | 200 x 200 x 100 | centered-XY, base Z=0 | (1,1,1) | 93 |
| `SM_Cylinder_4x4_A` | (-200,-200,0) -> (200,200,100) | 400 x 400 x 100 | centered-XY, base Z=0 | (1,1,1) | 4 |
| `SM_Cylinder_4x4_B` | (-200,-200,0) -> (200,200,125) | 400 x 400 x 125 | centered-XY, base Z=0 | (1,1,1) | 5 |
| `SM_Cylinder_4x4_C` | (-200,-200,0) -> (200,200,125) | 400 x 400 x 125 | centered-XY, base Z=0 | (1,1,1) | 0 |
| `SM_Cylinder_4x4_D` | (-200,-200,0) -> (200,200,200) | 400 x 400 x 200 | centered-XY, base Z=0 | (1,1,1) | 0 |
| `SM_Platform_2x2_H` | (0,-200,0) -> (200,0,100) | 200 x 200 x 100 | corner | (1,1,1) | 1 |
| `SM_Platform_2x2_P` | (0,-200,0) -> (200,0,200) | 200 x 200 x 200 | corner | (1,1,1) | 0 |
| `SM_Platform_2x2_R_In` | (0,-200,0) -> (200,0,100) | 200 x 200 x 100 | corner | (1,1,1) | 24 |
| `SM_Platform_2x2_R_Out` | (0,-200,0) -> (200,0,100) | 200 x 200 x 100 | corner | (1,1,1) | 12 |
| `SM_Platform_4x4` | (0,-400,0) -> (400,0,100) | 400 x 400 x 100 | corner | (1,1,1) | 622 |
| `SM_Platform_4x4_Border` | (0,-400,0) -> (400,0,125) | 400 x 400 x 125 | corner | (1,1,1) | 0 |
| `SM_Platform_4x4_P` | (0,-400,0) -> (400,0,200) | 400 x 400 x 200 | corner | (1,1,1) | 0 |
| `SM_Platform_4x4_R_In` | (0,-400,0) -> (400,0,100) | 400 x 400 x 100 | corner | (1,1,1) | 0 |
| `SM_Platform_4x4_R_Out` | (0,-400,0) -> (400,0,100) | 400 x 400 x 100 | corner | (1,1,1) | 0 |
| `SM_Platform_8x8_R_In` | (0,-800,0) -> (800,0,100) | 800 x 800 x 100 | corner | (1,1,1) | 0 |
| `SM_Platform_8x8_R_Out` | (0,-800,0) -> (800,0,100) | 800 x 800 x 100 | corner | (1,1,1) | 0 |
| `SM_Sphere_2x2` | (-99.93,-99.93,-100) -> (99.93,99.93,100) | 199.86 x 199.86 x 200 | centered-XYZ | (1,1,1) | 3 |
| `SM_Torus_2x2` | (-125,-125,-25) -> (125,125,25) | 250 x 250 x 50 | centered-XYZ | (1,1,1) | 0 |
| `SM_Tube_2x2` | (-100,-100,0) -> (100,100,100) | 200 x 200 x 100 | centered-XY, base Z=0 | (1,1,1) | 27 |
| `SM_Wall_1x4` | (0,-100,0) -> (100,0,400) | 100 x 100 x 400 | corner | (1,1,1) | 18 |
| `SM_Wall_2x4` | (0,-200,0) -> (200,0,400) | 200 x 100 x 400 | corner | (1,1,1) | 0 |
| `SM_Wall_4x4` | (0,-400,0) -> (400,0,400) | 400 x 100 x 400 | corner | (1,1,1) | 697 |
| `SM_Wall_Corner_1x4` | (0,-100,0) -> (100,0,400) | 100 x 100 x 400 | corner | (1,1,1) | 4 |
| `SM_Terrain_4x4_A` | (0,-400,0) -> (400,0,137.54) | 400 x 400 x 137.54 | corner | (1,1,1) | 0 |
| `SM_Terrain_4x4_B` | (0,-400,0) -> (400,0,115.70) | 400 x 400 x 115.70 | corner | (1,1,1) | 0 |
| `SM_Terrain_4x4_C` | (0,-400,0) -> (400,0,100.48) | 400 x 400 x 100.48 | corner | (1,1,1) | 0 |

- **[confirmed]** Never placed in the 44-file corpus (18 classes): `SM_Angle_1x1_C`,
  `SM_Angle_1x1_D`, `SM_Angle_1x1_E`, `SM_Cube_1x1_P`, `SM_Cylinder_4x4_C`,
  `SM_Cylinder_4x4_D`, `SM_Platform_2x2_P`, `SM_Platform_4x4_Border`,
  `SM_Platform_4x4_P`, `SM_Platform_4x4_R_In`, `SM_Platform_4x4_R_Out`,
  `SM_Platform_8x8_R_In`, `SM_Platform_8x8_R_Out`, `SM_Torus_2x2`, `SM_Wall_2x4`,
  `SM_Terrain_4x4_A`, `SM_Terrain_4x4_B`, `SM_Terrain_4x4_C` (Objects totals table,
  §2.4; all are present in the asset catalog).
- **[confirmed]** Exact sphere bound is `99.93`, not `100` (`SM_Sphere_2x2`
  ExtendedBounds); `SM_Torus_2x2` extends 25 cm beyond its 2x2 footprint in XY
  (±125) and is only 50 cm tall (±25). `SM_Terrain_4x4_A/B/C` differ only in
  height bound (137.54 / 115.70 / 100.48 cm).
- **[confirmed]** Special block actors (not `SM_*` mesh blocks):
  - `Invisible_Block`, `Kill_Block`, `End_Game_Block`: share the `SM_Cube_1x1`
    mesh bounds `(0,-100,0) -> (100,0,100)` (corner pivot, default scale 1);
    `Invisible_Block` is used in `InvisibleWalls` (293 elements).
  - `AI_Spawn`, `AI_Spawn_BotPreview`, `P_Spawn`: sphere component with Engine
    `Sphere` radius 50 cm (bounds `(-50,-50,-50) -> (50,50,50)`) plus an `Arrow`
    component (`ArrowSize 3.0`, `ArrowLength 50.0`) giving orientation; every
    placed instance in the corpus uses transform scale `(0.2, 0.2, 0.2)`
    (`docs/aimbeast-sgo-format.md` §9.4; extracted `Sphere` asset and block
    blueprint JSONs). `AI_Spawn_BotPreview` is never placed in the corpus
    [confirmed by corpus count 0; editor-preview role inferred from name].
  - Collision responses (Blueprint `BodyInstance` assets): `Invisible_Block` uses a
    custom profile with `Visibility = Ignore` and `Projectile = Ignore`, other
    channels not overridden [inferred: blocks player/WorldStatic but not shots; the
    exact channel mask is unresolved]; `Kill_Block` and `End_Game_Block` set
    `WorldStatic = Ignore`, `Visibility/Camera/WallDetection = Ignore`,
    `WorldDynamic/Pawn/PhysicsBody/Vehicle/Destructible = Overlap` (trigger-style
    blocks) [confirmed asset JSON; gameplay role inferred]; `AI_Spawn`/`P_Spawn`
    sphere components ignore all responses except `AI_Spawn` Destructible
    Overlap [confirmed asset JSON; runtime role inferred].
  - Per-block gameplay code: `AI_Spawn` CDO `GroupID = 1`, and it owns
    `LineTraceSingle` / `UpdateGroundPoint` / `GroundPoint` / `GroundDistance` /
    `GroupID` / `SpawnID` (`docs/aimbeast-decompiled-gaps.md` §2.6);
    `P_Spawn` only has `ReceiveBeginPlay` (no trace found)
    (`docs/aimbeast-sgo-format.md` §9.1/§9.4; gaps §2.6) [confirmed Blueprint
    inventories].

#### 2.3 Blueprint and mesh asset catalog

- **[confirmed]** Pakchunk 104 `Editor/Blocks` contains 42 block blueprint JSONs:
  35 mesh blocks (32 `SM_*` + 3 `SM_Terrain_4x4_*` blueprints referencing
  `Terrain_Block_4x4_*` meshes) and 7 special blueprints: `AI_Spawn`,
  `AI_SpawnSettings`, `AI_Spawn_BotPreview`, `End_Game_Block`, `Invisible_Block`,
  `Kill_Block`, `P_Spawn`. `AI_SpawnSettings` is a non-placeable settings/config
  Blueprint and never appears in `.map` class arrays [confirmed: asset JSON files].
- **[confirmed]** Every `SM_*` block blueprint has a StaticMeshComponent whose
  StaticMesh is the same-named mesh; no relative location/rotation/scale override,
  no extra component with gameplay data was found in the blueprint JSON
  (default instance relative transform identity, scale `(1,1,1)`).
- **[confirmed]** Other `Editor/Blocks` subdirectories provide the other map
  element types: `Container` (`Container`, `ContainerSettings`, `Container_Struct`),
  `Image_Block` (`Image_Block`, `Image_Block_M`, `Image_Block_SM`,
  `Image_Block_Settings`, `Empty_Texture_Grid_T`), `LaunchPad`
  (`LaunchPad`, `LaunchPadMesh`, `LaunchPadSettings`, `LaunchPad_Mat`,
  `Jump_Pad_Struct`), `Teleporter` (`Teleporter`, `TeleporterMesh`,
  `TeleporterSettings`, `Teleporter_Struct`,
  `Teleporter_Mat`), `Thumbs` (default thumbnails include `Dynamic_Block`,
  `Image_Plane`, `Jump_Pad`, `Player_Spawn`, `Prefab`, `Teleporter`) and
  `Materials` (`End_Block_M`, `Green_M`, `Invisible_M`, `Kill_Block_M`, `Red_M`).
  Only `JumpPads`, `Teleporters`, `Containers`, `Image Planes` appear as records
  in `.map`; `Containers` is always empty and `Image Planes` never serialized.
- **[unresolved]** `SM_M_E_Grid` is a mesh asset (`Editor/Meshes`, ExtendedBounds
  extent `(25000, 25000, 0)` with no usable origin/box data in the extracted JSON)
  with no `Editor/Blocks` blueprint and no occurrence in any `.map`; its gameplay
  bounds and role are unresolved (it may be an editor grid helper).

#### 2.4 Observed usage of block classes and transforms in the corpus

- **[confirmed]** `Objects` totals per class (all 44 `.map` files; script and
  `docs/aimbeast-sgo-format.md` §9.3): `SM_Wall_4x4` 697, `SM_Platform_4x4` 622,
  `SM_Cube_1x1` 196, `SM_Angle_2x2` 134, `SM_Cylinder_2x2` 93, `SM_Tube_2x2` 27,
  `SM_Platform_2x2_R_In` 24, `SM_Wall_1x4` 18, `SM_Angle_4x4` 16,
  `SM_Platform_2x2_R_Out` 12, `SM_Angle_1x1_B` 11, `SM_Cylinder_4x4_B` 5,
  `SM_Cylinder_4x4_A` 4, `SM_Wall_Corner_1x4` 4, `SM_Sphere_2x2` 3,
  `SM_Angle_1x1_A` 2, `SM_Platform_2x2_H` 1; the other 18 classes 0.
- **[confirmed]** Observed per-class instance scales (top frequencies from the
  corpus; `x`/`y`/`z` ranges where recorded):

  | Class | n | Scale ranges (x, y, z) | Most frequent scales (count) |
  |---|---:|---|---|
  | `SM_Wall_4x4` | 697 | 0.20..1.00, 1.00..10.00, 0.04..4.75 | (1,1,1)x524, (1,2,1)x38, (1,1.5,1)x32, (1,5,3)x17 |
  | `SM_Platform_4x4` | 622 | 0.50..19.50, 0.75..10.00, 1.00..15.00 | (1,1,1)x565, (5,6,1)x9, (0.5,7.25,1)x6, (5.5,1,15)x5 |
  | `SM_Cube_1x1` | 196 | 0.25..64.00, 0.50..64.00, 0.25..22.00 | (1,2,8)x20, (1,1,8)x16, (4,1,8)x8, (1,4,6.5)x6 |
  | `SM_Angle_2x2` | 134 | 0.12..6.00, 0.12..12.00, 0.25..16.00 | (1,0.5,8)x36, (0.5,1,8)x36, (0.5,0.5,8)x24, (0.12,0.12,0.25)x8 |
  | `SM_Cylinder_2x2` | 93 | 0.75..24.00, 0.75..24.00, 0.50..22.00 | (1.5,1.5,0.5)x32, (1.25,1.25,0.5)x32, (0.75,0.75,8.25)x16, (2,2,2)x6 |
  | `SM_Tube_2x2` | 27 | 5.00..35.00, 5.00..35.00, 0.50..48.00 | (30,30,1)x5, (22,22,0.75)x2, (14,14,1)x2, (5,5,1)x2 |
  | `SM_Platform_2x2_R_In` | 24 | 0.10..12.00, 0.10..12.00, 0.50..22.00 | (0.75,0.75,10)x6, (0.25,0.25,10)x4, (4,4,2)x4, (0.1,0.1,0.5)x4 |
  | `SM_Wall_1x4` | 18 | - | (1,1,3.75)x16, (1,1,2.5)x2 |
  | `SM_Angle_4x4` | 16 | 1.50..2.00, 1.50..2.00, 8.00..16.75 | (2,2,12)x6, (1.5,1.5,16.75)x4, (2,2,14)x4, (2,2,8)x2 |
  | `SM_Platform_2x2_R_Out` | 12 | - | (0.25,0.25,10)x8, (0.25,0.25,0.5)x4 |
  | `SM_Angle_1x1_B` | 11 | - | (1,1,1)x8, (2,16,1)x2, (1.75,1,1.75)x1 |
  | `SM_Cylinder_4x4_B` | 5 | - | (4.1,4.1,1)x2, (1,1,1)x1, (8.2,8.2,1)x1, (16,16,1)x1 |
  | `SM_Cylinder_4x4_A` | 4 | - | (12,12,1)x3, (10.5,10,1)x1 |
  | `SM_Wall_Corner_1x4` | 4 | - | (1,1,1.3)x4 |
  | `SM_Sphere_2x2` | 3 | - | (2.75,2.75,2.75)x2, (1,1,1)x1 |
  | `SM_Angle_1x1_A` | 2 | - | (2,2,8)x2 |
  | `SM_Platform_2x2_H` | 1 | - | (1,1,1)x1 |

  Non-uniform scaling is routine in real maps (e.g. `SM_Cube_1x1` up to 64x64 in
  XY and 22 in Z, `SM_Wall_4x4` up to 10 in Y and 4.75 in Z) [confirmed: corpus
  statistics].
- **Mirrored blocks.** A scale below 0 mirrors a block at its origin, so a wall of -10 in Y goes to the other side of it
  [inferred: 29 blocks in 13 of 300 Workshop scenarios have one, all of them boxes. 17 are in line with more of the
  other blocks like this than without the mirror, none with fewer, and 12 with as many]. Boxes, cylinders, tubes and balls
  keep their shape in a mirror, so they are converted exactly. Any other mirrored block is left out and reported. No known
  scenario has one.
- **[confirmed]** `Invisible_Block` (InvisibleWalls, n=293): scales from `(0.0,
  0.2, 0.25)` up to `(65.75, 54.0, 17.25)`; most frequent `(1,2,8)`x72,
  `(0.25,3,10)`x53, `(1,1,7.5)`x36, `(2.5,16.25,1)`x8, `(1,2,8.5)`x7,
  `(65.75,21,1)`x6, `(4,2,1)`x5, `(1,16,8)`x4 (`docs/aimbeast-sgo-format.md` §9.4
  and corpus stats).
- **[confirmed]** `AI_Spawn` (n=11748): scale is always `(0.2, 0.2, 0.2)`; rotation
  is identity (`|w| = 1`) in 996 cases, otherwise dominated by yaw 180 (7182), 0
  (1791), 90 (525), -180 (283), plus small yaw offsets (e.g. +-175 x51, +-170 x49,
  +-160 x47). `P_Spawn` (n=44): scale always `(0.2, 0.2, 0.2)`; quaternions
  identity `(0,0,0,1)`x32, `(0,0,-0.707,0.707)`x9 (yaw -90),
  `(0,0,0.707,0.707)`x2 (yaw +90), `(0,0,-1,0)`x1 (yaw 180)
  (`docs/aimbeast-sgo-format.md` §9.4; script corpus).

### 3. Mapping table: KovaaKs map objects <-> Aimbeast blocks

#### 3.1 KovaaKs JSON brushes

| KvK JSON object | Aimbeast target | Size/pivot/rotation adjustment | Status |
|---|---|---|---|
| `brush` `Cube`, role `Default` (solid, 21671) | `Objects` `SM_Cube_1x1` (or `SM_Wall_*`, `SM_Platform_*`, `SM_Cube_1x1_P`, `SM_Angle_*` for thin/large walls, floors, steps) | Exact box mapping in §3.3; `SM_Cube_1x1` corner pivot matches JSON Cube min corner, `T_ab = L - R*(S_ab * a_min)`, `S_ab = S_kvk` for identity `R` | confirmed for Cube/box geometry; block choice among SM_* variants inferred |
| `brush` `Cylinder` (1064), `Tube` (656) | `SM_Cylinder_2x2` / `SM_Cylinder_4x4_A/B/C/D`, `SM_Tube_2x2` | Centered-XY, base-Z=0 vs JSON min-corner location; shift by `R*(S * a_min)` per §3.3. JSON base mesh size for these meshes is unresolved, so scale derivation from `scale` alone is not confirmed (fit to measured world AABB) | inferred (class choice); unresolved (base dims/pivot) |
| `brush` `Sphere` (104) | `SM_Sphere_2x2` | Centered-XYZ bounds ±99.93 XY, ±100 Z; JSON Sphere base size/pivot unresolved; fit by world AABB center/radius | inferred; JSON base dims unresolved |
| `brush` `Torus` (117) | `SM_Torus_2x2` | Centered-XYZ bounds ±125 XY, ±25 Z | inferred; JSON base dims unresolved |
| `brush` `Ramp` (625), `DoubleRamp` (841), `RampConcave` (340), `RampConvex` (204), `HalfRamp` (33), `HalfDiagonalRamp` (65) | no ramp block in catalog; approximate with box blocks or `SM_Angle_*` | Only AABB box fit possible; ramp slope/visual lost | unresolved / lossy (no equivalent) |
| `brush` `WedgeA/B/C/E` (15/64/444/8), `Concave` (438) | none (no wedge/concave block) | Box/AABB approximation only | unresolved / lossy |
| `brush` `CornerA/B` (12/290) | candidate `SM_Angle_1x1_*` / `SM_Angle_2x2` only by name shape | No confirmed geometric equivalence; scale/pivot from `SM_Angle` bounds | unresolved |
| `brush` `StairsA/B/Convex/Spiral` (5/101/84/14) | none | Box/stair-step approximation only | unresolved / lossy |
| `brush` `TruncatedPyramid` (173), `QuadPyramid` (92), `TriPyramid` (6), `Cone` (212) | none | AABB box approximation only | unresolved / lossy |
| `brush` `Dome` (58), `Hemisphere` (22), `QuarterHemisphere` (10) | none (no hemisphere block) | AABB box approximation only | unresolved / lossy |
| `brush` `WideCapsule` (185), `NarrowCapsule` (8) | none (no capsule block) | AABB box approximation only | unresolved / lossy |
| `brush` `Pipe` (84), `Pipe90` (19), `Pipe180` (35), `Trim` (84), `Trim90In` (18), `Trim90Out` (36) | none | AABB box approximation only | unresolved / lossy |
| `brush` with `procedural` custom mesh (15739 items) | convex block (at most 32 corners), or thin `SM_Cube_1x1` boxes and wedges for a flat drawing (`docs/porting-followup.md` C-053) | Bodies with more corners are left out; colours lost | confirmed; lossy |
| `brush` role `Clip` | `InvisibleWalls` `Invisible_Block` (blocks player, Projectile/Visibility ignore) | Same corner-box formula as Cube; `Invisible_Block` exact bounds are `SM_Cube_1x1` | inferred (collision channels approximated; see §7) |
| `brush` role `WeaponClip` | none confirmed (no block that blocks only shots while passing players) | Do not use `Invisible_Block` (ignores Projectile); a solid block blocks players too | unresolved / lossy |
| `brush` role `DefaultNoCollision` | none (no visual-only non-colliding block in catalog) | Dropped or approximated by non-block asset | unresolved / lossy |
| `brush` role `FullClip` | none exact; closest solid `SM_*` block (blocks both) or `Invisible_Block` (player only, not shots) | Semantics differ either way | inferred / lossy |

- **[confirmed]** Brush counts per mesh are from `docs/kovaaks-sce-format.md`
  §5.1 (`Cube` 21671, ... `StairsA` 5 and the other 36 names listed there).
- **[inferred]** There is no Aimbeast block matching the visual/collision
  distinction of `DefaultNoCollision` or the shot-only filter of `WeaponClip`:
  the 35 mesh blueprints are solid blocks (mesh defaults) plus `Invisible_Block`;
  no Blueprint collision profile matching "Projectile Block + Pawn Ignore" was
  found in the block assets. Exact runtime behavior of the custom profiles is
  [unresolved].

#### 3.2 KovaaKs JSON non-brush objects and Reflex items

| KvK JSON object / Reflex item | Aimbeast target | Notes | Status |
|---|---|---|---|
| JSON `gameObject` `SpawnPoint` | `PSpawnPoints` (`P_Spawn`) or `AISpawnPoints` (`AI_Spawn`) | See §4: team == `PlayerTeam` are player candidates (one becomes `P_Spawn`), all remaining spawns become `AI_Spawn` | confirmed for team split; inferred for selection/placement |
| JSON `gameObject` `SpawnVolume` (2107) | no volume record in `Map_C`; approximate by rasterizing the box into `AI_Spawn` points | SpawnVolume goes from its `location`, a corner, `scale*100` uu along each axis (C-018), rotation turns bots; no volume sampling code was found in `AI_Spawner_Manager` (only `AI_Spawn` point actors) | unresolved mapping / lossy |
| JSON `Waypoint` (1963) | none | No waypoint record in `.map`; `Path`/`LoopingPath` semantics lost | confirmed absent in `.map`; lossy |
| JSON `Hurt` (92: `Kill`, `Damage`, `Cooldown`) | candidate `Kill_Block` or `End_Game_Block` (Overlap trigger volumes, cube bounds) | Mapping which of the two corresponds to Hurt (and whether damage without kill is representable) is not confirmed; `Cooldown`/non-lethal damage have no field | inferred (Kill_Block/End_Game_Block as trigger), unresolved details, lossy |
| JSON `JumpPad` (86: `Target`) | `JumpPads` array element (`Jump_Pad_Struct`) | Struct has Transform, `ShowinGame?`, MinHeight/MaxHeight/MinAngle*/MaxAngle*/Direction*; Target name/path is lost; corpus pads all have angles 0 and Direction 0, heights 1200/1800 | inferred; lossy |
| JSON `Teleporter` (297: `Target`, `TeleportDelay`) | `Teleporters` array element (`Teleporter_Struct`) | Struct has Transform, `ShowInGame`, `ResetVelocity`, `RandomizeOutIds`, `ResetRotation`, `ID`, `OutIDs[]`, `OutWeights[]`; Target/delay have no direct fields; corpus only one element (OutIDs empty) | inferred; lossy |
| JSON `Water` (5), `TextLabel` (1), `SmileyPoint` (4), `SmilePoint` (3), `Eye` (2) | block for `Water` | Decoration only in KvK; no `.map` equivalent | confirmed decorative (`docs/kovaaks-sce-format.md` §4.8); `Water` is a box, the others are dropped (C-060) |
| JSON `prop` (867; 60 model names, optional `EnableCollision`) | blocks | No prop record class in `.map`; built from boxes without textures | confirmed absent in `.map`; lossy (C-060) |
| Reflex `brush` (convex polyhedron, collision + faces visual) | `Objects` `SM_*` block(s): AABB fit to a box block, or OBB/quaternion fit if a rotated box can be recovered from vertices | Reflex world vertices map `(Xr,Yr,Zr)->(Zr,Xr,Yr)`; axis-aligned boxes map to box blocks exactly if bounds match an `SM_*` shape (generally scaled `SM_Cube_1x1`); 6-vertex triangular-prism and non-box 8-vertex brushes have no exact block; face flags/materials lost | inferred; exact for boxes, lossy otherwise |
| Reflex `entity` `PlayerSpawn` | `P_Spawn` if spawn team == scenario `PlayerTeam`, otherwise `AI_Spawn` | See §4.2/§4.5; Reflex has no separate spawn-point class | confirmed team-key mapping; inferred for conversion |
| Reflex `entity` `WorldSpawn` (819) | none | `playersMin/Max`, sky/fog/mode flags, `title`, `ownerString`, `targetGameOverCamera` have no `.map` fields | confirmed absent; lossy |
| Reflex `entity` `CameraPath` (795) | none | No camera path record | confirmed absent; lossy |
| Reflex `entity` `Effect` (410) | none | No effect record | confirmed absent; lossy |
| Reflex `entity` `Target` (590) | none | Aimbeast bots (including targets) are spawned by the scenario at `AI_Spawn` points, not from map `Target` entities; KvK's use of `Target` is unverified | unresolved role; unsupported |

#### 3.3 Exact box conversion formulas (both directions)

Let an Aimbeast block instance have class bounds `a_min = (minx, miny, minz)` and
`a_max = (maxx, maxy, maxz)` in cm from the §2.2 table, Transform `(T, q, S_ab)`,
and let the corresponding KovaaKs JSON `Cube` brush have `location = L`,
`rotation = (rx, ry, rz)` (Roll, Pitch, Yaw degrees), `scale = S_kvk`. Define
`R = M_json(rx,ry,rz)` (§1.2) and `R(q)` the quaternion matrix (§1.4); component-wise
products (`*` on vectors) are Hadamard products.

**KovaaKs JSON -> Aimbeast** [confirmed derivation; exact for boxes, verified by
substituting the two world formulas]:

```
S_ab = (a_max - a_min) * S_kvk / 100          (component-wise)
q_ab = quat_from_frotator(Roll = rx, Pitch = ry, Yaw = rz)
T_ab = L - R(q_ab) * (S_ab * a_min)
```

For `SM_Cube_1x1` (`a_min = (0,-100,0)`, `a_max = (100,0,100)`) with identity
rotation: `S_ab = S_kvk` and `T_ab = (Lx, Ly + 100*Sy, Lz)`. The local corner
`a_min` of the corner-pivot blocks lies below/left of the pivot, so the Aimbeast
translation is shifted relative to the JSON min corner; JSON `location` = min
corner (same world box).

**Aimbeast -> KovaaKs JSON** [confirmed derivation]:

```
R = R(q)                                       (quaternion rotation matrix)
S_kvk = (a_max - a_min) * S_ab / 100
L_kvk = T_ab + R * (S_ab * a_min)
(Roll, Pitch, Yaw) = frotator_from_quat(q)     (§1.4)
rotation_string = "Roll, Pitch, Yaw"
```

For `SM_Cube_1x1` with identity rotation: `S_kvk = S_ab` and
`L_kvk = (Tx, Ty - 100*Sy, Tz)`. For centered-XY blocks (`SM_Cylinder_2x2`,
`SM_Cylinder_4x4_*`, `SM_Tube_2x2`) `a_min = (-R,-R,0)`, `a_max = (R,R,H)`, so
`L = T - R*(S_ab * (R,R,0))` places the JSON min corner correctly; for the fully
centered `SM_Sphere_2x2` (`a_min = (-99.93,-99.93,-100)`, `a_max =
(99.93,99.93,100)`) and `SM_Torus_2x2` (`a_min = (-125,-125,-25)`,
`a_max = (125,125,25)`) the same formula applies. Note that for shaped blocks this
AABB conversion still only places the block's bounding volume; actual JSON brush
geometry is the `Cube` box.

**Reflex -> Aimbeast** [confirmed coordinate mapping; box reconstruction inferred]:

```
P_ue = (Zr, Xr, Yr)                            for every vertex / point
position_ue = (pos.z, pos.x, pos.y)            for PlayerSpawn position
yaw_ue = angles[0] mod 360                     (pure-yaw case; pitch/roll unresolved)
q = (0, 0, sin(yaw/2), cos(yaw/2))
```

For an axis-aligned Reflex box with Reflex extents `(dx, dy, dz)` in Xr/Yr/Zr
(`dx` lateral, `dy` vertical, `dz` depth), the UE AABB is `(dz, dx, dy)` in
X/Y/Z and the block scale for a chosen `SM_*` class is
`(dz, dx, dy) / (a_max - a_min)` with translation `T = min_corner_ue - R(q) *
(S * a_min)` (for an unrotated box `R = I`). For a rotated Reflex box, `q` must be
recovered from the brush orientation (e.g. orthogonal face normals mapped to the
block's local axes) before applying the same formula; no automated OBB fit was
validated for arbitrary Reflex brushes in this pass [unresolved method details].

**Aimbeast -> Reflex** [confirmed coordinate mapping; generation inferred]:

```
(Xr, Yr, Zr) = (Yj, Zj, Xj)                    for every vertex / point
angles = (UE_yaw, pitch, roll) with component 0 = UE_yaw mod 360
```

Aimbeast blocks have no Reflex equivalent as blocks: emit each `SM_*` block as a
world-space convex box (8 vertices transformed by `T + R(q)*(S*local)` then mapped
`(Xr,Yr,Zr) = (Yj,Zj,Xj)`), faces with outward normals, and the standard hex flag
`0x00000000`; scales are baked into the vertices. A rotated Aimbeast quaternion
maps to a rotated Reflex box (no Euler conversion needed). `P_Spawn`/`AI_Spawn`
become `PlayerSpawn` entities with `position = (Ty, Tz, Tx)` and
`angles = (yaw, 0, 0)` where yaw comes from §1.4 (`frotator_from_quat`); the
pitch/roll components cannot be represented faithfully because Reflex angle
components 1/2 are [unresolved].

#### 3.4 Unsupported and lossy mapping cases (summary)

Detailed list in §6. Major cases:

- **[confirmed]** JSON non-`Cube` brush shapes (36 mesh names) and `procedural`
  custom meshes have no 1:1 Aimbeast block; only an AABB/box approximation or a
  name-based nearest block is possible. Reflex arbitrary convex brushes likewise
  have no exact block. Shaped Aimbeast blocks (`SM_Angle_*`, terrain, torus) have
  no exact JSON mesh equivalent.
- **[confirmed]** Visual face material information (JSON `materialSets`/`procedural`
  tangents/UVs; Reflex face flags/material token) has no `.map` field.
- **[confirmed]** JSON `brush` roles `WeaponClip` and `DefaultNoCollision` have no
  matching block; `Clip` maps only approximately to `Invisible_Block`, `FullClip`
  to a solid block/`Invisible_Block` approximation.
- **[confirmed]** JSON `Waypoint`, `Water`, `TextLabel`, `SmileyPoint`,
  `SmilePoint`, `Eye`, `prop` objects and Reflex `WorldSpawn`, `CameraPath`,
  `Effect`, `Target` have no `.map` records; they are dropped.
- **[inferred]** `SpawnVolume` has no `.map` record and no volume-point sampling
  was found in the spawner; it must be approximated by point spawns.
- **[confirmed]** `Hurt` maps only approximately to `Kill_Block`/`End_Game_Block`;
  `JumpPad`/`Teleporter` map to struct records whose fields (`Target`,
  `TeleportDelay`, `Direction`, angle fields) do not carry the KvK semantics
  directly.

### 4. Spawns

#### 4.1 KovaaKs JSON spawns

- **[confirmed]** `SpawnPoint` is a `gameObject` (61549 in the JSON corpus) with
  properties `Name` (str), `TeamMask` (int), `Path` (str), `LoopingPath` (bool),
  `PermittedCharacterProfiles` (str), `Weight` (float, missing in ~1591 older
  objects); local `location`/`rotation`/`scale` are the spawn transform
  (`docs/kovaaks-sce-format.md` §4.8, §5.1). `SpawnVolume` (2107) has the same six
  keys and is a box volume whose half-extent is `scale * 100` uu; its rotation
  turns bots, and `PermittedCharacterProfiles` filters characters
  (`docs/kovaaks-sce-format.md` §4.8).
- **[confirmed]** `TeamMask` distribution over all JSON SpawnPoints: `2` x59861,
  `1` x1633, `0` x39, `63` x12, `4` x4; `LoopingPath=true` in 202 of 61549
  (`docs/kovaaks-sce-format.md` §4.8). Scenario `PlayerTeam` is 1 in 383
  scenarios and 2 in 30 (`docs/kovaaks-semantics.md` §2.4).
- **[confirmed]** Classification rule used for conversion and measurement: every
  spawn whose team mask equals the scenario's `PlayerTeam` is a player-spawn
  candidate; all remaining spawns are bot spawns. Evidence/examples:
  - `AAA 1wall6targets TE` (JSON v1.0.0, `PlayerTeam 1`): `TeamMask 1` x2 at
    `(-960,0,0)` and `(960,0,0)`; `TeamMask 2` x3660 [corpus statistic].
  - `Gridshot 3x3 30s` (JSON v0.0.7, `PlayerTeam 1`, `BotTeams [2,2,2]`):
    `TeamMask 1` x1 at `(-6000,0,-12)` rot 0; `TeamMask 2` x9 at `x=-2944`,
    `y in {-384, 0, 384}`, `z=244`, rot 0 (Weight absent/null in this version).
  - `GridShot 5x5 45s`: 26 spawns; `TeamMask 2` x25 at `x=-2944`, `y` stepping
    384, top row `z=628`.
  - `Pasu Track Extrasmooth TE` (JSON, `PlayerTeam 1`, `BotTeams [2]`): `TeamMask 1`
    at `(-231.999924, 135, 310.999847)`; `TeamMask 2` at `(528, 135, 374.999847)`
    with yaw -179.999954 [corpus statistic].
- **[unresolved]** How KovaaKs selects the player spawn when several spawns share
  `TeamMask = PlayerTeam` (e.g. the two mask-1 spawns in `AAA 1wall6targets TE`).
  `porting_map_scale.py` uses a deterministic heuristic: among player candidates,
  pick the one farthest from the bot-spawn centroid (ties by file order); remaining
  candidates count as bots. The in-game selection rule is not documented.
- **[inferred]** Spawn `location` is the spawn position in cm; `rotation` follows
  the JSON (Roll, Pitch, Yaw) convention. `scale` on `SpawnPoint`/`SpawnVolume` is
  the volume half-extent for volumes (§4.8 doc) and is not a character scale.

#### 4.2 KovaaKs Reflex spawns

- **[confirmed]** Spawns are `PlayerSpawn` entities (447824 in the 814-map doc
  snapshot) with `Vector3 position`, optional `Vector3 angles`, team booleans
  (`teamA`/`TeamA`, `teamB`/`TeamB`, both casings; one of the two keys per spawn,
  value always `"0"`), optional `initialSpawn` (4019), `path` (242),
  `loopingPath` (210), and mode flags (`modeCTF`/`modeFFA`/`modeTDM`/`mode1v1`/
  `modeRace`/`mode2v2`, 249018 each) (`docs/kovaaks-sce-format.md` §5.2; corpus
  scan). There are no separate volume or waypoint entities; `Target` entities are
  not used as spawn points in the conversion.
- **[confirmed]** Team key mapping: `teamB`/`TeamB` key = team 1 (`TeamMask 1` in
  JSON); `teamA`/`TeamA` key = team 2 (`TeamMask 2`). Corpus key counts:
  `teamA`/`TeamA` ~443,470 lines, `teamB`/`TeamB` ~4,346 lines (13 corrupted
  footer-suffix lines excluded). Evidence examples:
  - `boxer.map` (`Air Angelic`, `PlayerTeam 1`): player spawn is the `teamB`-key
    spawn at Reflex raw `(-64,0,-256)` -> UE `(-256,-64,0)`, matched to JSON
    `(-256,-64,0)` yaw 90; the 4 other spawns are `teamA`-key bots.
  - `thecube.map` (`1wall5targets_pasu`, `PlayerTeam 2`, `BotTeams [1,1,1,1,1]`):
    `teamA`-key spawn at UE `(-232,144,416)` is the player; `teamB`-key 66-point
    grid are bots.
  - `cube_1wall_dense.map` (`1wall6targets TE`, `PlayerTeam 1`): `teamB`-key spawn
    at UE `(-960,0,0)` yaw 0 is the player; `teamA`-key 3660 points are bots.
- **[confirmed]** `angles` component 0 is yaw (see §1.3). For pure-yaw spawns,
  `UE_yaw = angles[0]`; examples: Reflex 180 -> JSON -179.999954 (`thecube.map`
  bots), Reflex 270 -> JSON -90, Reflex 90 -> JSON +90. `boxer.map` yaw 90 matches
  JSON yaw 90. Reflex `angles` components 1/2 are unverified as pitch/roll
  [unresolved].
- **[inferred]** Missing `angles` defaults to yaw 0 (consistent with paired JSON
  yaw 0; 60k positions lack an angles line in the doc snapshot).
- **[confirmed]** `WorldSpawn` (`playersMin`/`playersMax`, sky/fog/mode flags),
  `CameraPath`, `Effect`, `Target` are non-spawn metadata/entities; none is stored
  in Aimbeast `.map` (§3.2).

#### 4.3 Aimbeast `.map` spawn storage

- **[confirmed]** Player spawn: `PSpawnPoints` class array (always exactly one
  `P_Spawn`) paired with `PSpawnPointsTransform` (one 253-byte Transform).
  Translation in cm; Rotation quaternion; Scale3D always `(0.2, 0.2, 0.2)` in all
  44 maps. The `P_Spawn` actor has a Sphere radius 50 cm and an Arrow component
  (orientation); its Blueprint only defines `ReceiveBeginPlay` (no ground trace
  found). The runtime placement formula for the player from `P_Spawn` is
  [unresolved]. Authored Z values sit above the floor (e.g. Gridshot floor top is
  `Z=100`, `P_Spawn` Z=150; `AIR JETPACK` floor top `Z=200`, `P_Spawn` Z=225),
  consistent with an authored above-floor spawn offset, but the actual formula is
  unverified [inferred observation].
- **[confirmed]** Bot spawns: `AISpawnPoints` class array (`AI_Spawn` elements,
  1..1887 per map, 11748 total) paired with `AISpawnPointsTransform` (same index;
  Scale3D always `(0.2, 0.2, 0.2)`) and `AISpawnPointsGroups` (`int32` per spawn,
  23 distinct group ids, group 1 has 9703 of 11748). The `AI_Spawn` class is the `Editor/Blocks/AI_Spawn`
  Blueprint; it loads `GroupID`/`SpawnID` via `LoadSettings(Settings)`
  (`docs/aimbeast-sgo-format.md` §9.2, §9.3; `docs/aimbeast-decompiled-gaps.md`
  §2.6).
- **[confirmed]** `AI_Spawn` runtime placement (`docs/aimbeast-decompiled-gaps.md`
  §2.6, `AI_Spawner_Manager.GetNextSpawnPoint` and `AI_Spawn.ReceiveBeginPlay`):
  - `ReceiveBeginPlay`/spawner does a downward `LineTraceSingle` from the spawn
    actor to `Z - 10000` to get `GroundPoint` (impact point; fallback actor
    location) and `GroundDistance` (hit distance).
  - If `KeepSpawnHeightFromGround?` or `not SpawnInAir?`: bot location =
    `GroundPoint.XY` with `Z = GroundPoint.Z + LocalCurrentBotProfile.CapsuleHeightMin`.
  - Else (`SpawnInAir?` and not `KeepSpawnHeightFromGround?`): bot location = the
    `AI_Spawn` actor's own transform (its stored Z).
  - Rotation = spawn actor pitch/yaw `(0, pitch, yaw)`; spawn actor scale is kept;
    `GroundDistance` = hit distance. Bot scale uses
    `Main_GI.Routine Scale Multiplier` in `Update Bot Scale Multiplier 1`, not
    `MapScale` (`docs/aimbeast-decompiled-gaps.md` §2.6).
  - Selection order: `AI_Spawner_Manager.GetNextSpawnPoint(GroupID)` uses
    sequential `SpawnInOrderID?` wrapping `LastSpawnIndex`, else
    `GetRandomSpawn(GroupID)` (weighted, native call; its exact group semantics
    are [unresolved], Java/C++ `/Script/Aimbeast CPP_AI_Spawn_Manager` is not
    decompilable from Blueprint — `docs/aimbeast-decompiled-gaps.md` §4.4/§4.5).
  - The scenario drives groups: `BotsGroups` is a per-profile parallel array to
    `Bots` and `BotsWeight`; the spawn loop passes `BotsGroups[CurrentRndN]` as
    `GroupID` to `GetNextSpawnPoint` (`docs/aimbeast-decompiled-gaps.md` §4.4).
    `SpawnOverlapProtection*` uses `AI_Spawn` overlap queries
    (`docs/aimbeast-decompiled-gaps.md` §2.6), not map fields.
- **[confirmed]** The single `P_Spawn` / `AI_Spawn` transforms are the only spawn
  data stored in `.map`; no path, weight, character filter, path-loop or named
  spawn records exist in the format (§2.1 catalog and §9.2-§9.4 of
  `docs/aimbeast-sgo-format.md`).

#### 4.4 Spawn conversion rules

**KovaaKs JSON -> Aimbeast**

1. **[confirmed rule input]** Read scenario `PlayerTeam` (1 or 2) and all
   `SpawnPoint`/`SpawnVolume` objects (and `Waypoint` names for reference).
2. **[inferred]** Pick the player spawn: take `SpawnPoint` objects with
   `TeamMask == PlayerTeam`; if several, choose one by file order or the
   farthest-from-bots-centroid heuristic (game rule unresolved; document the
   choice). Write one `P_Spawn` at `Translation = location` (cm), rotation =
   `quat_from_frotator(location.rotation.Roll, Pitch, Yaw)` from the JSON
   rotation string, `Scale3D = (0.2, 0.2, 0.2)` (corpus invariant). The `P_Spawn`
   actor itself is a sphere with arrow; its stored location is the authored spawn
   transform (use the same units, no additional offset was validated; the runtime
   player placement formula is unresolved).
3. **[inferred]** All remaining `SpawnPoint` objects (other team masks and other
   same-team spawns) become `AI_Spawn` class entries with
   `AISpawnPointsTransform` translation = `location`, rotation =
   `quat_from_frotator(...)` from the JSON rotation, `Scale3D = (0.2, 0.2, 0.2)`,
   and `AISpawnPointsGroups[i]` = group id. Default assignment: all to group 1
   (most common in the corpus, 9703/11748), or group ids enumerated per
   `BotTeams` slot / team bucket if the ported scenario's `BotsGroups` uses more
   than one group; no confirmed equivalence between KvK `TeamMask`/`BotTeams` and
   Aimbeast group ids exists.
4. **[inferred]** Z coordinate behavior: the runtime `AI_Spawn` ground trace
   replaces Z with `GroundPoint.Z + CapsuleHeightMin` unless the bot profile has
   `SpawnInAir? = true` and `KeepSpawnHeightFromGround? = false`, in which case
   the stored translation Z is kept. Therefore (a) if the KvK spawn Z is on the
   floor, keep XY and place the spawn at the floor height / let the trace snap
   it; (b) if the KvK spawn is airborne, either use `SpawnInAir?` on the bot and
   store Z, or expect the trace to snap it to ground (lossy). `CapsuleHeightMin`
   comes from the bot profile (`.bot`), not the map, so exact final Z is not
   reproducible from the map alone.
5. **[unresolved/lossy]** `SpawnVolume` boxes: no volume spawner record exists;
   optionally rasterize the box (half-extent `scale * 100` uu) into `AI_Spawn`
   points on a chosen grid; rotation of the volume can be applied to the
   `AI_Spawn` yaw (rotation turns bots), but sampling density/step is a porting
   choice. All volume weights/filters are lost.
6. **[confirmed lost]** `Weight`, `Name`, `PermittedCharacterProfiles`, `Path`,
   `LoopingPath`, `initialSpawn`-equivalent and mode flags are not stored in
   `.map`; only scenario/bot profiles can approximate weights/characters, and
   waypoints/paths have no `.map` counterpart.

**KovaaKs Reflex v8 -> Aimbeast**

1. **[confirmed]** Convert every `PlayerSpawn` point: `position_ue =
   (pos.z, pos.x, pos.y)`; `yaw_ue = angles[0]`; quaternion `(0, 0, sin(yaw/2),
   cos(yaw/2))`; pitch/roll components (if non-zero) cannot be recovered with
   confidence (unresolved, §1.3) — drop them or leave zero. Scale3D for the
   produced Aimbeast spawn actor is `(0.2, 0.2, 0.2)`.
2. **[confirmed]** Team split: the team key present determines the team id
   (`teamB`/`TeamB` = 1, `teamA`/`TeamA` = 2). Spawns whose team id equals the
   scenario `PlayerTeam` are player candidates; all others are bots. If several
   player candidates exist, pick one as `P_Spawn` (same unresolved selection rule
   as JSON); every other spawn becomes `AI_Spawn`. Example counts: `cube_1wall_dense`
   has 1 team-1 player + 3660 team-2 bots; `boxer` has 1 team-1 player + 4 team-2
   bots; `thecube` (`PlayerTeam 2`) has 1 team-2 player + 66 team-1 bots.
3. **[inferred]** Assign all `AI_Spawn` to group 1, or group by team/path if
   the scenario defines several `BotsGroups`; no direct Reflex group field exists.
   Ignore `path`, `loopingPath`, `initialSpawn` and mode flags (no `.map` fields).
4. **[unresolved]** If a Reflex map contains non-zero pitch/roll angle components
   (component 1 non-zero in a small minority of lines: 30, -90, 90, 45, -45), the
   conversion must choose a convention; no paired JSON example confirms sign/axis.

**Aimbeast -> KovaaKs JSON**

1. **[confirmed]** `P_Spawn` Transform -> one `gameObject` `SpawnPoint` with
   `location = Translation` (`"x, y, z"` with 6 decimals), `rotation =
   "Roll, Pitch, Yaw"` from `frotator_from_quat(q)` (§1.4), `scale = "1, 1, 1"`,
   `type = "gameObject"`, `name = "SpawnPoint"`, properties: `Name` (chosen),
   `TeamMask` = `PlayerTeam` (1 by default; 2 if team-2 convention chosen),
   `Path ""`, `LoopingPath false`, `PermittedCharacterProfiles ""`,
   `Weight 1.0` (property defaults are a porting choice; exact KvK defaults not
   verified) [inferred values, confirmed field schema].
2. **[confirmed]** Each `AI_Spawn` Transform -> one `SpawnPoint` `gameObject`
   with `location`/`rotation` converted the same way, `scale = "1, 1, 1"`,
   `TeamMask` = the opposing team id (2 when `PlayerTeam=1`; 1 when
   `PlayerTeam=2`) [inferred from team-mask convention and example maps], same
   six properties. Group membership cannot be encoded in JSON map spawns alone
   (`SpawnPoint` has no group key; `Path`/`BotTeams` are scenario-level) —
   lossy.
3. **[confirmed]** A map has exactly one `P_Spawn`, so exporting an Aimbeast map
   always yields exactly one player spawn (good for KvK); the reverse export
   collapses multiple KvK player-team candidates unless they are explicitly
   demoted to bots.
4. **[inferred]** Z and ground behavior: Aimbeast `AI_Spawn` runtime Z is
   `GroundPoint.Z + CapsuleHeightMin` (or stored Z when airborne). Exporting the
   stored translation as a KvK `SpawnPoint.location` copies the authored position
   (which in the corpus is an above-floor authoring Z in many maps); if the KvK
   runtime uses locations as capsule centers vs feet, a height mismatch can
   occur — the exact KvK spawn-height convention is not confirmed from the format
   docs [unresolved].

**Aimbeast -> KovaaKs Reflex v8**

1. **[confirmed]** Emit one `PlayerSpawn` entity for `P_Spawn`: `position =
   (Ty, Tz, Tx)`, `angles = (yaw, 0, 0)` from `frotator_from_quat(q).Yaw mod 360`
   (e.g. yaw -90 -> 270), plus team key `teamB 0` for team 1 (or `teamA 0` for
   team 2) and the standard `mode*`/optional properties (pure-yaw only; pitch/roll
   are lost, [unresolved] representation). Scale is not stored in Reflex; the
   `0.2` spawn-actor scale has no representation (Reflex has no scale fields).
2. **[confirmed]** Emit one `PlayerSpawn` per `AI_Spawn` with the same position/
   angles conversion and the opposite team key (`teamA 0` when player is team 1,
   `teamB 0` when player is team 2); assign `path`/`loopingPath` only if the port
   synthesizes waypoints, otherwise omit. Groups, weights, character filters and
   spawn-actor scale are lost.

### 5. Scale check against scenarios present in both games

#### 5.1 Script and method

`scripts/porting_map_scale.py` (stdlib only; imports the existing sibling helpers
`check_kovaaks`, `check_aimbeast_sgo`, `decod_scen`, `kov_scen_dump`; module and
every function/class have docstrings) does:

1. Rotation self-test: verifies the FRotator/quaternion/Euler matrix formulas of
   §1.2 and §1.4 for 7 samples x 4 probe vectors, including gimbal lock, and
   reports `Rotation self-test: ok`.
2. Collects all `.sce` maps from `check_kovaaks.DEFAULT_PATHS` (installed
   `FPSAimTrainer` scenarios/SaveGames/tmp + Steam workshop `824270`) with
   `check_kovaaks.collect`; collects all `.scen` and `.map` files from
   `check_aimbeast_sgo.DEFAULT_PATHS` (installed + workshop). For each scenario it
   parses top-level metadata (`Name`, `MapName`, `MapScale`, `PlayerTeam`,
   `BotTeams`) and the embedded `[Map Data]` map kind/version (`kov_scen_dump`;
   JSON via `JSONDecoder.raw_decode` after stripping a binary prefix; Reflex via a
   line state machine; Aimbeast `.map` via `decod_scen` / `check_aimbeast_sgo`).
3. Normalizes scenario names (lowercase, letter/digit boundary tokenization,
   alphanumeric tokens; compact form removes spaces/punctuation) and matches
   Aimbeast scenario names to KovaaKs scenario file names (not `Name` metadata):
   exact compact equality (tier exact), token-subset of a longer name (tier
   subset), or Jaccard token similarity >= `--fuzzy-threshold` (default 0.5, tier
   fuzzy). For each Aimbeast scenario the best representative KvK variant is
   retained by tier, then Jaccard, then ratio. Tiers are heuristic name similarity
   only, not proof of common lineage.
4. Geometry: for every unique matched Aimbeast `.map`, computes world-space AABBs
   of all `Objects`+`InvisibleWalls` using the exact §2.2 `BLOCK_BOUNDS_CM` and
   Transform formula; for each KvK representative computes world geometry
   (JSON collision brushes as unit-`Cube` boxes with `M_json`; Reflex brushes via
   the `(Zr,Xr,Yr)` mapping; `NonCubeBrushes` counted). Player = selected spawn
   (JSON `TeamMask == PlayerTeam`, Reflex team key matching `PlayerTeam`, using
   the multiple-candidate heuristic of §4.1); bots = all remaining spawns.
   Distances: `player -> bot centroid`; bot span = max distance between bot
   spawns (or `-` if fewer than 2 bots); `spread` = max/min of the defined ratios
   (solid dims X/Y/Z, distance, bot span).
5. Cross-format check: among strict-matched KvK variants (exact+subset) that share
   the same `MapName` stem, picks the pair with highest name similarity and prints
   both geometries.
6. Aggregate ratios over strict vs all matched pairs; "uniform" means every
   defined ratio <= 1.10.

Note: stored coordinates are compared as-is; `MapScale` is not applied on either
side because neither runtime formula is confirmed (§1.2, §1.4). The script is
reusable for any installed/workshop corpus (`--fuzzy-threshold`, `--max-details`).

#### 5.2 Corpus snapshot

- **[confirmed]** Script output (§5.7 lines 4-11): KovaaKs 1885 `.sce` files
  (unique normalized names 1683, missing configured paths 0); JSON v0.0.7 151,
  JSON v1.0.0 919, Reflex v8 815. Aimbeast: 43 `.scen` files (42 unique names, 1
  duplicate file), 44 `.map` files (35 unique lowercase stems), all 42 scenario
  `MapScale` = 1, 42/42 scenario map paths resolved to a `.map` stem.
- **[confirmed]** Match summary: 42 unique Aimbeast scenario names; 14 matched
  (exact 1, subset 7, fuzzy 6), 28 unmatched. Representative KvK format of those
  14: Reflex v8 12, JSON v1.0.0 1 (`POKEBALL 1 WALL 4 TARGETS - L` ->
  `1wall6targets microadjust pokeball`), JSON v0.0.7 1 (`GRIDSHOT 3X3` ->
  `Gridshot 3x3 30s`). Strict-match union (all exact+subset variants across all
  scenarios): 53 unique KvK names -> Reflex v8 44, JSON v1.0.0 8, JSON v0.0.7 1.
  All-match union (incl. fuzzy): 68 names -> Reflex 59, JSON v1.0.0 8, JSON
  v0.0.7 1. Per-scenario strict variants for scenarios with >1 strict name:
  `1 WALL 6 TARGETS` 20 names (JSON v1.0.0 3, Reflex 17); `AIR ANGELIC` 19 names
  (JSON v1.0.0 5, Reflex 14); `GROUND PLAZA` 10 names (Reflex 10); `GRIDSHOT 3X3`
  2 names (JSON v0.0.7 1, Reflex 1).

#### 5.3 Requested shared-scenario checks

- **`1wall6targets TE`** [confirmed]:
  - Aimbeast scenario `1 WALL 6 TARGETS` (name subset match, J=0.80, R=0.93)
    references map `1W4T RKND MAP.map` (also used by Aimbeast scenario
    `1 WALL 4 TARGETS - RANKED`).
  - Aimbeast geometry: 144 Objects + 1 InvisibleWall; solids bbox
    `X[-1900..1100] Y[-900..900] Z[100..1900]`, dims `3000 x 1800 x 1800` cm;
    player `(-500, 0, 890)` yaw 0; 729 AI spawns, 1 group, span 1300, bot centroid
    distance 1454.2.
  - KovaaKs representative `1wall6targets TE`: Reflex v8, `MapName
    cube_1wall_dense.map`, `MapScale 1.2`, `PlayerTeam 1`, bots 3660; solids bbox
    `X[-1088..1088] Y[-1088..1088] Z[-1088..1088]`, dims `2176 x 2176 x 2176`
    cm; player `(-960, 0, 0)` yaw 0; 26 brushes; span 1920, centroid distance
    1921.7.
  - Ratios KvK/Aimbeast: dims `0.73 / 1.21 / 1.21`, distance `1.32`, bot span
    `1.48`, spread `2.04` (not uniform). The matching JSON v1.0.0 variant
    `AAA 1wall6targets TE` uses the same `cube_1wall_dense.json` (MapScale 1.2,
    2176^3 bbox, player `(-960,0,0)`, 27 collision brushes, 3661 bots).
- **`Wide Wall 6Targets`** [confirmed]:
  - Aimbeast scenario `EXTD WALL 6 TARGETS - RANKED` (fuzzy match J=0.50, R=0.68)
    references `CloseWideMap2.map`; geometry: 8 Objects + 1 InvisibleWall, bbox
    `X[-500..1500] Y[-1500..1400] Z[100..2100]`, dims `2000 x 2900 x 2000`;
    player `(-100, 0, 910)` yaw 0; 313 AI spawns (group 1), span 1600, distance
    753.9.
  - KovaaKs `Wide Wall 6Targets`: Reflex v8, `square_1wall_clip_med.map`,
    `MapScale 2`, `PlayerTeam 1`; bbox `X[-1104..1296] Y[-2080..2928]
    Z[-1184..1112]`, dims `2400 x 5008 x 2296`; player `(-648, -36, -584)` yaw 0;
    40 brushes; 738 bots, span 3248, distance 1587.1.
  - Ratios KvK/Aimbeast: dims `1.20 / 1.73 / 1.15`, distance `2.11`, bot span
    `2.03`, spread `1.83` (not uniform). Caution: this is a fuzzy name match
    (the Aimbeast and KvK names share only token `WALL`/`TARGETS` content after
    normalization); it is a candidate comparison, not proof the maps derive from
    one another.
- **`Air Angelic` / `AIR ANGELIC`** [confirmed exact name match]: Aimbeast
  `AIR JETPACK.map` (30 Objects + 13 InvisibleWalls; bbox `X[700..2500]
  Y[-2500..-700] Z[100..650]`, dims `1800 x 1800 x 550`; player `(1600,-1600,225)`
  yaw 0; 1 AI spawn at distance 604.7) vs KvK Reflex `boxer.map` (`MapScale 6`;
  bbox `X[-784..272] Y[-592..464] Z[-16..720]`, dims `1056 x 1056 x 736`; player
  `(-256,-64,0)` yaw 90; 1 bot at distance 480). Ratios `0.59 / 0.59 / 1.34`,
  distance `0.79`, spread `2.28`.
- **`Gridshot` / `Gridshot 3x3 30s`** [confirmed subset match J=0.60]: Aimbeast
  `Gridshot.map` (9 Objects; bbox `X[-2200..200] Y[-2000..0] Z[0..1400]`, dims
  `2400 x 2000 x 1400`; player `(-1050,-450,150)` yaw -90; 25 AI spawns in one
  group, span 400, distance 922) vs KvK JSON v0.0.7
  `TileFrenzy_02x.json` (`MapScale 1`; 9 collision brushes; bbox `X[-1024000..97184]
  Y[-2608..2401.1] Z[-1100..2992]`, dims `1121184 x 5009.1 x 4092`; player
  `(-6000,0,-12)` yaw 0; 9 bots, span 768, distance 3058.7). Ratios
  `467.16 / 2.50 / 2.92`, distance `3.32`, span `1.92`, spread `243.31`. The
  huge X ratio is an artifact of giant KovaaKs boundary/deep-hall collision
  brushes reaching `X=-1,024,000` cm (the Reflex `Gridshot` variant has the same
  `X[-1024000..-2752]` giant brush, §5.6), not a 467x arena; the playable
  targets and player area are entirely different (9 bots on a 384 cm grid vs
  25 bots spanning 400 cm).
- **`Ground Plaza` / `Ground Plaza Easy`** [confirmed subset match J=0.67]:
  Aimbeast `plaza map.map` (3 Objects; bbox `X[-2000..2000] Y[-2000..2000]
  Z[0..700]`, dims `4000 x 4000 x 700`; player `(0,0,200)` yaw 0; 1 AI spawn at
  distance 600) vs KvK Reflex `boxer.map` (`MapScale 6`; dims `1056 x 1056 x 736`;
  player `(-256,-64,0)` yaw 90; 4 bots at `(-64,0,-736)`, `(-64,0,224)`,
  `(416,0,-256)`, `(-544,0,-256)` in Reflex raw coords, symmetric cross around
  the player's XY so player->bot centroid distance = 0.0). Ratios dims `0.26 /
  0.26 / 1.05`, distance `0.00` (centroid artifact; individual bot distances are
  ~480 cm in KvK vs 600 cm in Aimbeast), span omitted (1 bot in Aimbeast).
- The remaining 7 matched pairs and all measurements are in §5.7 lines 83-98
  (table) and 100-195 (details): `1 WALL WIDE HIPFIRE` (dims `4.65/1.36/1.36`,
  spread 7.22), `1W6TCUBE DEEP` (`0.73/1.67/1.68`, 2.58), `1W6TCUBE_FAR1`
  (`7.93/1.21/1.21`, 9.78), `CloseStrafes` (`0.53/0.53/0.59`, 2.27), `PASU RCT
  MAP` (`0.12/0.26/0.37`, 4.35), `RECENTERING 1W1T MAP` (`0.63/0.97/1.36`, 3.10),
  `SPHERE FRENZY MAP` (`1.09/0.30/1.46`, 12.69) [all confirmed: script output].

#### 5.4 Measured scale conclusion

- **[confirmed]** No shared pair has a uniform ratio: 0 of 7 strict-group pairs
  and 0 of 12 total pairs have every defined ratio <= 1.10 (§5.7 lines 197-201).
  Per-axis solid-dimension ratios span (strict): X `0.12..467.16` (median 0.63),
  Y `0.26..2.50` (median 0.97), Z `0.37..2.92` (median 1.34); distance
  `0.00..3.32` (median 0.90); bot span `1.25..1.92` (median 1.68). All-pairs
  ranges: X `0.12..467.16`, Y `0.26..2.50`, Z `0.37..2.92`, distance
  `0.00..11.82`, span `1.25..4.20`.
- **[confirmed]** Because no single scale factor fits even the strict-name pairs
  (and individual axis ratios are unequal within each pair), there is no
  coordinate-scale conversion between the two games' maps. Aimbeast `.map` files
  are independent re-authorings; their arena sizes, spawn grids (e.g. 729 bots at
  1300 cm span vs 3660 bots at 1920 cm span for `1wall6targets TE`), and player
  positions do not match any uniform transform of the KovaaKs variants. Evidence:
  §5.7 geometry table and detail blocks.
- **[confirmed]** Axis/origin/rotation evidence when comparing cross-game maps:
  both use +Y lateral, +Z up, +X forward; players face +X at yaw 0 in both games'
  measured maps (e.g. 1wall6targets TE both player yaw 0; Gridshot Aimbeast
  player yaw -90 vs KvK 0 because the authored maps differ; Wide Wall both yaw
  0). Absolute origins are arbitrary per map (Aimbeast 1W4T RKND MAP spans X
  -1900..1100 while KvK cube spans ±1088; player at -500 vs -960), so origins do
  not align between games.
#### 5.5 KovaaKs map formats of shared scenarios

- **[confirmed]** Which KovaaKs format the shared scenarios use: predominantly
  Reflex v8 (12 of 14 representatives; 44 of 53 strict-union names). JSON v1.0.0
  appears in strict variants of `1 WALL 6 TARGETS` (3 names) and `AIR ANGELIC`
  (5 names); JSON v0.0.7 only in `GRIDSHOT 3X3` (`Gridshot 3x3 30s`). The
  JSON map format used by a shared scenario cannot be inferred from the Aimbeast
  scenario name alone; the same Aimbeast scenario can match both Reflex and JSON
  variants of its KovaaKs counterpart.

#### 5.6 Cross-format check (same `MapName` stem inside KovaaKs)

The output §5.7 lines 69-81 compares strict-matched KvK variants across formats
sharing a `MapName` stem [confirmed script measurements]:

| MapName stem | JSON variant | Reflex variant | Result |
|---|---|---|---|
| `boxer` | `Air Angelic invincible 8 Smoothness` (v1.0.0, MapScale 6): 26 collision brushes, bbox `1056 x 1056 x 736` `X[-784..272] Y[-592..464] Z[-16..720]`, player `(-256,-64,0)` yaw 90, 1 bot; extras Waypoints 1, OtherGameObjects 1 | `Air Angelic invincible 8 Easy` (MapScale 6): 26 brushes, same bbox, player `(-256,-64,0)` yaw 90, 1 bot; entities CameraPath 1, Effect 1, PlayerSpawn 2, Target 1, WorldSpawn 1 | same geometry/player/bots; excess Reflex/Waypoint entities |
| `boxer1spawn` | `ritual air angelic 4 voltaic horizontal precise` (v1.0.0, MapScale 6): 30 collision brushes, bbox `1090 x 1074 x 740`, `X[-800..290] Y[-600..474] Z[-20..720]`, player `(-256,-64,0)` yaw 90, 1 bot | `Air Angelic 4 Voltaic Easy` (MapScale 6): 26 brushes, bbox `1056 x 1056 x 736`, `X[-784..272] Y[-592..464] Z[-16..720]`, player `(-256,-64,0)` yaw 90, 1 bot | same MapName and player, slightly different brush sets per variant |
| `cube_1wall_dense` | `AAA 1wall6targets TE` (v1.0.0, MapScale 1.2): 27 collision brushes, bbox `2176 x 2176 x 2176` ±1088, player `(-960,0,0)` yaw 0, 3661 bots | `1wall6targets TE` (MapScale 1.2): 26 brushes, same bbox, player `(-960,0,0)` yaw 0, 3660 bots | same collision hull/player; JSON has one extra team-1 SpawnPoint (at `(960,0,0)`) used as a bot |
| `tilefrenzy_02x` | `Gridshot 3x3 30s` (v0.0.7, MapScale 1): 9 collision brushes, bbox `1121184 x 5009.1 x 4092` `X[-1024000..97184] Y[-2608..2401.1] Z[-1100..2992]`, player `(-6000,0,-12)` yaw 0, 9 bots | `Gridshot` (MapScale 1): 6 brushes, bbox `1021248 x 2176 x 2176` `X[-1024000..-2752] Y[-1088..1088] Z[-1100..1076]`, player `(-4864,0,-12)` yaw 0, 25 bots | different content despite same MapName stem |

- **[confirmed]** Takeaways: the same MapName stem can be identical across JSON
  and Reflex (`boxer`, `cube_1wall_dense` collision hulls) or differ between
  variants/formats (`boxer1spawn` brush count/bounds; `tilefrenzy_02x` content and
  spawn count), so `MapName` is informational only; each scenario's embedded map
  is authoritative. The extra JSON SpawnPoint in `AAA 1wall6targets TE` vs Reflex
  `1wall6targets TE` demonstrates that spawn counts must be reconciled by
  team/spawn rules, not by MapName equality.

#### 5.7 Full output of `python scripts/porting_map_scale.py`

```text
porting_map_scale.py - KovaaKs/Reflex <-> Aimbeast map scale check
Rotation self-test: ok (7 FRotator/quaternion samples, 4 probe vectors each)

=== Corpus ===
KovaaKs scenario files: 1885 (unique normalized names 1683, missing configured paths 0)
KovaaKs map formats (files): json v0.0.7=151, json v1.0.0=919, reflex v8=815
KovaaKs MapScale values (top 8): 4x765, 6x284, 10x133, 3.8125x132, 1x87, 2x69, 5x66, 3.8x57
Aimbeast scenario files: 43 (.scen, unique normalized names 42, duplicate files 1)
Aimbeast .map files: 44 (unique lowercase stems 35)
Aimbeast scenario MapScale values: 1x42
Aimbeast scenarios with resolved .map path: 42/42

=== Scenario name matches (best KovaaKs representative per Aimbeast scenario) ===
Aimbeast scenario                    Aimbeast map          Tier    J/R        KovaaKs representative            KvK format   KvK MapName                   KvK scale  names all/strict
-----------------------------------  --------------------  ------  ---------  --------------------------------  -----------  ----------------------------  ---------  ----------------
SPHERE FRENZY - Only 5               SPHERE FRENZY MAP     -       -          -                                 -            -                             1          0/0             
POKEBALL 1 WALL 4 TARGETS - L        1W6TCUBE_FAR1         fuzzy   0.50/0.30  1wall6targets microadjust pokeb~  json v1.0.0  cube_1wall_dense.json         1.2        1/0             
1 WALL 4 TARGETS - RANKED            1W4T RKND MAP         fuzzy   0.50/0.69  1wall9000targets                  reflex v8    square_1wall.map              1          2/0             
1 WALL 5 TARGETS (MICRO) - RANKED    1 WALL WIDE HIPFIRE   fuzzy   0.57/0.81  1 wall 6 targets Micro++          reflex v8    reflexflick10240.map          1          6/0             
1 WALL 1 TARGET EVO (RCNT) - RANKED  RECENTERING 1W1T MAP  subset  0.50/0.65  1wall 1target                     reflex v8    square_1wall.map              1          1/1             
EXTD WALL 6 TARGETS - RANKED         CloseWideMap2         fuzzy   0.50/0.68  Wide Wall 6Targets                reflex v8    square_1wall_clip_med.map     2          1/0             
PASU TRACK EVO (SMOOTH) - RANKED     PASU RCT MAP          subset  0.60/0.77  Pasu Track Smooth                 reflex v8    thecube.map                   3.8125     2/1             
GOOBS GRIDSHOT                       Gridshot              subset  0.50/0.76  Gridshot                          reflex v8    TileFrenzy_02x.map            1          1/1             
1 WALL 6 TARGETS                     1W4T RKND MAP         subset  0.80/0.93  1wall6targets TE                  reflex v8    cube_1wall_dense.map          1.2        25/20           
AIR CONTROL SPHERE                   CONTROLSPHEREMAP      -       -          -                                 -            -                             1          0/0             
SPHERE FRENZY                        SPHERE FRENZY MAP     -       -          -                                 -            -                             1          0/0             
JUMBO SPHERE FRENZY                  SPHERE FRENZY MAP     fuzzy   0.50/0.75  Jumbo Tile Frenzy                 reflex v8    square_1wall_reducedspawns.~  1          1/0             
VOX TS BALANCED 150% - RANKED        VOX TS MAP            -       -          -                                 -            -                             1          0/0             
SUMO AIR TS 180 V2 (EZ) - RANKED     PASU TS 180 MAP       -       -          -                                 -            -                             1          0/0             
PASU 5TGS SMOOTH V2 (2EZ)            PASU 5TGS MAP         -       -          -                                 -            -                             1          0/0             
AIR TRACK SMOOTH V3 (EZ) - RANKED    AIR MAP 360           -       -          -                                 -            -                             1          0/0             
STAR CLICKING V3 200% - RANKED       CloseWideMap2STAR     -       -          -                                 -            -                             1          0/0             
SMOOTH THIN TRACK V2 (EZ) - RANK     GREEKCIRCLESTTV2      -       -          -                                 -            -                             1          0/0             
ZEUS TRACK EVO - NOBLINK (EZ)        ZEUSTRACKMAP          -       -          -                                 -            -                             1          0/0             
PASU TRACK XYZ (EZ) - RANKED         PASUTRACK XYZ MAP     -       -          -                                 -            -                             1          0/0             
AIR CONTROL SPHERE - RANKED          CONTROLSPHEREMAP      -       -          -                                 -            -                             1          0/0             
PASU TRACK EVO (RCT) - 0.6X          PASU RCT MAP          -       -          -                                 -            -                             1          0/0             
GRIDSHOT 3X3                         Gridshot              subset  0.60/0.88  Gridshot 3x3 30s                  json v0.0.7  TileFrenzy_02x.json           1          2/2             
INSTA CLICK V2                       FROG CLICK MAP        -       -          -                                 -            -                             1          0/0             
REACTIVE SHOT                        REACTIVE CLICK        -       -          -                                 -            -                             1          0/0             
AIR BEGINNER                         AIR BEGINNER          -       -          -                                 -            -                             1          0/0             
AIR KVAKA                            AIR KVAKA             -       -          -                                 -            -                             1          0/0             
CLOSE LONG STRAFES - S 15S           CloseStrafes          fuzzy   0.67/0.95  Close Long Strafes 5s             reflex v8    boxer1spawn.map               2          3/0             
SPHERE FRENZY BAZ 10S 1SHOT          SPHERE FRENZY MAP     -       -          -                                 -            -                             1          0/0             
GROUND PLAZA                         plaza map             subset  0.67/0.85  Ground Plaza Easy                 reflex v8    boxer.map                     6          10/10           
NEVER MISS                           Bounce 180            -       -          -                                 -            -                             1          0/0             
QUICK SHOT MICRO                     QUICK SHOT MICRO      -       -          -                                 -            -                             1          0/0             
GROUND DEMONIC                       GROUND DEMONIC        -       -          -                                 -            -                             1          0/0             
AIR ANGELIC                          AIR JETPACK           exact   1.00/1.00  Air Angelic                       reflex v8    boxer.map                     6          19/19           
PRESSURE BALANCE                     pressure v3           -       -          -                                 -            -                             1          0/0             
PRESSURE BALANCE - 1.25X             PRESSURE              -       -          -                                 -            -                             1          0/0             
GROUND BENCHMARK                     APEXField             -       -          -                                 -            -                             1          0/0             
SIXSHOT NEVERMISS                    SIXSHOT               -       -          -                                 -            -                             1          0/0             
143 DEEP WALL 1 TARGET               1W6TCUBE DEEP         subset  0.60/0.80  1wall 1target                     reflex v8    square_1wall.map              1          1/1             
143 LINEAR CLICK                     1W1T FAR              -       -          -                                 -            -                             1          0/0             
143 DOUBLE SPEED                     pressure v3           -       -          -                                 -            -                             1          0/0             
RTH HARD 15S                         RTHV2                 -       -          -                                 -            -                             1          0/0             

Match summary: 42 Aimbeast names, 14 matched (exact=1, subset=7, fuzzy=6), 28 unmatched
Representative KovaaKs formats: json v0.0.7=1, json v1.0.0=1, reflex v8=12
Strict-match union formats (exact+subset): 53 names [json v0.0.7=1, json v1.0.0=8, reflex v8=44]
All-match union formats (exact+subset+fuzzy): 68 names [json v0.0.7=1, json v1.0.0=8, reflex v8=59]
Strict variant formats per Aimbeast scenario with more than one strict-matched name:
  1 WALL 6 TARGETS: 20 names [json v1.0.0=3, reflex v8=17]
  GRIDSHOT 3X3 : 2 names [json v0.0.7=1, reflex v8=1]
  GROUND PLAZA: 10 names [reflex v8=10]
  AIR ANGELIC: 19 names [json v1.0.0=5, reflex v8=14]

=== Cross-format check: strict-matched KvK variants sharing a MapName stem ===
MapName stem 'boxer': [json v1.0.0] 'Air Angelic invincible 8 Smoothness' vs [reflex v8] 'Air Angelic invincible 8 Easy'
  json v1.0.0: MapName=boxer.json MapScale=6; solids X[-784.0..272.0] Y[-592.0..464.0] Z[-16.0..720.0] dims 1056.0x1056.0x736.0; collision brushes=26 visual-only=0 total=26; extras: OtherGameObjects=1, Waypoints=1; player (-256.0, -64.0, 0.0) yaw=90.0; bots n=1
  reflex v8: MapName=boxer.map MapScale=6; solids X[-784.0..272.0] Y[-592.0..464.0] Z[-16.0..720.0] dims 1056.0x1056.0x736.0; brushes=26 total=26; extras: Entity:CameraPath=1, Entity:Effect=1, Entity:PlayerSpawn=2, Entity:Target=1, Entity:WorldSpawn=1; player (-256.0, -64.0, 0.0) yaw=90.0; bots n=1
MapName stem 'boxer1spawn': [json v1.0.0] 'ritual air angelic 4 voltaic horizontal precise' vs [reflex v8] 'Air Angelic 4 Voltaic Easy'
  json v1.0.0: MapName=boxer1spawn.json MapScale=6; solids X[-800.0..290.0] Y[-600.0..474.0] Z[-20.0..720.0] dims 1090.0x1074.0x740.0; collision brushes=30 visual-only=0 total=30; extras: Waypoints=1; player (-256.0, -64.0, 0.0) yaw=90.0; bots n=1
  reflex v8: MapName=boxer1spawn.map MapScale=6; solids X[-784.0..272.0] Y[-592.0..464.0] Z[-16.0..720.0] dims 1056.0x1056.0x736.0; brushes=26 total=26; extras: Entity:CameraPath=1, Entity:Effect=1, Entity:PlayerSpawn=2, Entity:Target=1, Entity:WorldSpawn=1; player (-256.0, -64.0, 0.0) yaw=90.0; bots n=1
MapName stem 'cube_1wall_dense': [json v1.0.0] 'AAA 1wall6targets TE' vs [reflex v8] '1wall6targets TE'
  json v1.0.0: MapName=cube_1wall_dense.json MapScale=1.2; solids X[-1088.0..1088.0] Y[-1088.0..1088.0] Z[-1088.0..1088.0] dims 2176.0x2176.0x2176.0; collision brushes=27 visual-only=0 total=27; extras: -; player (-960.0, 0.0, 0.0) yaw=0.0; bots n=3661
  reflex v8: MapName=cube_1wall_dense.map MapScale=1.2; solids X[-1088.0..1088.0] Y[-1088.0..1088.0] Z[-1088.0..1088.0] dims 2176.0x2176.0x2176.0; brushes=26 total=26; extras: Entity:CameraPath=1, Entity:PlayerSpawn=3661, Entity:WorldSpawn=1; player (-960.0, 0.0, 0.0) yaw=0.0; bots n=3660
MapName stem 'tilefrenzy_02x': [json v0.0.7] 'Gridshot 3x3 30s' vs [reflex v8] 'Gridshot'
  json v0.0.7: MapName=TileFrenzy_02x.json MapScale=1; solids X[-1024000.0..97184.0] Y[-2608.0..2401.1] Z[-1100.0..2992.0] dims 1121184.0x5009.1x4092.0; collision brushes=9 visual-only=0 total=9; extras: -; player (-6000.0, 0.0, -12.0) yaw=0.0; bots n=9
  reflex v8: MapName=TileFrenzy_02x.map MapScale=1; solids X[-1024000.0..-2752.0] Y[-1088.0..1088.0] Z[-1100.0..1076.0] dims 1021248.0x2176.0x2176.0; brushes=6 total=6; extras: Entity:CameraPath=1, Entity:PlayerSpawn=26, Entity:WorldSpawn=1; player (-4864.0, 0.0, -12.0) yaw=0.0; bots n=25

=== Geometry comparison (UE cm; ratios are KovaaKs/Aimbeast) ===
Unique Aimbeast maps with a matched scenario: 12; unresolved map references: 0
Aimbeast map              Aim scenario                KvK representative              KvK fmt      MapScale K/A  solid dims K/A X/Y/Z  dist K/A  bot span K/A  spread (uniform<=1.10)
------------------------  --------------------------  ------------------------------  -----------  ------------  --------------------  --------  ------------  ----------------------
1 WALL WIDE HIPFIRE.map   1 WALL 5 TARGETS (MICRO) ~  1 wall 6 targets Micro++        reflex v8    1/1           4.65/1.36/1.36        9.82      4.20          7.22 (no)             
1W4T RKND MAP.map         1 WALL 6 TARGETS            1wall6targets TE                reflex v8    1.2/1         0.73/1.21/1.21        1.32      1.48          2.04 (no)             
1W6TCUBE DEEP.map         143 DEEP WALL 1 TARGET      1wall 1target                   reflex v8    1/1           0.73/1.67/1.68        0.90      1.88          2.58 (no)             
1W6TCUBE_FAR1.map         POKEBALL 1 WALL 4 TARGETS~  1wall6targets microadjust pok~  json v1.0.0  1.2/1         7.93/1.21/1.21        11.82     1.48          9.78 (no)             
AIR JETPACK.map           AIR ANGELIC                 Air Angelic                     reflex v8    6/1           0.59/0.59/1.34        0.79      -             2.28 (no)             
CloseStrafes.map          CLOSE LONG STRAFES - S 15S  Close Long Strafes 5s           reflex v8    2/1           0.53/0.53/0.59        1.20      -             2.27 (no)             
CloseWideMap2.map         EXTD WALL 6 TARGETS - RAN~  Wide Wall 6Targets              reflex v8    2/1           1.20/1.73/1.15        2.11      2.03          1.83 (no)             
Gridshot.map              GRIDSHOT 3X3                Gridshot 3x3 30s                json v0.0.7  1/1           467.16/2.50/2.92      3.32      1.92          243.31 (no)           
PASU RCT MAP.map          PASU TRACK EVO (SMOOTH) -~  Pasu Track Smooth               reflex v8    3.8125/1      0.12/0.26/0.37        0.54      -             4.35 (no)             
plaza map.map             GROUND PLAZA                Ground Plaza Easy               reflex v8    6/1           0.26/0.26/1.05        0.00      -             -                     
RECENTERING 1W1T MAP.map  1 WALL 1 TARGET EVO (RCNT~  1wall 1target                   reflex v8    1/1           0.63/0.97/1.36        1.96      1.25          3.10 (no)             
SPHERE FRENZY MAP.map     JUMBO SPHERE FRENZY         Jumbo Tile Frenzy               reflex v8    1/1           1.09/0.30/1.46        2.20      3.80          12.69 (no)            

=== Pair geometry details ===
[Aimbeast 1 WALL WIDE HIPFIRE.map] <-> [KovaaKs 1 wall 6 targets Micro++] | match fuzzy J=0.57 R=0.81 label='1 wall 6 targets Micro++' | aim scenario '1 WALL 5 TARGETS (MICRO) - RANKED' MapScale=1
  KvK scenario metadata: reflex v8, MapName=reflexflick10240.map, MapScale=1, PlayerTeam=1, BotTeams=[2, 0, 0, 0, 0, 0]
  Aimbeast geometry: solids X[-750.0..1450.0] Y[-900.0..900.0] Z[100.0..1900.0] dims 2200.0x1800.0x1800.0; Objects=112 InvisibleWalls=1 total=113; extras: AIGroups=1, AISpawnPoints=289, PlayerSpawns=1
    player (300.0, 0.0, 890.0) yaw=0.0; bots n=289 span=400.0 player->centroid=1006.0
  KovaaKs geometry:  solids X[-9216.0..1024.0] Y[-1224.0..1224.0] Z[-1192.0..1256.0] dims 10240.0x2448.0x2448.0; brushes=6 total=6; extras: Entity:CameraPath=1, Entity:PlayerSpawn=227, Entity:WorldSpawn=1
    player (-9040.0, 0.0, 0.0) yaw=0.0; bots n=226 span=1680.0 player->centroid=9880.0
  Ratios KvK/Aimbeast: dims X/Y/Z=4.65/1.36/1.36, dist=9.82, bot span=4.20, spread=7.22 (no)

[Aimbeast 1W4T RKND MAP.map] <-> [KovaaKs 1wall6targets TE] | match subset J=0.80 R=0.93 label='1wall6targets TE' | aim scenario '1 WALL 6 TARGETS' MapScale=1
  KvK scenario metadata: reflex v8, MapName=cube_1wall_dense.map, MapScale=1.2, PlayerTeam=1, BotTeams=[0, 0, 0, 0, 0, 0]
  Aimbeast geometry: solids X[-1900.0..1100.0] Y[-900.0..900.0] Z[100.0..1900.0] dims 3000.0x1800.0x1800.0; Objects=144 InvisibleWalls=1 total=145; extras: AIGroups=1, AISpawnPoints=729, PlayerSpawns=1
    player (-500.0, 0.0, 890.0) yaw=0.0; bots n=729 span=1300.0 player->centroid=1454.2
  KovaaKs geometry:  solids X[-1088.0..1088.0] Y[-1088.0..1088.0] Z[-1088.0..1088.0] dims 2176.0x2176.0x2176.0; brushes=26 total=26; extras: Entity:CameraPath=1, Entity:PlayerSpawn=3661, Entity:WorldSpawn=1
    player (-960.0, 0.0, 0.0) yaw=0.0; bots n=3660 span=1920.0 player->centroid=1921.7
  Ratios KvK/Aimbeast: dims X/Y/Z=0.73/1.21/1.21, dist=1.32, bot span=1.48, spread=2.04 (no)

[Aimbeast 1W6TCUBE DEEP.map] <-> [KovaaKs 1wall 1target] | match subset J=0.60 R=0.80 label='1wall 1target' | aim scenario '143 DEEP WALL 1 TARGET' MapScale=1
  KvK scenario metadata: reflex v8, MapName=square_1wall.map, MapScale=1, PlayerTeam=1, BotTeams=[2]
  Aimbeast geometry: solids X[-1200.0..2400.0] Y[-900.0..500.0] Z[100.0..1400.0] dims 3600.0x1400.0x1300.0; Objects=14 InvisibleWalls=0 total=14; extras: AIGroups=3, AISpawnPoints=351, PlayerSpawns=1
    player (-600.0, -200.0, 625.0) yaw=0.0; bots n=351 span=1000.0 player->centroid=1965.5
  KovaaKs geometry:  solids X[-1104.0..1520.0] Y[-1120.0..1216.0] Z[-1152.0..1032.0] dims 2624.0x2336.0x2184.0; brushes=6 total=6; extras: Entity:CameraPath=1, Entity:Effect=1, Entity:PlayerSpawn=129, Entity:WorldSpawn=1
    player (-696.0, -4.0, -56.0) yaw=0.0; bots n=128 span=1880.0 player->centroid=1778.5
  Ratios KvK/Aimbeast: dims X/Y/Z=0.73/1.67/1.68, dist=0.90, bot span=1.88, spread=2.58 (no)

[Aimbeast 1W6TCUBE_FAR1.map] <-> [KovaaKs 1wall6targets microadjust pokeball] | match fuzzy J=0.50 R=0.30 label='1wall6targets microadjust pokeball' | aim scenario 'POKEBALL 1 WALL 4 TARGETS - L' MapScale=1
  KvK scenario metadata: json v1.0.0, MapName=cube_1wall_dense.json, MapScale=1.2, PlayerTeam=1, BotTeams=[0, 0, 0, 0, 0, 0]
  Aimbeast geometry: solids X[-1500.0..1100.0] Y[-900.0..900.0] Z[100.0..1900.0] dims 2600.0x1800.0x1800.0; Objects=128 InvisibleWalls=2 total=130; extras: AIGroups=1, AISpawnPoints=729, PlayerSpawns=1
    player (-750.0, 0.0, 890.0) yaw=0.0; bots n=729 span=1300.0 player->centroid=1703.6
  KovaaKs geometry:  solids X[-19328.0..1280.0] Y[-1088.0..1088.0] Z[-1088.0..1088.0] dims 20608.0x2176.0x2176.0; collision brushes=26 visual-only=0 total=26; extras: -
    player (-19184.0, 0.0, 0.0) yaw=0.0; bots n=3660 span=1920.0 player->centroid=20144.2
  Ratios KvK/Aimbeast: dims X/Y/Z=7.93/1.21/1.21, dist=11.82, bot span=1.48, spread=9.78 (no)

[Aimbeast AIR JETPACK.map] <-> [KovaaKs Air Angelic] | match exact J=1.00 R=1.00 label='Air Angelic' | aim scenario 'AIR ANGELIC' MapScale=1
  KvK scenario metadata: reflex v8, MapName=boxer.map, MapScale=6, PlayerTeam=1, BotTeams=[2]
  Aimbeast geometry: solids X[700.0..2500.0] Y[-2500.0..-700.0] Z[100.0..650.0] dims 1800.0x1800.0x550.0; Objects=30 InvisibleWalls=13 total=43; extras: AIGroups=1, AISpawnPoints=1, PlayerSpawns=1
    player (1600.0, -1600.0, 225.0) yaw=0.0; bots n=1 span=0.0 player->centroid=604.7
  KovaaKs geometry:  solids X[-784.0..272.0] Y[-592.0..464.0] Z[-16.0..720.0] dims 1056.0x1056.0x736.0; brushes=26 total=26; extras: Entity:CameraPath=1, Entity:Effect=1, Entity:PlayerSpawn=2, Entity:Target=1, Entity:WorldSpawn=1
    player (-256.0, -64.0, 0.0) yaw=90.0; bots n=1 span=0.0 player->centroid=480.0
  Ratios KvK/Aimbeast: dims X/Y/Z=0.59/0.59/1.34, dist=0.79, bot span=-, spread=2.28 (no)

[Aimbeast CloseStrafes.map] <-> [KovaaKs Close Long Strafes 5s] | match fuzzy J=0.67 R=0.95 label='Close Long Strafes 5s' | aim scenario 'CLOSE LONG STRAFES - S 15S' MapScale=1
  KvK scenario metadata: reflex v8, MapName=boxer1spawn.map, MapScale=2, PlayerTeam=1, BotTeams=[2]
  Aimbeast geometry: solids X[-1000.0..1000.0] Y[-1000.0..1000.0] Z[0.0..1250.0] dims 2000.0x2000.0x1250.0; Objects=3 InvisibleWalls=0 total=3; extras: AIGroups=1, AISpawnPoints=1, PlayerSpawns=1
    player (0.0, 0.0, 200.0) yaw=0.0; bots n=1 span=0.0 player->centroid=400.0
  KovaaKs geometry:  solids X[-784.0..272.0] Y[-592.0..464.0] Z[-16.0..720.0] dims 1056.0x1056.0x736.0; brushes=26 total=26; extras: Entity:CameraPath=1, Entity:Effect=1, Entity:PlayerSpawn=2, Entity:Target=1, Entity:WorldSpawn=1
    player (-256.0, -64.0, 0.0) yaw=90.0; bots n=1 span=0.0 player->centroid=480.0
  Ratios KvK/Aimbeast: dims X/Y/Z=0.53/0.53/0.59, dist=1.20, bot span=-, spread=2.27 (no)

[Aimbeast CloseWideMap2.map] <-> [KovaaKs Wide Wall 6Targets] | match fuzzy J=0.50 R=0.68 label='Wide Wall 6Targets' | aim scenario 'EXTD WALL 6 TARGETS - RANKED' MapScale=1
  KvK scenario metadata: reflex v8, MapName=square_1wall_clip_med.map, MapScale=2, PlayerTeam=1, BotTeams=[2, 2, 2, 2, 2, 2]
  Aimbeast geometry: solids X[-500.0..1500.0] Y[-1500.0..1400.0] Z[100.0..2100.0] dims 2000.0x2900.0x2000.0; Objects=8 InvisibleWalls=1 total=9; extras: AIGroups=1, AISpawnPoints=313, PlayerSpawns=1
    player (-100.0, 0.0, 910.0) yaw=0.0; bots n=313 span=1600.0 player->centroid=753.9
  KovaaKs geometry:  solids X[-1104.0..1296.0] Y[-2080.0..2928.0] Z[-1184.0..1112.0] dims 2400.0x5008.0x2296.0; brushes=40 total=40; extras: Entity:CameraPath=1, Entity:Effect=1, Entity:PlayerSpawn=739, Entity:WorldSpawn=1
    player (-648.0, -36.0, -584.0) yaw=0.0; bots n=738 span=3248.0 player->centroid=1587.1
  Ratios KvK/Aimbeast: dims X/Y/Z=1.20/1.73/1.15, dist=2.11, bot span=2.03, spread=1.83 (no)

[Aimbeast Gridshot.map] <-> [KovaaKs Gridshot 3x3 30s] | match subset J=0.60 R=0.88 label='Gridshot 3x3 30s' | aim scenario 'GRIDSHOT 3X3 ' MapScale=1
  KvK scenario metadata: json v0.0.7, MapName=TileFrenzy_02x.json, MapScale=1, PlayerTeam=1, BotTeams=[2, 2, 2]
  Aimbeast geometry: solids X[-2200.0..200.0] Y[-2000.0..0.0] Z[0.0..1400.0] dims 2400.0x2000.0x1400.0; Objects=9 InvisibleWalls=0 total=9; extras: AIGroups=1, AISpawnPoints=25, PlayerSpawns=1
    player (-1050.0, -450.0, 150.0) yaw=-90.0; bots n=25 span=400.0 player->centroid=922.0
  KovaaKs geometry:  solids X[-1024000.0..97184.0] Y[-2608.0..2401.1] Z[-1100.0..2992.0] dims 1121184.0x5009.1x4092.0; collision brushes=9 visual-only=0 total=9; extras: -
    player (-6000.0, 0.0, -12.0) yaw=0.0; bots n=9 span=768.0 player->centroid=3058.7
  Ratios KvK/Aimbeast: dims X/Y/Z=467.16/2.50/2.92, dist=3.32, bot span=1.92, spread=243.31 (no)

[Aimbeast PASU RCT MAP.map] <-> [KovaaKs Pasu Track Smooth] | match subset J=0.60 R=0.77 label='Pasu Track Smooth' | aim scenario 'PASU TRACK EVO (SMOOTH) - RANKED' MapScale=1
  KvK scenario metadata: reflex v8, MapName=thecube.map, MapScale=3.8125, PlayerTeam=2, BotTeams=[1]
  Aimbeast geometry: solids X[-1900.0..4675.0] Y[-1600.0..1500.0] Z[100.0..2300.0] dims 6575.0x3100.0x2200.0; Objects=148 InvisibleWalls=6 total=154; extras: AIGroups=1, AISpawnPoints=1, PlayerSpawns=1
    player (-500.0, 0.0, 890.0) yaw=0.0; bots n=1 span=0.0 player->centroid=1402.9
  KovaaKs geometry:  solids X[-264.0..552.0] Y[-256.0..560.0] Z[-16.0..800.0] dims 816.0x816.0x816.0; brushes=7 total=7; extras: Entity:CameraPath=1, Entity:Effect=1, Entity:PlayerSpawn=67, Entity:Target=1, Entity:WorldSpawn=1
    player (-232.0, 144.0, 416.0) yaw=0.0; bots n=66 span=664.0 player->centroid=758.1
  Ratios KvK/Aimbeast: dims X/Y/Z=0.12/0.26/0.37, dist=0.54, bot span=-, spread=4.35 (no)

[Aimbeast plaza map.map] <-> [KovaaKs Ground Plaza Easy] | match subset J=0.67 R=0.85 label='Ground Plaza Easy' | aim scenario 'GROUND PLAZA' MapScale=1
  KvK scenario metadata: reflex v8, MapName=boxer.map, MapScale=6, PlayerTeam=1, BotTeams=[2]
  Aimbeast geometry: solids X[-2000.0..2000.0] Y[-2000.0..2000.0] Z[0.0..700.0] dims 4000.0x4000.0x700.0; Objects=3 InvisibleWalls=0 total=3; extras: AIGroups=1, AISpawnPoints=1, PlayerSpawns=1
    player (0.0, 0.0, 200.0) yaw=0.0; bots n=1 span=0.0 player->centroid=600.0
  KovaaKs geometry:  solids X[-784.0..272.0] Y[-592.0..464.0] Z[-16.0..720.0] dims 1056.0x1056.0x736.0; brushes=26 total=26; extras: Entity:CameraPath=1, Entity:Effect=1, Entity:PlayerSpawn=5, Entity:Target=1, Entity:WorldSpawn=1
    player (-256.0, -64.0, 0.0) yaw=90.0; bots n=4 span=960.0 player->centroid=0.0
  Ratios KvK/Aimbeast: dims X/Y/Z=0.26/0.26/1.05, dist=0.00, bot span=-, spread=-

[Aimbeast RECENTERING 1W1T MAP.map] <-> [KovaaKs 1wall 1target] | match subset J=0.50 R=0.65 label='1wall 1target' | aim scenario '1 WALL 1 TARGET EVO (RCNT) - RANKED' MapScale=1
  KvK scenario metadata: reflex v8, MapName=square_1wall.map, MapScale=1, PlayerTeam=1, BotTeams=[2]
  Aimbeast geometry: solids X[-750.0..3400.0] Y[-1200.0..1200.0] Z[200.0..1800.0] dims 4150.0x2400.0x1600.0; Objects=146 InvisibleWalls=1 total=147; extras: AIGroups=2, AISpawnPoints=479, PlayerSpawns=1
    player (300.0, 0.0, 890.0) yaw=0.0; bots n=479 span=1500.0 player->centroid=906.7
  KovaaKs geometry:  solids X[-1104.0..1520.0] Y[-1120.0..1216.0] Z[-1152.0..1032.0] dims 2624.0x2336.0x2184.0; brushes=6 total=6; extras: Entity:CameraPath=1, Entity:Effect=1, Entity:PlayerSpawn=129, Entity:WorldSpawn=1
    player (-696.0, -4.0, -56.0) yaw=0.0; bots n=128 span=1880.0 player->centroid=1778.5
  Ratios KvK/Aimbeast: dims X/Y/Z=0.63/0.97/1.36, dist=1.96, bot span=1.25, spread=3.10 (no)

[Aimbeast SPHERE FRENZY MAP.map] <-> [KovaaKs Jumbo Tile Frenzy] | match fuzzy J=0.50 R=0.75 label='Jumbo Tile Frenzy' | aim scenario 'JUMBO SPHERE FRENZY' MapScale=1
  KvK scenario metadata: reflex v8, MapName=square_1wall_reducedspawns.map, MapScale=1, PlayerTeam=1, BotTeams=[2, 2, 2]
  Aimbeast geometry: solids X[-2150.0..250.0] Y[-1900.0..5900.0] Z[200.0..1700.0] dims 2400.0x7800.0x1500.0; Objects=7 InvisibleWalls=1 total=8; extras: AIGroups=1, AISpawnPoints=25, PlayerSpawns=1
    player (-1000.0, -500.0, 690.0) yaw=-90.0; bots n=25 span=400.0 player->centroid=807.5
  KovaaKs geometry:  solids X[-1104.0..1520.0] Y[-1120.0..1216.0] Z[-1152.0..1032.0] dims 2624.0x2336.0x2184.0; brushes=6 total=6; extras: Entity:CameraPath=1, Entity:Effect=1, Entity:PlayerSpawn=85, Entity:WorldSpawn=1
    player (-696.0, -4.0, -56.0) yaw=0.0; bots n=84 span=1520.0 player->centroid=1775.5
  Ratios KvK/Aimbeast: dims X/Y/Z=1.09/0.30/1.46, dist=2.20, bot span=3.80, spread=12.69 (no)

=== Aggregate KvK/Aimbeast ratios ===
group   pairs  uniform<=1.10  solid dim X min/med/max  solid dim Y min/med/max  solid dim Z min/med/max  dist min/med/max  bot span min/med/max
------  -----  -------------  -----------------------  -----------------------  -----------------------  ----------------  --------------------
strict  7      0              0.12/0.63/467.16         0.26/0.97/2.50           0.37/1.34/2.92           0.00/0.90/3.32    1.25/1.68/1.92      
all     12     0              0.12/0.73/467.16         0.26/1.09/2.50           0.37/1.27/2.92           0.00/1.64/11.82   1.25/1.90/4.20      
```

### 6. Lossy and no-equivalent items (consolidated)

| Item | Direction affected | Handling in a port | Status / evidence |
|---|---|---|---|
| JSON non-`Cube` brush meshes (36 mesh names; ramps, wedges, stairs, cylinders, spheres, tubes, torus, corners, pipes, capsules, pyramids, domes, trims) | KvK -> Aimbeast / Aimbeast -> KvK (Aimbeast shaped blocks have no exact JSON mesh) | Nearest `SM_*` block by shape/name or world-AABB box fit; visuals and sloped collision lost or approximated; JSON non-`Cube` base dims unresolved | confirmed absence of matching mesh; mapping inferred/unresolved |
| JSON `procedural` custom meshes (15739 items) | KvK -> Aimbeast | Convex blocks up to 32 corners; flat drawings become thin boxes and wedges (C-053); bodies with more corners left out; UV/tangent data lost | confirmed; lossy |
| Reflex arbitrary convex brushes (6/7/8-vertex, non-box) | Reflex -> Aimbeast | AABB/OBB fit to `SM_*` blocks; non-box slopes and triangular prisms lost | inferred; lossy |
| Brush roles: `Clip`, `FullClip`, `WeaponClip`, `DefaultNoCollision` | Both | `Clip` -> `Invisible_Block` approximate; `WeaponClip`/`DefaultNoCollision` no equivalent; `FullClip` approximate by solid block or `Invisible_Block` | confirmed roles (`docs/kovaaks-sce-format.md` §5.1); Aimbeast side inferred/unresolved |
| Visual materials (`materialSets`, JSON procedural UV/tangent, Reflex face flags/material token) | Both | Not representable in `.map` (blocks use built-in mesh materials; no per-instance material field) | confirmed absent in `.map` |
| JSON `prop` objects (60 models, `EnableCollision`) | JSON -> Aimbeast | No prop class in `.map`; props are built from blocks | confirmed absent in `.map`; lossy (C-060) |
| JSON `Water`, `TextLabel`, `SmileyPoint`, `SmilePoint`, `Eye` | JSON -> Aimbeast | `Water` is a box, the others are dropped (decoration only) | confirmed decorative (`docs/kovaaks-sce-format.md` §4.8) |
| Reflex `WorldSpawn` metadata (`playersMin/Max`, sky/fog/mode flags, `title`, `ownerString`, `targetGameOverCamera`) | Reflex -> Aimbeast | Lost; no `.map` fields | confirmed absent; lossy |
| Reflex `CameraPath`, `Effect`, `Target` entities | Reflex -> Aimbeast | Lost; `Target` role in KvK unverified | confirmed absent; Target unresolved |
| JSON `Waypoint` + `SpawnPoint`/`SpawnVolume` `Path`, `LoopingPath`, `BotPauseTime*` | JSON -> Aimbeast | No waypoint record in `.map`; bot route data lost (Part 2 may re-express as scenario/bot config) | confirmed absent; lossy |
| JSON `SpawnVolume` (2107) | JSON -> Aimbeast | No volume spawner found; rasterize to `AI_Spawn` points (density chosen by port) or drop; rotation/character filters/weight lost | inferred / unresolved; lossy |
| Spawn `Weight`, `Name`, `PermittedCharacterProfiles`, `initialSpawn`, mode flags | Both | Not stored in `.map` (weights/characters only via scenario/bot profiles; names/modes lost) | confirmed absent; lossy |
| JSON `Hurt` (`Kill`, `Damage`, `Cooldown`) | Both | Approximate `Kill_Block`/`End_Game_Block` trigger volumes; non-lethal damage and cooldown have no field | inferred; lossy |
| JSON `JumpPad` (`Target`) | Both | `JumpPads` struct has Transform/ShowinGame/MinHeight/MaxHeight/angle/Direction fields, corpus angles & Direction all 0; Target name lost; trajectory fields not equivalent | inferred; lossy |
| JSON `Teleporter` (`Target`, `TeleportDelay`) | Both | `Teleporters` struct has ShowInGame/ResetVelocity/RandomizeOutIds/ResetRotation/ID/OutIDs/OutWeights; Target/delay have no direct field; only one element in corpus with empty OutIDs | inferred; lossy |
| Multiple player-team spawns / selection | Both | Aimbeast has exactly one `P_Spawn`; extra player-team spawns become bots (or are lost in Aimbeast -> KvK); in-game selection rule unresolved | confirmed constraint; selection unresolved; lossy |
| Bot spawn grouping / teams | Both | `AI_Spawn` groups (23 ids) vs KvK `TeamMask`/`BotTeams`/`Path`; no confirmed group semantics (`GetRandomSpawn(GroupID)` native); mapping is a porting convention | unresolved; lossy |
| Scenario `MapScale` | Both | KvK `MapScale` runtime scaling formula unresolved; Aimbeast `MapScale` is UI-only in Blueprints, native consumer unresolved; values (KvK 0.2..10; Aimbeast all 1.0) not applied in geometry check | unresolved; potential scale loss |
| Aimbeast `Containers` (`Container_Struct`) and `Image Planes` | Aimbeast -> KvK | Containers never instantiated in corpus (layout unexercised); Image Planes never serialized; no KvK map counterparts | confirmed corpus; Container layout unresolved |
| Aimbeast `SM_Terrain_4x4_*`, `SM_Torus_2x2`, `SM_Tube_2x2`, `SM_Sphere_2x2`, `SM_Wall_Corner_1x4`, `SM_Platform_*_R_In/_R_Out`, `SM_Angle_*`, `SM_Cube_1x1_P`, `SM_Platform_*_P`, `SM_Platform_4x4_Border` shapes/variants | Aimbeast -> KvK / KvK -> Aimbeast | No exact JSON mesh name matches for terrain/torus/tube/sphere/corner/angle variants; JSON equivalents by shape only or AABB box; visual style differs | confirmed assets/bounds; mapping inferred |
| Aimbeast `Invisible_Block` custom collision profile | Both | Approximates JSON `Clip` (blocks Pawn, ignores Projectile/Visibility, other channels unresolved); not a shots-only blocker | inferred/unresolved |
| Aimbeast `Kill_Block` / `End_Game_Block` overlap profiles | Both | Trigger-style volumes with WorldStatic/Visibility/Camera/WallDetection ignored and dynamic/Pawn overlap; KvK Hurt semantics (`Kill`, `Damage`, `Cooldown`) only partially equivalent | confirmed asset responses; gameplay role inferred |
| Spawn-actor scale `(0.2, 0.2, 0.2)` | Both | Reflex has no scale field; JSON `SpawnPoint` scale is a volume half-extent convention, not an actor scale; Aimbeast scale is kept by spawner but its runtime effect (sphere/arrow visual?) is unresolved | confirmed stored values; runtime effect unresolved |
| Aimbeast sphere/arrow components on spawn actors (`Sphere` radius 50 cm, `Arrow` size 3, length 50) | Aimbeast -> KvK | Purely editor/runtime actor components; not map gameplay geometry in KvK | inferred |
| Reflex face flags/material tokens and `Target` entity behavior | Reflex -> Aimbeast | Unverified (`docs/kovaaks-sce-format.md` §6 item 10); cannot be preserved meaningfully | unresolved |
| `SM_M_E_Grid` | Both | Mesh-only asset, no block blueprint, never placed; bounds unresolved | unresolved |

### 7. Open questions (unresolved) and missing evidence

1. **[unresolved]** Exact runtime geometry effect of `MapScale` in both games.
   KovaaKs: value stored (`docs/kovaaks-decompiled.md` §8.6, scenario `+0x1b0`),
   scaling formula not found. Aimbeast: Blueprint UI-only, native consumer not
   found; pakchunks 108/114 unscanned (`docs/aimbeast-decompiled-gaps.md` §4.4).
   Missing evidence: runtime/native decompilation or in-game measurement.
2. **[unresolved]** Native `/Script/Aimbeast CPP_AI_Spawn_Manager`
   `AddSpawn`/`ClearSpawnGroups`/`GetRandomSpawn(GroupID)` selection semantics
   (`docs/aimbeast-decompiled-gaps.md` §4.4-§4.5); impacts group-fidelity mapping.
3. **[unresolved]** Runtime placement of the player from `P_Spawn` (no Blueprint
   trace/offset found; only `ReceiveBeginPlay`). Authored Z offsets above floor
   observed but not proven as a formula.
4. **[unresolved]** Base mesh dimensions/pivots for the 36 non-`Cube` JSON brush
   meshes and the sphere/cylinder/tube/torus JSON base sizes; JSON AABB geometry in
   §5 approximates them as cubes (only `Cube` confirmed).
5. **[unresolved]** Reflex `angles` components 1/2 (pitch axis/sign, roll) — no
   paired non-zero example; `Target` entity role and face flag/material semantics
   (`docs/kovaaks-sce-format.md` §6 item 10).
6. **[unresolved]** Exact geometric shape/collision of Aimbeast shaped blocks
   (`SM_Angle_1x1_A..E`, `SM_Terrain_4x4_A/B/C` slope profiles, `SM_Platform_*_R_In/_R_Out`,
   `SM_Wall_Corner_1x4`, `SM_Sphere_2x2` faceting) beyond AABB bounds; mapping
   choices are inferred from names/bounds.
7. **[unresolved]** `Container_Struct` element layout (never instantiated);
   `Hurt` <-> `Kill_Block`/`End_Game_Block` gameplay mapping and non-lethal
   `Damage`/`Cooldown` equivalence; `Invisible_Block` full collision channel mask.
8. **[unresolved]** Whether any Aimbeast map is derived from a specific KovaaKs
   variant: names are heuristic (14/42 matched; 6 fuzzy) and geometry shows no
   uniform scale; no direct re-authoring proven.
9. **[unresolved]** KovaaKs selection rule when multiple spawns share
   `TeamMask = PlayerTeam`; conversion script uses a documented heuristic.
10. **[unresolved]** Whether the spawn actor scale `(0.2, 0.2, 0.2)` has any
    gameplay effect in Aimbeast, and exact KvK spawn-height semantics (capsule
    center vs feet) for exporting/importing Z.
11. **[unresolved]** Minor corpus count discrepancy with docs: JSON v0.0.7 151
    (doc 150), Reflex 815 (doc 814); collection snapshot difference.
12. **[unresolved]** `SM_M_E_Grid` bounds/role; `AI_Spawn_BotPreview` is
    never placed and assumed editor-preview-only.

## Part 2 — Bot movement

Companion to Part 1 (maps). Scope: how KovaaKs bots move (native `DodgeProfileNative` + `[Dodge Profile]` / `[Bot Profile]` / `[Character Profile]` keys), how Aimbeast bots move (`.bot` → `CharacterMovement`, `.lmp` = `LMP_C` LEGACY profiles, `.tds` = `TDS_C` recorded profiles), the units of both games, a field-by-field mapping with conversion formulas, explicit no-equivalent lists in both directions, and corpus-verified value ranges and nearest-profile matches.

Tags used on every claim: **[confirmed]** = confirmed (direct decompile, blueprint statement read, or corpus count); **[inferred]** = inferred (derived from confirmed facts plus the stated assumption); **[unresolved]** = unresolved (not established; evidence needed is listed in §2.6).

### 2.1 Evidence base and notation

| Ref | Meaning |
|---|---|
| `KB:FUN_xxxxxxxx` | Decompiled native function in the KovaaKs shipping executable `FPSAimTrainer-Win64-Shipping.exe` (Ghidra project `D:\Projects\aimbeast-reverse-engineer\ghidra\KovaaKs.gpr`; headless via `C:\Tools\ghidra_12.1.4_PUBLIC\support\analyzeHeadless.bat`). |
| `AB:Lnn` / `bcN` | Aimbeast blueprint `AB_M_BOT`: dump line `nn` and statement bytecode offset `N` in the working dump `%TEMP%/aimport-bots/AB_M_BOT.txt` (8584 lines; working evidence, not committed). Offsets are function-local for standalone functions and ubergraph offsets inside `ExecuteUbergraph_AB_M_BOT` (dump lines 42-4546). |
| `AB:CTRL` / `AB:BT` | Working dumps of `AB_Bot_Controller`, behaviour tree `AB_Bot_BT` and blackboard `AB_Bot_BB`. |
| `DOC:SCE §n` | `docs/kovaaks-sce-format.md` section `n` (§4.3 Bot Profile, §4.4 Character Profile, §4.5 Dodge Profile, §4.8 map objects, Appendix A key inventory). |
| `DOC:SGO §n` | `docs/aimbeast-sgo-format.md` section `n` (§6 `.bot`, §6.3 field tables + corpus stats). |
| `SCE-STAT` | `python scripts/botmov_compare.py --stats` over 1883 `.sce` files (413 installed `Saved\SaveGames\Scenarios` + 1470 workshop `workshop\content\824270`). |
| `LMP-STAT` | `python scripts/decod_aimbeast_movement.py --stats` over 111 `.lmp` files (10 installed `Trainer\Bots\LMP` + 101 workshop `workshop\content\1100990`). |
| `TDS-STAT` | same script over 25 `.tds` files (9 installed `Trainer\Bots\TDS` + 16 workshop). |
| `BOT-STAT` | `DOC:SGO §6.3` statistics over 78 `.bot` files. |
| `MATCH` | `python scripts/botmov_compare.py --match` (nearest KovaaKs dodge profiles for each installed `.lmp`; feature weights `lr_hold` 2.0, `fb_hold` 1.0, `lr_spread` 1.0, `fb_spread` 0.3, `lr_asym` 0.5, `fb_asym` 0.3, `jump` 2.0, `crouch` 2.0; log2 for hold/spread/asymmetry features). |

Scripts added for this part (read-only, no files written):

- `scripts/decod_aimbeast_movement.py` — decodes `.lmp` (`LMP_C`) and `.tds` (`TDS_C`) SGO containers/property records (schema in §2.4.3-§2.4.4) and aggregates per-field corpus stats. Usage: `python decod_aimbeast_movement.py [FILE|DIR ...] [--json] [--stats]`.
- `scripts/botmov_compare.py` — loads the KovaaKs `.sce` corpus via `kov_scen_dump` and the Aimbeast corpus via `decod_aimbeast_movement`; emits KovaaKs `[Dodge Profile]` / `[Bot Profile]` / `[Character Profile]` key stats (`--stats`), installed-TDS summaries (`--tds`) and nearest-KovaaKs matches for installed LMP profiles (`--match`).

Corpus identity facts: `.sce` has 3275 `[Dodge Profile]` blocks (758 installed / 2517 workshop, 74 keys, 474 distinct profile names), 3971 `[Bot Profile]` blocks, 5515 `[Character Profile]` blocks (`DOC:SCE §4.5`, Appendix A) [confirmed]. Aimbeast corpus: 111 `.lmp`, 25 `.tds`, 78 `.bot` [LMP-STAT/TDS-STAT/BOT-STAT].

### 2.2 Units and coordinate conventions

| Quantity | KovaaKs | Aimbeast | Status |
|---|---|---|---|
| Distance | "uu" = cm (`DOC:SCE` line 8; SpawnVolume length = scale × 100 uu, §4.8) | cm (UE4.26: SGO payload engine branch `++UE4+Release-4.26`) | [confirmed] |
| Time | seconds (dodge hold times, delays, profile change times are passed straight to timers) | seconds (`K2_SetTimerDelegate`, `RetriggerableDelay`, TDS timestamps) | [confirmed] |
| Linear speed | uu/s = cm/s (magnitudes: `MaxSpeed` 1300, 1000 typical; 100000 outliers) | cm/s (`MaxWalkSpeed = MovementSpeed`, AB:L6164-6175 bc 15639) | KovaaKs [inferred], Aimbeast [confirmed] |
| Acceleration | uu/s² = cm/s² (9000, 16000, 100000 typical) | cm/s² (`MaxAcceleration = MovementAcceleration`, bc 15688) | KovaaKs [inferred], Aimbeast [confirmed] |
| Jump velocity | uu/s = cm/s (`JumpVelocityMin/Max` 800, 256, 300 typical) | cm/s (`JumpZVelocity = JumpVelocity`, bc 15737) | KovaaKs [inferred], Aimbeast [confirmed] |
| Gravity | dimensionless multiplier; typical values 3, 1, 4, 0 | `GravityScale`, also a multiplier; 0 in 45/78 bots, 2.2 in 29/78. 1 is 800 cm/s² in KovaaKs and 1350 cm/s² in Aimbeast (C-096 in porting-followup.md) | both [read] |
| Angles | degrees (`MaxTurnAngleFromPadCenter` etc.) | degrees (`SetWalkableFloorAngle(MaxWalkableFloorAngle)`; 40 typical; always 44.765 in KovaaKs, see C-083 in porting-followup.md) | Aimbeast [confirmed], KovaaKs [inferred] |
| Hitbox size | cm (`MainBBHeight` full Z extent, `MainBBRadius` half-extent X/Y: Spheroid examples have Height = 2 × Radius, `DOC:SCE` §7.1) | cm (explicit ×100 / ×50 / ×45 / ×90 constants in `LoadBotModel`, AB:L6479 bc 14865) | both [confirmed] |

KovaaKs speed/acceleration units: the native reader for `[Character Profile]` (`CharacterProfileNative`) was not located in this pass, so the cm/s, cm/s² attribution rests on magnitudes consistent with UE `CharacterMovement` defaults and the uu=cm convention [inferred]; see §2.6.

### 2.3 KovaaKs native movement

#### 2.3.1 Runtime layout of the dodge state

- Bot tick is `KB:FUN_1411d9410`; per-tick movement input `KB:FUN_1411d9c20` (`TickMovementInput`); waypoint path tick `KB:FUN_1411da570` (`TickWaypointMovement`); tether tick `KB:FUN_1411d9d10` (`TickTetherMovement`) [confirmed].
- `DodgeProfileNative` is registered via `KB:FUN_14191dc40(L"DodgeProfileNative", 0x120)` in `/Script/KovaaKProfileModels`; size 0x120 bytes [confirmed]. The bot actor embeds the struct at `bot+0x568`; a runtime copy lives at `bot+0x578..bot+0x64c` = struct offsets `+0x10..+0xe3` [confirmed].
- Offset map (field names are the `.sce` keys whose use matches the access; native member names differ for at least `ToggleForwardBack`, `DamageReactionChangeFB`, `TolerableSpreadDistance`, and the full native-name map is [unresolved]):

| Struct off | Bot copy | Field | Consumed by |
|---|---|---|---|
| +0x10 / +0x14 | bot+0x578 / 57c | MaxTargetDistance / MinTargetDistance (f32, cm) | per-tick FB input `KB:FUN_1411d9b10` |
| +0x18 | bot+0x580 | ToggleLeftRight (u8) | per-tick input: LR axis = state when true |
| +0x19 | bot+0x581 | ToggleForwardBack (u8) | per-tick input: FB axis = state when true |
| +0x1c / +0x20 | bot+0x584 / 588 | MinLRTimeChange / MaxLRTimeChange (f32, s) | LR timer `KB:FUN_1411d6320` |
| +0x24 / +0x28 | bot+0x58c / 590 | MinFBTimeChange / MaxFBTimeChange (f32, s) | FB timer `KB:FUN_1411d24c0` |
| +0x48 | bot+0x5b0 | JumpFrequency (f32, 0..1) | jump fire `KB:FUN_1411d0b30` |
| +0x4c | bot+0x5b4 | CrouchInAirFrequency (f32, 0..1) | crouch fire `KB:FUN_1411cd1a0` |
| +0x50 | bot+0x5b8 | CrouchOnGroundFrequency (f32, 0..1) | crouch fire `KB:FUN_1411cd1a0` |
| +0x54 | bot+0x5bc | TargetStrafeOverride (enum: Ignore/Mimic/Oppose) | LR pause gating `KB:FUN_1411d8710`; override inputs `KB:FUN_1411c7920` |
| +0x58 / +0x5c | bot+0x5c0 / 5c4 | TargetStrafeMinDelay / MaxDelay (s) | `KB:FUN_1411c7920` (details [unresolved]) |
| +0x60 / +0x64 | bot+0x5c8 / 5cc | MinProfileChangeTime / MaxProfileChangeTime (s) | profile timers `KB:FUN_1411d6cd0`, `KB:FUN_1411cbfa0` |
| +0x68 / +0x6c | bot+0x5d0 / 5d4 | MinCrouchTime / MaxCrouchTime (s) | crouch timer `KB:FUN_1411c7040` |
| +0x70 / +0x74 | bot+0x5d8 / 5dc | MinJumpTime / MaxJumpTime (s) | jump timer `KB:FUN_1411c72a0` |
| +0x7c / +0x80 | (outside copied range) | ToggleUpDownMinTime / MaxTime (s) | `KB:FUN_140eb51b0(dodge)` = `rand01*(max-min)+min` reading dodge+0x80/0x7c |
| +0x84 / +0x88 | (outside copied range) | UpDownSwapPauseMinTime / MaxTime (s) | `KB:FUN_140eb5150(dodge)` reading dodge+0x88/0x84 |
| +0x8c / +0x90 | bot+0x5f4 / 5f8 | LeftStrafeTimeMult / RightStrafeTimeMult | LR timer `KB:FUN_1411d6320` |
| +0x94 / +0x98 | bot+0x5fc / 600 | StrafeSwapMinPause / MaxPause (s) | LR fire `KB:FUN_1411d8710` |
| +0x9c | bot+0x604 | BlockedMovementPercent (0..1) | blocked-movement chain `KB:FUN_1411d9a20` |
| +0xa0 / +0xa4 | bot+0x608 / 60c | BlockedMovementReactionMin / Max (s) | same chain |
| +0xac | bot+0x614 | WaypointTurnRate | `KB:FUN_1411c95f0` / `KB:FUN_1411c75c0` |
| +0xbc / +0xc0 | bot+0x624 / 628 | ForwardTimeMult / BackTimeMult | FB fire `KB:FUN_1411d8620` |
| +0xc8 | bot+0x630 | CooldownTime (s) | cooldown timers `KB:FUN_1411db000` |
| +0xe0 / +0xe4 | bot+0x648 / 64c | LOSReactDurationMin / Max (s) | LOS reaction `KB:FUN_1411c7500` |

- Struct fields whose offset is known but whose bot-copy address was not mapped: `+0x118` InitialForwardMovementState, `+0x119` InitialRightMovementState, `+0x11a` CounterStrafeOnCollision, `+0x11b`/`+0x11c` InitialLeftRightStrafeResetBehavior / InitialForwardBackStrafeResetBehavior [C offsets; consumption partly [unresolved]]. Struct ranges not mapped to keys: `+0x2c..+0x47`, `+0x78..+0x7b`, `+0xa8..+0xab`, `+0xb0..+0xbb`, `+0xc4`, `+0xcc..+0xdf`, `+0xe8..+0x117` [unresolved].

#### 2.3.2 Direction state machine and timing

- State init: `KB:FUN_1411d04d0` / `KB:FUN_1411d0560` [confirmed]. Enum names from `.sce`: InitialForwardMovementState ∈ {Forward, Random, Back} (Forward 1789 / Random 543 / Back 18 of 2350 blocks) and InitialRightMovementState ∈ {Right, Random, Left} (Right 1753 / Random 525 / Left 72) [SCE-STAT]. Numeric enum order and exact init sampling are [unresolved].
- Axis writes: `TickMovementInput` `KB:FUN_1411d9c20` writes the LR input via `KB:FUN_14120e3f0` (pawn+0xda8 / +0xe04) and the FB input via `KB:FUN_14120e290` (pawn+0xda4 / +0xe00), then calls `KB:FUN_14120d600` (UE `AddMovementInput`) [confirmed]. So KovaaKs drives the pawn with per-frame axis input states (each axis ∈ {-1, 0, +1}), not with target positions.
- Per-tick input calc `KB:FUN_1411d9b10`: computes forward/back target-distance input from Min/MaxTargetDistance; if `ToggleForwardBack` then FB input = FB state; if `TargetStrafeOverride` is 1 or 2 (Mimic/Oppose) it calls `KB:FUN_1411c7920`; if `ToggleLeftRight` then LR input = LR state [confirmed]. Exact interplay between distance band and ToggleForwardBack=false, and which enum index is Mimic vs Oppose, are [unresolved]; the typical `.sce` profile has ToggleLeftRight=true (3037/3275), ToggleForwardBack=false (1927/3275), TargetStrafeOverride=Ignore (2915/3275), so typical bots strafe LR continuously and only shift FB to manage target distance [inferred].
- LR (left-right) loop:
  - Schedule `KB:FUN_1411d6320`: `delay = rand(MinLRTimeChange, MaxLRTimeChange) * (RightStrafeTimeMult if LRstate == +1 else LeftStrafeTimeMult)`; sets timer slot +0x7b8 → `KB:FUN_1411d8710` [confirmed]. Whether state +1 is Right is inferred [inferred].
  - Fire `KB:FUN_1411d8710`: the swap-pause branch is taken when `TargetStrafeOverride ∈ {0,3}` OR `byte(bot+0x550) == 0` (exact enum indices and meaning of bot+0x550 are [unresolved]); in that branch `pause = rand(StrafeSwapMinPause, StrafeSwapMaxPause)`; if `pause <= 0` the strafe flips immediately via `KB:FUN_1411d65d0`, else `bot+0x7d9 = 1` and timer slot +0x7b0 is armed for `pause` with callback `KB:FUN_1411d65d0`; when the branch is not taken the flip is immediate [confirmed].
  - Flip `KB:FUN_1411d65d0`: flips LR state, reschedules the LR timer (`KB:FUN_1411d6320`), and arms timer slot +0xad8 with delay `rand(dodge+0x828, dodge+0x82c)` calling `KB:FUN_1411cc050` [confirmed]. The two values are `MinSelfMovementCorrectionTime` and `MaxSelfMovementCorrectionTime` of the aim profile, and the call corrects the aim after the bot has turned [read in 3.9.16, 0x141035ca0 and 0x14102b7d0] (C-108).
- FB (forward-back) loop: schedule `KB:FUN_1411d24c0` (timer slot +0x7c0 → `KB:FUN_1411d8620`); fire `KB:FUN_1411d8620` negates the FB state under guards; then `delay = rand(MinFBTimeChange, MaxFBTimeChange) * (ForwardTimeMult if new state == +1 else BackTimeMult)`; the first delay after a spawn or a change of the profile has no factor (`KB:FUN_1411d6cd0`); there is no pause branch on FB [confirmed].
- Blocked / collision reactions (all end in the LR flip helper `KB:FUN_1411cc130`): blocked movement `KB:FUN_1411d9a20` → `KB:FUN_1411d1a30` → `KB:FUN_1411d3a80` → `KB:FUN_1411cc130`; counter-strafe on collision `KB:FUN_1411d3ca0` → `KB:FUN_1411d4330` → `KB:FUN_1411cc130` [C call chains; exact trigger predicates and whether FB is ever flipped by these are [unresolved]].

#### 2.3.3 Jump, crouch and alternate jump/crouch

- Jump loop: `KB:FUN_1411c72a0` schedules timer slot +0x7f0 → `KB:FUN_1411d0b30` with `delay = min + rand01*(max-min)` over (MinJumpTime +0x5d8, MaxJumpTime +0x5dc) [confirmed]. `KB:FUN_1411d0b30` guards: pawn (bot+0x508) != 0; `bot+0x429 == 0`; target valid (`KB:FUN_14120a110` / `KB:FUN_1411e9fa0`); `bot+0x7ec == 0`; `(bot+0x42a == 0 || bot+0x541 != 0)` [C guard conditions; meaning of these bytes [unresolved]]. It then rolls `r = rand01()`: if `JumpFrequency <= r` it calls `KB:FUN_14156dee0(pawn, 0)` (jump release), otherwise `KB:FUN_14156dea0()` (jump press), then reschedules +0x7f0 [confirmed]. Press probability therefore equals `JumpFrequency` per timer tick [inferred].
- Crouch loop: `KB:FUN_1411c7040` schedules +0x800 → `KB:FUN_1411cd1a0` with delay over (MinCrouchTime +0x5d0, MaxCrouchTime +0x5d4); guards include an on-ground test via vtable+0x568; frequency = `CrouchInAirFrequency` (+0x5b4) when in air else `CrouchOnGroundFrequency` (+0x5b8); press (`KB:FUN_14156de20`) when `rand01 < freq`, else release (`KB:FUN_14156de60`); reschedules [confirmed]. Setter `KB:FUN_1411cef20(owner, freqAir, freqGround, minCrouch, maxCrouch)` [confirmed]. How long a "press" is held between ticks is [unresolved].
- Alternate jump/crouch mode (`AlterateJumpCrouchInput`, bool: False 2244 / True 493 of 2737 blocks [SCE-STAT]): `KB:FUN_1411c98e0` — guards; if toggler bot+0x7d8 == 0 it presses jump (`KB:FUN_14156dea0`) else presses crouch (`KB:FUN_14156de20`); flips +0x7d8; arms timer +0x7c8 with delay `KB:FUN_140eb51b0(bot+0x568)` = rand over dodge+0x7c..0x80 (ToggleUpDownMinTime/MaxTime) → `KB:FUN_1411c9b10`; `KB:FUN_1411c9b10` releases both jump (`KB:FUN_14156dee0`) and crouch (`KB:FUN_14156de60`), then reads `pause = KB:FUN_140eb5150(bot+0x568)` = rand over dodge+0x84..0x88 (UpDownSwapPauseMinTime/MaxTime); if `pause <= 0` it calls `KB:FUN_1411c98e0` immediately, else re-arms +0x7c8 for `pause` [C; exact wiring of AlterateJumpCrouchInput to the separate loops vs this routine is [inferred]].

#### 2.3.4 Dodge-profile selection and switching

- Profile timers `KB:FUN_1411d6cd0`; profile apply `KB:FUN_1411d5d60`; profile pick `KB:FUN_1411cb4f0` (non-repeating) and `KB:FUN_1411cb5e0` (rotated/repeat); random change time `KB:FUN_1411cbfa0`; cooldown timers `KB:FUN_1411db000`; spawn/reset timers `KB:FUN_1411d5950` [C function roles from call graph]. Two change-time pairs exist: dodge `MinProfileChangeTime`/`MaxProfileChangeTime` and Bot Profile `DodgeProfileMinChangeTime`/`DodgeProfileMaxChangeTime`; the one of the dodge profile wins if its maximum is above 0 [confirmed, porting-followup.md C-013].
- Bot Profile keys driving switching (`DOC:SCE §4.3`, `SCE-STAT`): DodgeProfileNames/DodgeProfileWeights, RandomizeDodgeProfiles (True 2361 / False 1090), RepeatDodgeProfileEntries (True 2788 / False 519), ResetDodgeProfileEntries (True 144), RestartDodgeProfileTimerOnRespawn (True 123), NoDodging (True 463 / False 3431), StandStillUntilHurt (True 93 / False 2897) [C stats; consumption functions [inferred]].

#### 2.3.5 Reaction, waypoint and timing sub-systems of the dodge profile

- Target strafe override: `TargetStrafeOverride` Ignore 2915 / Mimic 268 / Oppose 92; `TargetStrafeMinDelay` top 0.125 s (3210), `MaxDelay` top 0.25 s (3164) [SCE-STAT]. Dispatch to `KB:FUN_1411c7920` at override values 1/2 [confirmed]; exact mimic/oppose algorithm and delay use [unresolved].
- Waypoints: aim-at-waypoint `KB:FUN_1411c95f0`, waypoint logic `KB:FUN_1411c75c0`, `WaypointTurnRate` (+0xac, top 200), `WaypointLogic` Ignore 3030 / FollowAimAtWaypoint 48 / FollowUntilCombat 27 / FollowAimAtTarget 9 [C functions + stats]. Map objects feeding paths (`DOC:SCE §4.8`): `SpawnPoint`/`SpawnVolume` `Path`, `LoopingPath` (true 202 of 61549 SpawnPoints), `Waypoint.BotPauseTimeMin/Max`, `JumpPad`, `Teleporter` [C docs]; native consumption of `Path`/`JumpPad`/`Teleporter` is only partly traced [unresolved].
- Damage reaction: `KB:FUN_1411c81a0`; key stats: DamageReactionChanceToIgnore top 0.5 (2547), DamageReactionCooldown top 1 s (2648), DamageReactionThreshold 0 (2045) / 50 (580), DamageReactionChangesDirection False 2466 / True 809, DamageReactionChangesFB False 3031 / True 54, MinimumDelay top 0.125 (2512), MaximumDelay top 0.25 (2519), ResetTimer top 0.1 (1761), TriggersProfileChange True 164 / False 2682 [C stats, function association].
- LOS reaction: `KB:FUN_1411c7500`; LOSReactType None 2732 / ReturnToSpawn 5, DurationMin/Max top 1.0 s (2632/2637), LOSReactKillBot True 4, InitMin 0.175 / InitMax 0.25, CooldownTime 1 s, ChanceIgnore mostly 0 [C stats, function association].
- Shooting window (dodge keys `MinTimeBeforeShot` top 0.15 s / `MaxTimeBeforeShot` top 0.25 s / `IgnoreShotChance` all 0 / `DelayBeforeShot` absent): handled by fire timer `KB:FUN_1411d05f0` → `KB:FUN_1411da0c0` (timer +0xc58, bot+0x430) [C that this is the fire timer chain, not a movement chain; full predicate [unresolved]].
- Cooldown: `CooldownTime` (+0xc8 → bot+0x630) served by `KB:FUN_1411db000` [C offset/function; trigger set [unresolved]].
- Initial/reset behaviours: `InitialLeftRightStrafeResetBehavior` InitialSpawn 1467 / EverySpawn 413 / SwapDodgeProfile 61; `InitialForwardBackStrafeResetBehavior` InitialSpawn 1559 / EverySpawn 318 / SwapDodgeProfile 64 [SCE-STAT]; consumer of struct +0x11b/+0x11c [unresolved].
- Playback: `PlaybackProfile` ("" 376, "stop strafe" 8), `PlaybackOptions.OverrideMovement` true 1938 / false 3, `PlaybackMode` Input 1623 / AbsolutePosition 318, `OverrideDodgeTime` false 1941 [SCE-STAT]; how playback replaces or overrides the dodge loops is [unresolved].

#### 2.3.6 Character Profile physics and hitbox (KovaaKs)

- `[Character Profile]` has 151 keys (`DOC:SCE §4.4`). Movement/hitbox keys tracked here: `MaxSpeed`, `MaxCrouchSpeed`, `Acceleration`, `AirAcceleration`, `CrouchingAcceleration`, `Friction`, `BrakingFrictionFactor`, `BrakingDeceleration`, `Gravity`, `AirControl`, `MaxAirSpeed`, `StopSpeed`, `StopSpeedThreshold`, `JumpVelocityMin`, `JumpVelocityMax`, `CanCrouch`, `CanCrouchInAir`, `CanJumpFromCrouch`, `CanPogoJump`, `MainBBType`, `MainBBHeight`, `MainBBRadius`, `MainBBHasHead`, `MainBBHeadRadius`, `MainBBHeadOffset`, `MainBBHide`; flight keys `IsFlyer`, `FlightObeysPitch`, `FlightVelocityUp/Down`, `FlightAccelUp/Down`, `HasJetpack`, `Jetpack*` [C key inventory].
- Native reader not located: no function reading `CharacterProfileNative` fields into UE `CharacterMovement` was identified, so the key → UE-field correspondence is by name [inferred]: `MaxSpeed` → `MaxWalkSpeed`; `Acceleration` → `MaxAcceleration`; `Friction` → `GroundFriction`; `BrakingFrictionFactor` → `BrakingFrictionFactor`; `BrakingDeceleration` → `BrakingDecelerationWalking`; `Gravity` → `GravityScale`; `AirControl` → `AirControl`; `JumpVelocityMin/Max` → jump velocity, per-jump sample in [min,max] [inferred]; `CrouchingAcceleration` → crouched acceleration; `AirAcceleration`, `MaxAirSpeed`, `StopSpeed`, `StopSpeedThreshold` have no single obvious UE field and stay [unresolved]. `MainBB*` shape construction is also [unresolved].
- Stats (`SCE-STAT`, 5515 blocks): MaxSpeed 0..110000, top 0 (2989), 1300 (224), 1000 (172), 100000 (146); MaxCrouchSpeed top 0 (2840), 500 (1963), 2000 (81), 160 (75); Acceleration top 0 (2295), 16000 (521), 100000 (401), 9000 (388); CrouchingAcceleration n=3599, top 0 (2061), 16000 (199), 9000 (165), 100000 (121); Friction top 0 (3205), 8 (1030), 4 (551), 1 (175); BrakingFrictionFactor top 0 (3321), 2 (1443), 4 (232), 100000 (138); JumpVelocityMin/Max n=2532, range 0..100000, top 0 (1787), 800 (316), 256 (43), 300 (34); Gravity top 0 (3509), 3 (790), 1 (255), 4 (195); AirControl 0..1, top 0 (2518), 1 (1415), 0.25 (1218), 0.125 (102); CanCrouch False 3776 / True 1739; CanCrouchInAir True 704; CanJumpFromCrouch True 136; CanPogoJump True 181 (of 5515).
- Hitbox stats (`SCE-STAT`): MainBBType Spheroid 3138 / Cylindrical 2239 / Cuboid 138; MainBBHeight 2e-05..600, top 2 (623), 230 (451), 128 (349), 120 (323); MainBBRadius 1e-05..300, top 1 (690), 60 (665), 55 (522), 0.01 (154); MainBBHasHead False 4734 / True 781; MainBBHeadRadius 0.0043..270, top 45 (2083), 0.1 (1897), 0.01 (299), 10 (277); MainBBHeadOffset -256..300, top 0 (5128), 1 (87), -0.1 (59), -45 (30).

#### 2.3.7 Corpus statistics for dodge and bot keys

Dodge keys (`SCE-STAT`, 3275 blocks; top = value × count):

| Key | n | Range | Top values |
|---|---|---|---|
| ToggleLeftRight | 3275 | bool | True 3037 / False 238 |
| ToggleForwardBack | 3275 | bool | False 1927 / True 1348 |
| MinLRTimeChange | 3275 | 0.001..1000, mean 36.51 | 0.2×565, 0.5×317, 0.3×237, 0.4×210 |
| MaxLRTimeChange | 3275 | 0.0091..1000, mean 37.25 | 0.5×597, 1×313, 1.5×161, 0.6×147 |
| MinFBTimeChange | 3275 | 0..1171.43, mean 9.17 | 0.2×1408, 0.5×290, 0.4×200, 1×172 |
| MaxFBTimeChange | 3275 | 0..1171.43, mean 23.05 | 0.5×1403, 1×279, 1.5×143, 0.7×140 |
| LeftStrafeTimeMult | 3275 | 1e-05..10000 | 1×3071, 1.6×26, 10000×19, 0.9×19 |
| RightStrafeTimeMult | 3275 | 1e-05..10000 | 1×3086, 10000×33, 1.6×26, 100×15 |
| ForwardTimeMult | 3085 | 1e-05..2 | 1×2901, 1.1×105, 2×26, 0.9×17 |
| BackTimeMult | 3085 | 1e-05..3.3 | 1×2821, 1e-05×98, 0.35×76, 0.75×32 |
| StrafeSwapMinPause | 3275 | 0..10 | 0×3068, 0.1×58, 0.05×53, 0.2×28 |
| StrafeSwapMaxPause | 3275 | 0..10 | 0×2666, 0.25×311, 0.3×64, 0.2×47 |
| TargetStrafeOverride | 3275 | enum | Ignore 2915 / Mimic 268 / Oppose 92 |
| TargetStrafeMinDelay | 3275 | 0..0.8 | 0.125×3210, 0.13×40, 0.15×5, 0.1×3 |
| TargetStrafeMaxDelay | 3275 | 0..1 | 0.25×3164, 0.16×52, 0.18×40, 0.6×4 |
| MinProfileChangeTime | 3275 | 0..1000 | 0×2679, 2×143, 1×69, 60×60 |
| MaxProfileChangeTime | 3275 | 0..1000 | 0×2674, 3.5×95, 60×60, 100×58 |
| MinTargetDistance | 3275 | 0..100000, mean 1735 | 0×775, 750×573, 500×166, 1500×130 |
| MaxTargetDistance | 3275 | 0..100000, mean 16736 | 2500×680, 100000×375, 2000×136, 0×135 |
| JumpFrequency | 3275 | 0..1, mean 0.291 | 0×1296, 0.5×945, 0.65×233, 0.2×169 |
| CrouchInAirFrequency | 3275 | 0..1 | 0×2997, 0.5×129, 0.35×78, 1×43 |
| CrouchOnGroundFrequency | 3275 | 0..1 | 0×2939, 0.5×122, 0.35×78, 1×43 |
| MinJumpTime | 3275 | 0..100 | 0.3×1483, 1×384, 0.1×342, 0.4×193 |
| MaxJumpTime | 3275 | 0..100 | 0.6×1239, 1×547, 0.5×349, 0.3×217 |
| MinCrouchTime | 3275 | 1e-05..100 | 0.3×2103, 1×484, 0.1×270, 0.5×86 |
| MaxCrouchTime | 3275 | 1e-05..100 | 0.6×2144, 1×462, 0.1×210, 0.5×79 |
| ToggleUpDownMinTime | 2737 | s | 0.2×2114, 1×115, 0.1×79, 1.2×36 |
| ToggleUpDownMaxTime | 2737 | s | 0.5×2115, 2×82, 1×59, 0.3×49 |
| UpDownSwapPauseMinTime | 2737 | 0..6 | 0×2594, 0.2×24, 0.1×19, 1×14 |
| UpDownSwapPauseMaxTime | 2737 | 0..15 | 0×2543, 0.2×30, 0.05×20, 0.5×17 |
| AlterateJumpCrouchInput | 2737 | bool | False 2244 / True 493 |
| BlockedMovementPercent | 3275 | 0..1 | 0.5×1700, 0×1149, 1×135, 0.3×52 |
| BlockedMovementReactionMin | 3275 | s | 0.125×1484, 0×1245, 0.1×292, 0.01×56 |
| BlockedMovementReactionMax | 3275 | s | 0.2×1447, 0×1201, 0.1×187, 0.15×140 |
| CounterStrafeOnCollision | 2195 | bool | False 1772 / True 423 |
| WaypointLogic | 3114 | enum | Ignore 3030 / FollowAimAtWaypoint 48 / FollowUntilCombat 27 / FollowAimAtTarget 9 |
| WaypointTurnRate | 3114 | 0.0001..100000 | 200×2915, 100000×104, 90000×41, 100×19 |
| InitialForwardMovementState | 2350 | enum | Forward 1789 / Random 543 / Back 18 |
| InitialRightMovementState | 2350 | enum | Right 1753 / Random 525 / Left 72 |
| InitialLeftRightStrafeResetBehavior | 1941 | enum | InitialSpawn 1467 / EverySpawn 413 / SwapDodgeProfile 61 |
| InitialForwardBackStrafeResetBehavior | 1941 | enum | InitialSpawn 1559 / EverySpawn 318 / SwapDodgeProfile 64 |
| DamageReactionChanceToIgnore | 3275 | 0..1 | 0.5×2547, 0×426, 0.3×66, 0.75×56 |
| DamageReactionCooldown | 3275 | 0.01..10 | 1×2648, 2×169, 0.25×148, 0.1×129 |
| DamageReactionThreshold | 3275 | 0..250 | 0×2045, 50×580, 1×449, 20×51 |
| DamageReactionChangesDirection | 3275 | bool | False 2466 / True 809 |
| DamageReactionChangesFB | 3085 | bool | False 3031 / True 54 |
| DamageReactionMinimumDelay | 3275 | 0..1, mean 0.116 | 0.125×2512, 0×298, 0.1×278, 0.15×66 |
| DamageReactionMaximumDelay | 3275 | 0..1, mean 0.221 | 0.25×2519, 0×192, 0.15×146, 0.1×125 |
| DamageReactionResetTimer | 3275 | 0..100, mean 0.26 | 0.1×1761, 0.5×748, 0×267, 0.001×149 |
| DamageReactionTriggersProfileChange | 2846 | bool | False 2682 / True 164 |
| MinTimeBeforeShot | 3114 | 0.01..0.3737 | 0.15×3026 |
| MaxTimeBeforeShot | 3114 | 0.02..0.6228 | 0.25×3026 |
| IgnoreShotChance | 3114 | 0 | all 0; DelayBeforeShot absent (0) |
| LOSReactType | 2737 | enum | None 2732 / ReturnToSpawn 5 |
| LOSReactCooldownTime | 2737 | 1e-05..5 | 1×2634 |
| LOSReactInitMin / InitMax | 2737 | 1e-05..5 | 0.175×2631 / 0.25×2632 |
| LOSReactDurationMin / Max | 2737 | 1e-05..5 | 1.0×2632 / 1.0×2637 |
| LOSReactKillBot | 2737 | bool | False 2733 / True 4 |
| LOSReactKillBotTimerMin / Max | 2737 | .1..1.2457 / .6..1.8685 | 0.5×2635 / 0.75×2647 |
| PlaybackProfile | 384 | str | ""×376, "stop strafe"×8 |
| PlaybackOptions.OverrideMovement | 1941 | bool | true×1938 / false×3 |
| PlaybackOptions.OverrideDodgeTime | 1941 | bool | false×1941 |
| PlaybackOptions.PlaybackMode | 1941 | enum | Input×1623 / AbsolutePosition×318 |

Bot keys (`SCE-STAT`, 3971 blocks): RandomizeDodgeProfiles True 2361 / False 1090; RepeatDodgeProfileEntries True 2788 / False 519; NoDodging False 3431 / True 463; StandStillUntilHurt False 2897 / True 93; DodgeProfileMinChangeTime 0.025..1000 mean 37.66 top 1×2267, 60×913, 100×318, 3×81; DodgeProfileMaxChangeTime 0.1..1000 mean 41.93 top 5×1860, 60×1009, 100×354, 2×189; RestartDodgeProfileTimerOnRespawn True 123 / False 2183; ResetDodgeProfileEntries True 144 [confirmed].

Top `[Dodge Profile]` names in the corpus: Mimic 266, Long Strafes 168, Long Strafes Jumping 141, no move for blink 107, regen_dot_strafes 103, Seeking 95, Short Strafes Jumping 94, Long Strafes_very 94, test 72, Short Strafes Close 60, Short Strafes 50, Controlsphere Strafes 1 40 [C Appendix A/SCE-STAT].

### 2.4 Aimbeast movement

#### 2.4.1 Architecture: marker targets plus `MoveToWithTime`

- `AB_M_BOT` computes a world-space `NextMovementPosition` vector (three components in `UpdateNextMovementPosition`, AB:L2660-2730) [confirmed].
- `AB_Bot_Controller` (AB:CTRL): on `ReceivePossess` it casts the pawn to `AB_M_BOT_C`, stores `BotRef`, runs behaviour tree `AB_Bot_BT` (AB:CTRL L6-13); every `ReceiveTick` it copies `BotRef.NextMovementPosition` into its own `NextMovementPosition` (AB:CTRL L14-18) [confirmed].
- The BT blackboard has key "Next Movement Pos" consumed by a custom `MoveToWithTime` task (`AB_Bot_BT.json` / `AB_Bot_BB.json`) [confirmed]. Acceleration and max speed come from `CharacterMovement` (set from `.bot`, §2.4.2) [confirmed]. How the pawn walks to the marker is in §2.5.5: as if it pressed a key in that direction.
- `UpdateNextMovementPosition` (AB:L2660-2730, thunk bc 65533): arms a looping timer with period `self.Delta * 3.0`; if `BlinkActive?` → `NextMovementPosition = K2_GetActorLocation`; else when `CharacterMovement.IsMovingOnGround()` (or in air if `Force Max Air Acceleration?` is true): builds the string `NextMovementLR + " + " + NextMovementFB`; if it changed since last tick it calls `Check Next Movement Changed`; switches to one of eight marker components: `"Left + None"` Left, `"Left + Forward"` LeftForward, `"Left + Back"` LeftBack, `"Right + None"` Right, `"Right + Forward"` RightForward, `"Right + Back"` RightBack, `"None + Forward"` Forward, `"None + Back"` Back, `"None + None"` actor location; sets `NextMovementPosition = K2_GetComponentLocation(marker)`. In air without `Force Max Air Acceleration?` it skips the string update (uses stale `NextMovement`). The markers are 500 cm ahead, back, left and right of the middle of the capsule, or both at once for diagonals, below a component with the scale 0.25, so 125 cm away and at the height of the middle [confirmed in the asset].
- Consequence for porting: none for the way that a body moves. The marker goes along with the bot, so it never gets there, and the input is that of a pressed key, as in KovaaKs (§2.5.5) [read in the code].

#### 2.4.2 `.bot` physics to `CharacterMovement`

- `Load Bot Config` (AB:L5825-6272, bytecode 19237) copies from the `.bot` SGO: `MovementSpeed`, `MovementAcceleration`, `GroundFriction`, `BrakingFriction`, `BrakingDeceleration`, `GravityScale`, `JumpVelocity`, `AirControl`, `MaxStepHeight`, `MaxWalkableFloorAngle`, `UseCharMovSettings?`, `MinJumpCeilingClearance`, and the profile/jump/blink/leap/event fields listed below [C; names from AB:L5825+ and DOC:SGO §6.3].
- `UseCharMovSettings?` (true 21 / false 57 [BOT-STAT]) block AB:L6116-6122 (bc 13311-14069): if true, overrides `MovementSpeed ← Trainer_P.MovSpeed`, `MovementAcceleration ← Trainer_P.MovAcceleration`, `GroundFriction`, `BrakingFriction`, `BrakingDeceleration`, and scales gravity `GravityScale ← GravityScale × (Trainer_P.Scen_SGO.GravityScale if valid else 1.0)` [confirmed].
- `CharacterMovement` assignment AB:L6164-6175 (bc 15639-16121): `MaxWalkSpeed = MovementSpeed`; `MaxAcceleration = MovementAcceleration`; `JumpZVelocity = JumpVelocity`; `AirControl = AirControl`; `GroundFriction = GroundFriction`; `BrakingFrictionFactor = BrakingFriction`; `BrakingDecelerationWalking = BrakingDeceleration`; `GravityScale = GravityScale`; `MaxStepHeight = MaxStepHeight`; `SetWalkableFloorAngle(MaxWalkableFloorAngle)`; `bUseFlatBaseForFloorChecks = UseFlatBaseForFloorChecks?` [confirmed].
- `Update Movement Speed` (AB:L8256, bytecode 1796): sets `Current Movement Absolute Speed = New Speed`; sets `CharacterMovement.MaxWalkSpeed = New Speed` unless `Fly System == "V2 (LMP)" && FlyNormalizeMovementSpeed` (then a fly-specific `MaxWalkSpeed` computation and VSizeXY clamp) [confirmed]. Callers: idle resume, event handlers, crouch lerp (`New Speed = MovementSpeed × CrouchSpeedMultiplier`, e.g. bc 27150/34214/37959/41676/45393), `Apply Slow` (`Multiply(MovementSpeed, Slow_Amount)`, AB:L4003 bc 96809/96855), restore [C call sites].
- Idle is a stand-still: `IdleTimerEvent` (AB:L4392 bc 104016 → 73742, L3088-3100): `RandomBoolWithWeight(IdleChance)` → `Update Movement Speed(0)`; `RetriggerableDelay(Random(IdleTimeMin, IdleTimeMax))`; then `Update Movement Speed(self.MovementSpeed)` [confirmed].
- Corpus `.bot` physics stats (`BOT-STAT`, 78 files): MovementSpeed 0..1710, top 550 (11), 0 (10), 1300 (10), 600 (6), 400 (5); MovementAcceleration 0..100000, top 4096 (14), 5000 (10), 6000 (10), 0 (8), 2000 (7); GroundFriction 0..128, top 4 (49); BrakingFriction 0..256, top 2 (46); BrakingDeceleration 0..96000, top 2048 (35); AirControl 0..1, top 0 (59), 1 (12); GravityScale 0..2.2, top 0 (45), 2.2 (29); JumpVelocity 0..950, top 800 (58), 0 (16), 360 (2), 500, 950; MinJumpCeilingClearance 0..400; MaxWalkableFloorAngle 0..100, top 40 (47); MaxStepHeight 0..165, top 75 (47); UseCharMovSettings? true 21 / false 57; EnableBotMovement? true 57 / false 21 [confirmed].

#### 2.4.3 LEGACY system — `LMP_C` (`.lmp`)

Container/schema (confirmed by `scripts/decod_aimbeast_movement.py` over 111 files): SGO container `<6Q` magic 0x9E2A83C1, chunk 0x20000, zlib; payload header class path `/Game/Aimbeast/SGOs/LMP.LMP_C`; 32 serialized properties: Bool `CanCrouch?`, `CanIdle?`, `CanJump?`, `ForcedLR?`, `ForcedFB?`, `AvoidRepeatingDodgeDirections`; Int `JumpMaxCount`; Float `BackMaxTime`, `BackMinTime`, `BackWeight`, `CrouchChance`, `CrouchHeightMultiplier`, `CrouchSpeedMultiplier`, `CrouchTimeMax`, `CrouchTimeMin`, `CrouchTimer`, `ForwardMaxTime`, `ForwardMinTime`, `ForwardWeight`, `GameVersion`, `IdleChance`, `IdleTimeMax`, `IdleTimeMin`, `IdleTimer`, `JumpChance`, `JumpTimer`, `LeftMaxTime`, `LeftMinTime`, `LeftWeight`, `RightMaxTime`, `RightMinTime`, `RightWeight` [confirmed].

Class-only fields read by `AB_M_BOT` (`CallFunc_Array_Get_Item_1.self.<name>`) that no shipped `.lmp` serializes: `JumpTimerMax`, `InAirJumpTimer`, `InAirJumpTimerMax`, `LR Swap Pause Time`, `LR Swap Pause Time Max`, `LR Swap Pause Chance`, `FB Swap Pause Time`, `FB Swap Pause Time Max`, `FB Swap Pause Chance` (`JumpTimerMax` also appears in the extracted `LMP.uasset` NameMap) [C names; defaults not observable on disk, assumed 0 / false, [inferred]].

How `Load Bot Config` picks LEGACY: `MovementProfilesType == "LEGACY"` sets `MovType = 1` (AB:L5831, L6185 bc 16653) and builds `ProfilesWeights` from `MovementProfileWeight01..NN` (round(`MovementProfilesCount`)); `"TDS"` sets `MovType = 0` (AB:L5829, L5836) [confirmed]. Spawn-time selection (AB:L6182-6250): if round(count) > 1 and `SwapMovementProfiles?`: optionally `StartSwapMovProfileATimer`; if `RandomizeProfileOnSpawn?`: weighted index = cumulative match against `RandomFloatInRange(0, sum(weights))` (bc 17803-18333), then `LoadMovementProfile(idx, false)`; else `LoadMovementProfile(0, false)` (bc 18439); otherwise `LoadMovementProfile(0, false)` [confirmed].

`LoadMovementProfile(Index, Swap?)` (AB:L6273-6879, bytecode 8562) LEGACY branch (bc 3514-8558, L6366-6478) copies into the bot: `CanCrouch?`, `CanIdle?`, `CanJump?`, `LeftWeight`, `RightWeight`, `ForwardWeight`, `BackWeight`, `IdleTimer`, `IdleChance`, `IdleTimeMin`, `IdleTimeMax`, `Left/Right/Forward/Back Min/MaxTime`, `JumpTimer` (bc 5601), `JumpTimerMax = SelectFloat(LMP.JumpTimerMax, JumpTimer, LMP.GameVersion >= 2.1)` (bc 5709-5842), `InAirJumpTimer` (bc 5928), `InAirJumpTimerMax` (bc 6036), `JumpChance` (bc 6144), `JumpMaxCount` (bc 6262), `CrouchTimer`, `CrouchChance`, `CrouchTimeMin`, `CrouchTimeMax`, `CrouchHeightMultiplier`, `CrouchSpeedMultiplier`, `TotalActionsNumberFB = ForwardWeight + BackWeight`, `TotalActionsNumberLR = LeftWeight + RightWeight`, `ForcedLR?`, `ForcedFB?`, `Avoid Repeating Dodge Directions`, `LR Swap Pause Time/Time Max/Chance`, `FB Swap Pause Time/Time Max/Chance` [confirmed].
Then `Get Movement Profile Override Swap Times(CurrentMovProfileIndex, ...)` (AB:L8472-8486, bytecode 813; switches on `Movement Profile 0NOverride Swap Time` / `Movement Profile 0NSwap Time Min/Max`): if found, `SwapProfileTimeMin/Max = override Min/Max`; else config `Swap Profile Time Min/Max Config` (bc 8254/8281 vs 8391/8418) [confirmed]. Then if `Swap?` is false → `InitializeBot()`; if true → if `ChooseOppositeDirectionOnSwapLR?` set `Force Next LR Direction Change = true` (bc 8332-8342), if `ChooseOppositeDirectionOnSwapFB?` set `Force Next FB Direction Change = true` (bc 8354-8364), then `InitLMP(NOT FinishDodgeBeforeSwap?)` (bc 8450-8491 switch: true→false, false→true) [confirmed].

`InitializeBot` (AB:L3017-3041, bc 72674-73288): starts shooting timer, health regen, events, fly system, size change (false), lifetime, blink interval (`SelectFloat(RandomFloatInRange(BlinkInterval, Blink Interval Max), BlinkInterval, Blink Randomize Interval)`, bc 72840-72941), leap interval; then `InitLMP(true)` for MovType 1 or `InitTDS(true)` for MovType 0 [confirmed]. `InitLMP` (AB:L3057-3068, bc 73547): `UpdateNextMovementPosition()`; if `EnableBotMovement?` is false, return; if its bool parameter is true: `UpdateNextMovementFB()`; `UpdateNextMovementLR()`; then `CheckWallDistance()`, `IdleATimer()`, `CrouchATimer()`, `JumpATimer()`, `MultiJumpATimer()` [confirmed]. `InitTDS` (AB:L3069-3258, bc 73685) is the same with `UpdateMovementTDS()` instead of the LR/FB updates [confirmed]. Meaning of the bool parameter (passed true from `InitializeBot`, `NOT FinishDodgeBeforeSwap?` from `LoadMovementProfile`) is [unresolved].

`UpdateNextMovementLR` (AB:L2552-2659, bc 62758-65414), LEGACY only (guard `MovType == 1`) [confirmed]:
- Direction is drawn from `LeftWeight : RightWeight` (normalised by `TotalActionsNumberLR`) by weighted coin flips (`RandomBoolWithWeight(Weight / TotalActionsNumberLR × ActionMultiplier)`, default multiplier 1.0); candidates can be rejected by wall proximity (`TooCloseToLeft?` / `TooCloseToRight?`); the candidate order is randomised (`RandomBool`) when profile/bot version ≥ 1.8 (bc 63100) and alternated by a toggled bool for older versions; `ForcedLR?` forces the opposite of the current direction (Left→Right at bc 63517→63358, Right→Left at 63954→63339) subject to the same wall check; if both candidates fail: coin flip (`RandomBoolWithWeight(0.5)`) when `ForcedLR?`, else `NextMovementLR = "None"` with `MovementTimeLR = RandomFloatInRange((LeftMinTime+RightMinTime)/2, (LeftMaxTime+RightMaxTime)/2)` (bc 63676-63949); repeat restriction applies only when the current direction is Left/Right and `AvoidRepeatingDodgeDirections || Force Next LR Direction Change`; both weights 0 yields "None" [C; exact combination of the two flag paths [inferred]].
- Swap pause on reversal: committing `"Left"` (AB:L2234-2252, bc 54732-55191) checks `LR Swap Pause Timer` inactive AND previous `NextMovementLR != "None"` AND `!= "Left"` AND `RandomBoolWithWeight(LR Swap Pause Chance)` → sets `NextMovementLR = "None"`, `LR Direction After Swap Pause = "Left"`, timer `max(RandomFloatInRange(LR Swap Pause Time, LR Swap Pause Time Max), 0.001)` → `Swap Pause LR Timer Finished` → `OverrideNextMovementLR("Left")` → commit `"Left"`. Committing `"Right"` (bc 55983-56444) is the symmetric block with `"Right"` and `LR Direction After Swap Pause = "Right"` [confirmed].
- Commit: `NextMovementLR = dir`; `MovementTimeLR = RandomFloatInRange(dir MinTime, dir MaxTime)`; `UpdateNextMovementTimeLR()` (AB:L5284, bc 65415: non-looping timer for `MovementTimeLR` → `UpdateNextMovementLR`); `Force Next LR Direction Change = false`; `Add Movement Dodge Cooldowns("Left/Right")` (cooldown map details [unresolved]) [confirmed].
- `OverrideNextMovementLR` (AB:L4411-4418, bc 104071): "Left"→55192, "Right"→56445, else 63676 [confirmed]. `Swap Pause LR Timer Finished` (AB:L4532-4540, bc 106034) → `OverrideNextMovementLR(LR Direction After Swap Pause)` [confirmed].
- `UpdateNextMovementFB` (AB:L2886-3000, bc 67811-70316) mirrors the same structure for Forward/Back (`TotalActionsNumberFB`, `ForcedFB?`, `Force Next FB Direction Change`, ChooseOpposite on swap, swap pause blocks bc 55341-55794 and 56548-57003 using `FB Swap Pause Timer/Time/Time Max/Chance`, `FB Direction After Swap Pause`, `OverrideNextMovementFB` AB:L4419 bc 104224: "Forward"→57498, "Back"→58910; commits at bc 57498 and 58910; `Force Next FB Direction Change=false` at bc 57612) [C structure]. Dump anomaly: the FB pause blocks compare `NextMovementFB` against `"Left"`/`"Right"` and write `FB Direction After Swap Pause = "Left"/"Right"` with jumps into the LR commits, while the commits write `"Forward"`/`"Back"` (bc 57470/58885); whether this is a decompiler rendering artifact or a real blueprint copy bug is [unresolved].
- `Switch Mov Direction (L / R)` (AB:L4117-4142, bc 99895) and `(F / B)` (AB:L4143-4178, bc 100345): LEGACY path forces the opposite direction by setting `ActionMultiplier = 0` on the current axis and `1000` on the other (e.g. NextMovementLR "Right" → LeftActionMultiplier 0, RightActionMultiplier 1000); TDS path toggles the string directly [confirmed].
- First direction after init: `NextMovementLR/FB` start `"None"`-like and take the weighted draw path; `ForcedLR?` on an equal-weight profile therefore gives strict alternation because the same direction is rejected/forced to the opposite [I from algorithm; `ForcedLR?` = True in 104/104 `.lmp` that serialize it, and LeftWeight=RightWeight=1.0 in all 10 installed files (LMP-STAT), so installed LEGACY profiles are strict alternators].

`SwapMovProfileATimer` (AB:L4011-4045, bc 96970): if `SwapMovementProfiles?` false → return; if `SwapCycleMovementProfiles?` true → `GetNextMovementProfile()` (AB:L7455: idx+1, wrap to 0 past `LastIndex(ProfilesWeights)`) → `LoadMovementProfile(idx, true)`; then arms timer `RandomFloatInRange(SwapProfileTimeMin, SwapProfileTimeMax)` → bind `SwapMovProfileATimer`, stored in `Movement Profile Swap Timer` [confirmed]. `StartSwapMovProfileATimer` = goto 97047 (bc 97280) [confirmed]. With `CycleMovementProfiles?` false (true in only 1/41 `.bot` that serialize it; `SwapMovementProfiles?` true in 27/78) the timer re-arms without changing the profile [C code; consequence [inferred]].

`LMP_C` corpus (`LMP-STAT`, 111 files): GameVersion {1.0: 37, 1.3: 7, 1.4: 7, 1.5: 7, 1.8: 53}. Key field distributions (all 111 files unless noted): CanCrouch? False×111; CanIdle? False×111; CanJump? False×110, True×1 (`Bouncer.lmp`, workshop, JumpChance 1.0); AvoidRepeatingDodgeDirections n=74, True 43 / False 31; ForcedLR? n=104, True×104; ForcedFB? n=104, False 61 / True 43; JumpMaxCount n=67, 1×63, 3×3, 2×1; LeftWeight 0..3 top 1×98, 0×6, 3×6, 1.3×1; RightWeight top 1×98, 0×6, 3×6, 1.2×1; ForwardWeight 0..100 top 1×47, 0×30, 0.1×15, 2×8; BackWeight same shape; LeftMinTime 0..60 top 0.4×11, 0.2×11, 0.15×9, 0.9×9; LeftMaxTime 0..60 top 0.8×9, 0.6×9, 0.4×7, 1.0×7; RightMinTime/RightMaxTime same shape; ForwardMinTime 0..30 top 0×34, 0.2×12, 0.15×10, 0.4×10; ForwardMaxTime 0..30 top 0×34, 1.2×17, 0.35×10, 0.6×9; BackMinTime 0..30 top 0×34, 0.2×12, 0.15×10, 0.4×10; BackMaxTime 0..30 top 0×34, 1.2×17, 0.35×10, 0.2×5; JumpTimer 0.05..5 top 2×98, 0.5×4, 5×4, 0.75×2; JumpChance 0.2..1 top 0.2×98, 1×5, 0.75×4, 0.5×2; CrouchChance 0.2..1 top 0.2×103, 1×8; CrouchTimeMin 0.25..60 top 0.25×103, 60×8; CrouchTimeMax 0.75..60 top 0.75×103, 60×8; CrouchTimer 1..2 top 2×103, 1×8; CrouchHeightMultiplier 0.6..1 top 0.6×103, 1×8; CrouchSpeedMultiplier 0.5..1 top 1×107, 0.5×4; IdleChance 0.2×111; IdleTimer 2×111; IdleTimeMin 0.1×111; IdleTimeMax 0.4×111 [confirmed].

Installed LEGACY profiles (`Trainer\Bots\LMP`, 10 files; all GameVersion 1.0, all CanCrouch?/CanIdle?/CanJump? False, ForcedLR? True, ForcedFB? False, AvoidRepeatingDodgeDirections absent, JumpChance 0.2, JumpTimer 2.0, JumpMaxCount absent, CrouchChance 0.2, CrouchTimeMin 0.25, CrouchTimeMax 0.75, CrouchTimer 2.0, CrouchHeightMultiplier 0.6, CrouchSpeedMultiplier 1.0, IdleChance 0.2, IdleTimer 2.0, IdleTimeMin 0.1, IdleTimeMax 0.4, LR weights 1.0/1.0, FB weights 0.1/0.1, FB times = LR-independent rows below) [C, decoder output]:

| File | Left=Right Min..Max (s) | Forward=Back Min..Max (s) | Notes |
|---|---|---|---|
| FAST STRAFES 01 | 0.10..0.35 | 0.05..0.20 | |
| FAST STRAFES 02 | 0.15..0.40 | 0.05..0.10 | |
| FAST STRAFES 03 | 0.05..0.30 | 0.05..0.20 | |
| LONG STRAFES 01 | 0.50..1.50 | 0.15..0.35 | |
| LONG STRAFES 02 | 0.40..1.30 | 0.15..0.35 | |
| LONG STRAFES 03 | 0.30..1.00 | 0.15..0.35 | |
| MIXED STRAFES 01 | 0.25..0.75 | 0.15..0.35 | |
| MIXED STRAFES 02 | 0.15..0.80 | 0.15..0.35 | |
| MIXED STRAFES 03 | 0.10..1.00 | 0.15..0.35 | |
| Tile | 0.00..0.00 | 0.00..0.00 | all weights 0, Forced* absent (default false) |

Practical reading of installed LEGACY bots: LR dodge is active with strict alternation; FB is active at only 0.1 weight per direction (so mostly `"None + None"`/LR-only with occasional FB moves); jump/crouch/idle overlays are disabled by the serialized Can* flags even though their probability fields are populated [C code gating + fields]; wall-avoidance candidate rejection is active [confirmed].

#### 2.4.4 TDS system — `TDS_C` (`.tds`)

Schema (confirmed by decoder over 25 files): class path `/Game/Aimbeast/SGOs/TDS.TDS_C`; 9 tracks `Idle`, `Right`, `Left`, `Forward`, `Backwards`, `Right_Forward`, `Left_Forward`, `Right_Backwards`, `Left_Backwards`, each stored as `A_<Track>_Times` (Array<Float>, cumulative seconds) and `A_<Track>_Actions` (Array<Str>); scalar floats `CrouchChance`, `CrouchMinTime`, `CrouchMaxTime`, `IdleChance`, `IdleMinTime`, `IdleMaxTime`, `JumpChance`, `TotalTimeRecorded`, `GameVersion` [confirmed].

`LoadMovementProfile` TDS branch (AB:L6279-6365, bc 158-3509): copies the 18 arrays, `CrouchChance`, `CrouchTimeMin/Max ← CrouchMinTime/MaxTime`, `JumpChance`; then forces fixed timers `JumpTimer = JumpTimerMax = InAirJumpTimer = InAirJumpTimerMax = 0.2`, `JumpMaxCount = 1`, `CrouchTimer = 0.2`, `IdleTimer = 0.2`, `IdleChance`, `IdleTimeMin/Max ← IdleMinTime/MaxTime`, `CanCrouch? = CanIdle? = CanJump? = true`, `Current Mov Profile Version = GameVersion` (bc 2534-3150); override swap times lookup (bc 3199), config fallback (bc 3455/3482) [confirmed].

Playback algorithm `UpdateMovementTDS` (AB:L3259-3461, bc 79599-83311) [confirmed]:
1. Casts the player pawn to `AB_C_Trainer_C`. If the cast fails, or `Array_Length(self.A_Left_Times) <= 1` (AB:L3266, bc 79797), it takes the Idle branch (chunk logic on the Idle track, goto 10605).
2. Otherwise it switches on the player's `Current Movement` string over `"Right"`, `"Left"`, `"Forward"`, `"Backwards"`, `"Right Forward"`, `"Right Backwards"`, `"Left Forward"`, `"Left Backwards"` and picks the corresponding track's `A_<Track>_Times/Actions`; a string matching none of these returns without action (AB:L3281, bc 80426).
3. Chunk selection per track: `Start = RandomIntegerInRange(0, len - (Array Chunk Max Lenght + 2))`; `End = Start + Array Chunk Max Lenght`; `Current Array Index = Start`.
4. Playback loop: while `Current Array Index != Chunk End Index`: `Current Array Index += 1`; `action = A_<Track>_Actions[Current Array Index]`; maps literals to `NextMovementLR/NextMovementFB`: `"Idle"`→(None,None); `"Forward"`/`"Back"`→LR None, FB Forward/Back; `"Right"`/`"Left"`→LR Right/Left, FB None; `"Forward Right"`→(Right,Forward); `"Forward Left"`→(Left,Forward); `"Back Right"`→(Right,Back); `"Back Left"`→(Left,Back); delay = `A_<Track>_Times[i+1] - A_<Track>_Times[i]`; when the chunk ends it calls `UpdateMovementTDS()` again to reselect [confirmed]. Because the index is incremented before reading, playback plays entries `Start+1 .. End` [C from statement order; timing semantics [inferred]]. `Array Chunk Max Lenght` (spelled "Lenght") is not serialized in the 25 files, and its class default is 5 [confirmed]. So a track with exactly 7 entries always starts at 0 and repeats its entries 1 to 5 [follows from step 3].
5. `InitTDS` (AB:L3069-3258, bc 73685): `UpdateNextMovementPosition()`; if `EnableBotMovement?`: if its bool param is true → `UpdateMovementTDS()`; then `CheckWallDistance()`, `IdleATimer()`, `CrouchATimer()`, `JumpATimer()`, `MultiJumpATimer()` [confirmed].

TDS corpus finding (TDS-STAT, 25 files): only `A_Idle_Times/A_Idle_Actions` are non-empty; all 16 arrays of the other eight tracks have count 0 in every file. Therefore in all shipped TDS profiles step 1 always takes the Idle branch and the bot plays the Idle recording regardless of player movement [C code + corpus]. Action totals inside the Idle tracks across the corpus: Left 2658, Right 2583, Left_Forward 1210, Right_Forward 1031, Forward 796, Right_Backwards 601, Left_Backwards 463, Backwards 213; Idle entries per file 114..855 [confirmed]. Scalar stats: CrouchChance/CrouchMinTime/CrouchMaxTime/JumpChance all 0; GameVersion all 1.0; TotalTimeRecorded 82.55..118.80; IdleChance 0×23, 0.1909×2; IdleMinTime 0.00195..0.01367 top 0.00195×21; IdleMaxTime 0.0326..15.182 top 0.2244×8, 0.4341×5, 0.0326×2, 0.1799×2 [confirmed]. Because all shipped TDS files have JumpChance 0, Crouch*/JumpChance 0 and only Idle populated, shipped TDS bots are pure recorded Idle playback with no probabilistic jumping/crouching [confirmed].

Installed TDS profiles (`Trainer\Bots\TDS`, 9 files; populated tracks = Idle only; GameVersion 1.0; action shares of the Idle track) [C, `botmov_compare.py --tds`]:

| File | Idle entries | Span (s) | Mean / median hold (s) | Action shares |
|---|---|---|---|---|
| FAST STRAFES 01 | 736 | 102.66 | 0.139 / 0.124 | L .2853, R .2812, FL .1427, FR .1196, F .0652, BR .0625, BL .038, B .0054 |
| FAST STRAFES 02 | 855 | 104.49 | 0.121 / 0.112 | L .2538, R .248, FL .1392, FR .124, BR .0819, F .0678, BL .0632, B .0222 |
| FAST STRAFES 03 | 819 | 104.42 | 0.127 / 0.116 | L .2637, R .2503, FL .1526, FR .116, F .0757, BR .0733, BL .0501, B .0183 |
| LONG STRAFES 01 | 114 | 94.92 | 0.835 / 0.818 | R .5, L .5 |
| LONG STRAFES 02 | 158 | 103.42 | 0.658 / 0.649 | L .5, R .5 |
| LONG STRAFES 03 | 158 | 96.43 | 0.615 / 0.608 | L .5063, R .4937 |
| MIXED STRAFES 01 | 552 | 118.71 | 0.215 / 0.155 | L .2428, R .2337, FL .1558, FR .1268, F .0924, BR .0815, BL .0634, B .0036 |
| MIXED STRAFES 02 | 510 | 92.87 | 0.182 / 0.127 | L .2255, R .2098, FL .1627, FR .1431, F .102, BR .0804, BL .0686, B .0078 |
| MIXED STRAFES 03 | 623 | 114.83 | 0.184 / 0.132 | L .2376, R .2247, FL .1685, FR .1477, F .0915, BR .069, BL .0562, B .0048 |

#### 2.4.5 Profile loading and swapping (`.bot` side)

`.bot` profile fields (`BOT-STAT`, 78 files): MovementProfilesCount 1..9 top 1×50, 3×11, 2×6, 4×3, 8×3; MovementProfilesType LEGACY×53 / TDS×25; MovementProfile01..10 names include FAST STRAFES 02, Tile, FAST STRAFES 01, MIXED STRAFES 01, CloseLongStrafesTDS, CloseFastStrafesTDS, AIR MIXED 2, STARSTRAFE, Bouncer; MovementProfileWeight01..10 0.5..48 top 1.0; SwapMovementProfiles? true 27 / false 51; CycleMovementProfiles? true 1 / false 40 (serialized occasionally); SwapProfileTimeMin 0.1..60 top 5×50, 0.1×11; SwapProfileTimeMax 0.1..60 top 15×48, 0.1×10; FinishDodgeBeforeSwap? true 16 / false 21; ChooseOppositeDirectionOnSwapLR? true 5 / false 32; ChooseOppositeDirectionOnSwapFB? true 1 / false 36; RandomizeProfileOnSpawn? true 20 / false 58; MovementProfile0NOverrideSwapTime / SwapTimeMin / SwapTimeMax per-profile override block (AB:L6041-6068) [confirmed].

Runtime effects: `FinishDodgeBeforeSwap?` is inverted when passed to `InitLMP/InitTDS` (switch at bc 8450-8491 and bc 3331-3372: `true` → passes false) [C literal]; the practical meaning (defer applying the new profile until the current dodge ends vs apply immediately) is [inferred]. `ChooseOppositeDirectionOnSwapLR/FB?` only act when `Swap?` is true and set the `Force Next ... Direction Change` flags consumed in `UpdateNextMovementLR/FB` [confirmed].

#### 2.4.6 Jump, multi-jump, crouch, idle, leap, blink, fly in Aimbeast

- Jump (LEGACY/TDS): `JumpATimer` (AB:L3042-3044, bc 73289) arms only if `CanJump?` [confirmed]. `JumpTimerEvent` (bc 104021 → 85732, AB:L3440+): `RandomBoolWithWeight(JumpChance)` → `Check Ceiling Clearance(Min Ceiling Jump Clearance)` → if `JumpCurrentCount == 0`: requires `CharacterMovement.IsMovingOnGround()`; `Jump()`; `OnJump.Broadcast()`; `Delay(0)` → reschedule at 24791; if `JumpCurrentCount != 0` and `JumpCurrentCount < JumpMaxCount` → jump again [confirmed]. Scheduling at 24791 (AB:L1067-1075): `RandomFloatInRange(JumpTimer, JumpTimerMax)`; when airborne (`JumpCurrentCount != 0`) and `Current Mov Profile Version >= 2.2`, `SelectFloat` uses `RandomFloatInRange(InAirJumpTimer, InAirJumpTimerMax)` instead [C; exact SelectFloat polarity [inferred]]. Since `JumpTimerMax` is only read when `LMP.GameVersion >= 2.1` and shipped `.lmp` max version is 1.8, shipped-corpus LEGACY profiles behave as fixed `JumpTimer` (single value) [C chain].
- Crouch: `CrouchATimer` (AB:L3045-3056, bc 73304) requires bot `Type ∈ {HUMAN(3), CAPSULE(0)}` and `CanCrouch?`; `CrouchTimerEvent` (bc 104036 → 87471, AB:L3525+): `RandomBoolWithWeight(CrouchChance)` then crouch for `Random(CrouchTimeMin, CrouchTimeMax)`, `CrouchTL` lerp of speed to `MovementSpeed × CrouchSpeedMultiplier` (bc 27150 etc.), height by `CrouchHeightMultiplier` [confirmed].
- Idle: `IdleATimer` (AB:L3001-3041, bc 72583) arms looping timer `IdleTimer` if `CanIdle?` → `IdleTimerEvent` (§2.4.2) [confirmed].
- Multi-jump: `MultiJumpATimer` (AB:L3462) + `MultiJumpTimerEvent` (bc 104041 → 86166): `EnableMultipleJump?` (always false in 78 `.bot`), `MultipleJumpNumberMin` 2 / `Max` 2..4 (top 3×75), `MultipleJumpInterval` 1..5 (top 1×76), `MultipleJumpChance` 0.2..1 (top 0.2×75); `MultiJump` (bc 86453) launches `Jump In Air(JumpVelocity)` repeatedly with `RandomFloatInRange(0.25, 0.5)` spacing until `Jumps == MultipleJumpNumber`, then clears timer, resets `Jumps = 0`, `Delay(1.0)` [confirmed].
- Blink: `Blink ATimer` (bc 86628+) arms when `EnableBlink?` and not `BlinkOnHit?` with `SelectFloat(RandomFloatInRange(BlinkInterval, Blink Interval Max), BlinkInterval, Blink Randomize Interval)`; on fire `RandomBoolWithWeight(BlinkChance)` → id 83316 (AB:L3365-3405): `GetDirectionFromMap(blink weights map, EnableBlinkWallDetection?, Blink Towards Mov Dir?)`; `Blink Direction To Vector`; `Get Blink End Location`; `CapsuleTraceSingle`; `BlinkActive? = true`; interpolation type `"EASE IN OUT"/"EASE IN"/"EASE OUT"`; `GameVersion >= 1.2/1.3/2.0` gates; duration `Random(BlinkDurationMin, Max)` or `distance / Random(Blink Speed Min, Blink Speed Max)` when type `"SPEED"`; `MoveComponentTo`; `Override Active Blink?` [C code; fine preconditions [unresolved]]. Blink weight map at bc 83378: `{"None + Forward": BlinkForwardWeight, "None + Back": BlinkBackWeight, "Right + None": BlinkRightWeight, "Left + None": BlinkLeftWeight, ... diagonals}` [C names]. `.bot` stats: EnableBlink? true 5 / false 73; BlinkInterval 0.6..4 top 3×67; BlinkChance 0.5..1 top 0.5×66; weights mostly Left/Right 1.0, diagonals 0.2; BlinkDistanceMin/Max 200..600 top 450×66/68.
- Leap: `Leap ATimer` (bc 86930+) analogous with `EnableLeap?`, `LeapOnHit?`, `LeapChance`, `LeapInterval`/`Max`, `LeapDistanceMin/Max`, `LeapZForceMin/Max`; `Leap` entry bc 87247; launch via `LaunchCharacter(vec, true, true)` with 8-direction weights and Z = `Random(LeapZForceMin, Max)`, one-shot timer `Random(LeapInterval, LeapIntervalMax)` [C names/entry; launch math from earlier trace [inferred]]. BOT-STAT: EnableLeap? always false; LeapInterval 1..3 top 3×75; LeapDistance 200..450 top 450×75; LeapZBoost 200..450.
- Fly: `Fly System` strings `"V1"`, `"V2 (LMP)"`, `"JETPACK"` (AB:L3110+, `Update Fly V2 Acceleration` AB:L8302, Jetpack routines AB:L4597-4621) [C names; fly fields not documented here, [unresolved]].

#### 2.4.7 Hitbox and bot sizing (`LoadBotModel`, `Update Bot Size By Multiplier`)

`LoadBotModel` (AB:L6479, bytecode 14865; duplicate sizing block AB:L6580-6720, bc 3246-6051) and `Update Bot Size By Multiplier` (AB:L7321, bytecode 4144): [confirmed]
- `.bot` `BotType` string → `self.Type`: `"CAPSULE"` → 0 (AB:L6523, bc 1240), `"SPHERE"` → 1 (L6702, bc 8579), `"BOX"` → 2 (L6704, bc 8607), `"HUMAN"` → 3 (L6706, bc 8635) [confirmed]. BOT-STAT: SPHERE×49, CAPSULE×29.
- Scale factor `LocalFinalSizeMultiplier = CurrentSizeMultiplier × Bot Scale Multiplier 1` [confirmed]. Spawn height: `KeepSpawnHeightFromGround?` → `Spawn Point Ground Distance`; `RandomHeightFromGround?` → `Random(HeightFromGroundMin, HeightFromGroundMax)` else `HeightFromGroundMin` [confirmed].
- Random dimensions (`CapsuleRandomDimensions?`, `SphereRandomRadius?`, `BoxRandomDimensions?`, `HumanRandomDimensions?`) cache `RandomFloatInRange(Min, Max)` of the matching `*Min/*Max` fields into `CapsuleRadiusRandom`, `CapsuleHeightRandom`, `SphereRadiusRandom`, `Box*Random`, `Head Size Random` [C names]. When a Random flag is off, the size is `Min` [read in the code] (`AB_M_BOT` offsets 6056 to 8381).
- Sizing formulas (all component world scales and `SetCapsuleSize(radius, halfHeight)` arguments in cm) [confirmed]:

| Type | Component scale / formula | Resulting collision capsule |
|---|---|---|
| 0 CAPSULE | `c_middle_c` scale `(0.35·R, 0.35·R, 0.5·H)`; `c_top`/`c_bottom_c` scale `(0.35·R)^3`; `c_head` scale `(0.35·CapsuleHeadRadius)^3`; `SetCapsuleSize(c_middle_c.X × 100, (c_middle_c.Z + c_bottom_c.Z) × 100)` | radius `35·R` cm; half-height `50·H + 35·R` cm (full height `100·H + 70·R`); at R=1, H=1: radius 35 cm, half-height 85 cm (170 cm tall); H=1.32: half-height 101 cm (202 cm) |
| 1 SPHERE | `sphere_c` scale `(0.5·R)^3`; `SetCapsuleSize(sphere_c.X × 50, same)` | sphere radius = half-height `25·R` cm (diameter `50·R` cm); R=1 → diameter 50 cm |
| 2 BOX | `box_c` scale `(0.5·Width, 0.5·Length, 0.5·Height)`; `SetCapsuleSize(box_c.X × 50, box_c.Z × 50)` | capsule radius `25·Width` cm, half-height `25·Height` cm; `Length` (Y) is visual only (collision is still a capsule) |
| 3 HUMAN | `Mesh` scale `(HumanBodyScale)^3`; `SetCapsuleSize(Mesh.X × 45, Mesh.Z × 90)`; Mesh relative Z = `HeightFromGround − Mesh.Z×90` | radius `45·HumanBodyScale` cm; half-height `90·HumanBodyScale` cm (180 cm at scale 1.0) |

- Capsule-head component: `c_head` world scale `0.35·CapsuleHeadRadius` with relative Z location `CapsuleHeadVerticalOffset` (MakeVector(0,0,offset)); the sphere of the `c_head` asset has a radius of 50 cm, so the head radius is 17.5·`CapsuleHeadRadius` cm [confirmed] (docs/porting-open-questions.md, section 7); `CapsuleHideHead?` toggles the visual head/healthbar attachment [C names].
- Size-shift timelines call `Update Bot Size By Multiplier` which rescales the component scales by `LocalFinalSizeMultiplier` and re-derives the capsule [confirmed].
- BOT-STAT hitbox values: CapsuleRadiusMin 0.05..1.0 top 1.0×48; CapsuleRadiusMax 1.0 always; CapsuleHeightMin 1.0×48, 1.32×8; CapsuleHeadRadiusMin 1.0×74; CapsuleHeadVerticalOffset -50..0 top -25×71; SphereRadiusMin 0.17..2.0 top 1.0×29; BoxHeightMin/LengthMin/WidthMin 1.0×73; HumanBodyScale 1.0 always [confirmed]. So typical CAPSULE bot: radius 35 cm, half-height 85 cm (or 101 cm for H=1.32), head offset -25 cm; typical SPHERE bot: 25 cm radius; BOX: radius 25 cm, half-height 25 cm.

### 2.5 Comparison and porting rules

#### 2.5.1 Field mapping: KovaaKs → Aimbeast

Rows give the target parameter(s). "LMP" = `.lmp`/LEGACY `LMP_C`; "TDS" = `.tds`/`TDS_C`; "BOT" = `.bot`. Where a KovaaKs key has several effects, all targets are listed. No entry in the Aimbeast column means no equivalent parameter exists (§2.5.6).

| KovaaKs key(s) | Aimbeast target | Rule / conversion | Tag |
|---|---|---|---|
| `[Dodge Profile]` `ToggleLeftRight`, `MinLRTimeChange`, `MaxLRTimeChange`, `LeftStrafeTimeMult`, `RightStrafeTimeMult` | LMP `Left/RightWeight`, `LeftMinTime/LeftMaxTime`, `RightMinTime/RightMaxTime` (+ `ForcedLR?`); TDS `A_Left_*`, `A_Right_*` tracks | Fold multipliers into per-side bounds: `LeftMinTime = MinLRTimeChange × LeftStrafeTimeMult`, `LeftMaxTime = MaxLRTimeChange × LeftStrafeTimeMult`, `RightMinTime = MinLRTimeChange × RightStrafeTimeMult`, `RightMaxTime = MaxLRTimeChange × RightStrafeTimeMult`; `LeftWeight = RightWeight = 1.0`; `ForcedLR? = true` (matches installed profiles). If `ToggleLeftRight = false`: weights 0 / times 0 (Tile-style). | [confirmed] formula/units; [inferred] multiplier→side assignment |
| `ToggleForwardBack`, `MinFBTimeChange`, `MaxFBTimeChange`, `ForwardTimeMult`, `BackTimeMult` | LMP `Forward/Back Weight`, `Forward/Back MinTime/MaxTime` (+ `ForcedFB?`); TDS `A_Forward_*`, `A_Backwards_*` | `ForwardMinTime = MinFBTimeChange × ForwardTimeMult`, `ForwardMaxTime = MaxFBTimeChange × ForwardTimeMult`, `BackMinTime = MinFBTimeChange × BackTimeMult`, `BackMaxTime = MaxFBTimeChange × BackTimeMult`; weights 1.0/1.0 when active, 0 when ToggleForwardBack false; `ForcedFB?` true to alternate. Installed profiles use weights 0.1/0.1 and unequal times. | [confirmed]/[inferred] |
| `StrafeSwapMinPause`, `StrafeSwapMaxPause` | LMP class-only `LR Swap Pause Time`, `LR Swap Pause Time Max`, `LR Swap Pause Chance` (+ FB analog) | `LR Swap Pause Time = StrafeSwapMinPause`, `...Time Max = StrafeSwapMaxPause`, `...Chance = 1.0` for every reversal; note LMP pauses only when the direction actually reverses (previous ≠ "None" and ≠ new), native LR pauses every flip in its pause branch; native FB has no pause at all, so omit FB pause fields for FB parity. | [confirmed] fields/mechanics; [inferred] chance choice; FB pause block anomaly [unresolved] |
| `TargetStrafeOverride`, `TargetStrafeMinDelay`, `TargetStrafeMaxDelay` | none in LMP/TDS (TDS partially emulates Mimic/Oppose via player-direction track choice) | No mapping; TDS: populate the 8 player-direction tracks to react to player's move direction; shipped files leave them empty, so the effect is lost in practice. | [confirmed] no field; [inferred] TDS intent |
| `MinProfileChangeTime`, `MaxProfileChangeTime` (dodge) + `[Bot Profile]` `DodgeProfileMinChangeTime`, `DodgeProfileMaxChangeTime`, `RandomizeDodgeProfiles`, `RepeatDodgeProfileEntries`, `DodgeProfileNames`, `DodgeProfileWeights` | BOT `SwapMovementProfiles?`, `SwapProfileTimeMin/Max`, `RandomizeProfileOnSpawn?`, `CycleMovementProfiles?`, `MovementProfilesCount`, `MovementProfileNN`, `MovementProfileWeightNN`, `MovementProfile0NOverrideSwapTime/SwapTimeMin/SwapTimeMax` | `SwapProfileTimeMin/Max = DodgeProfileMinChangeTime/MaxChangeTime` (prefer bot-level pair; which native pair wins is [unresolved]); `RandomizeProfileOnSpawn? = RandomizeDodgeProfiles`; `CycleMovementProfiles? = !RepeatDodgeProfileEntries`; profile names and weights copied; `SwapProfileTime` is 1:1 seconds. Per-profile overrides give the LMP a different swap interval per profile than native's [unresolved] precedence. | [confirmed] fields/units; [inferred] mapping |
| `JumpFrequency`, `MinJumpTime`, `MaxJumpTime`, `[Character Profile] CanJump`, `JumpVelocityMin/Max` | LMP `JumpChance`, `JumpTimer`, class-only `JumpTimerMax`, `CanJump?`, `JumpMaxCount=1`; BOT `JumpVelocity`, `MinJumpCeilingClearance`; TDS `JumpChance` (fixed timer 0.2) | `JumpChance = JumpFrequency` (Bernoulli press per tick); `JumpTimer = MinJumpTime`; `JumpTimerMax = MaxJumpTime` but only read when profile `GameVersion >= 2.1` (shipped max 1.8 → single `JumpTimer`, approximate the range by its mean or raise GameVersion); `CanJump? = true`; `JumpVelocity = JumpVelocityMin` (or mean of Min/Max; [inferred]); `MinJumpCeilingClearance` has no native key (set 0). | [confirmed] fields/gates; [inferred] choices |
| `CrouchInAirFrequency`, `CrouchOnGroundFrequency`, `MinCrouchTime`, `MaxCrouchTime`, `[Character] CanCrouch`, `MaxCrouchSpeed` | LMP `CrouchChance`, `CrouchTimeMin/Max`, `CrouchTimer`, `CanCrouch?`, `CrouchSpeedMultiplier`, `CrouchHeightMultiplier`; TDS `CrouchChance`, `CrouchMinTime/MaxTime`; BOT `BotType` must be CAPSULE(0) or HUMAN(3) | Different models: native toggles crouch press/release at `rand(MinCrouchTime,MaxCrouchTime)` ticks with probability air/ground frequency; LMP rolls `CrouchChance` every `CrouchTimer` s and crouches for `rand(CrouchTimeMin,CrouchTimeMax)` s. Approximate: `CrouchChance = mean(freq_ground, freq_air)` (or time-weighted), `CrouchTimeMin/Max` ≈ native hold bounds, `CrouchTimer` ≈ mean native tick spacing; `CrouchSpeedMultiplier = MaxCrouchSpeed / MaxSpeed`; `CanCrouch? = true`. No air/ground split. | [confirmed] models; [inferred] approximation |
| `AlterateJumpCrouchInput`, `ToggleUpDownMinTime`, `ToggleUpDownMaxTime`, `UpDownSwapPauseMinTime`, `UpDownSwapPauseMaxTime` | none | No Aimbeast parameter; only separate jump and crouch paths exist. | [confirmed] absence |
| `MinTargetDistance`, `MaxTargetDistance` | BOT `KeepDistanceFromPlayer?`, `DistanceFromPlayerMin/Max` | Approximate: `KeepDistanceFromPlayer? = true`, `DistanceFromPlayerMin ← MinTargetDistance`, `DistanceFromPlayerMax ← MaxTargetDistance` (band semantics confirmed in `EnvironmentCheck`, exact adjustment algorithm [unresolved]); corpus scales differ: native band max 2500; `.bot` band 400..600 typical. | [confirmed] fields/band check; [inferred] mapping |
| `BlockedMovementPercent`, `BlockedMovementReactionMin/Max`, `CounterStrafeOnCollision` | none (Aimbeast wall handling is a candidate rejection inside LR/FB draw: `TooCloseToLeft?/TooCloseToRight?`, `CheckWallDistance`) | No equivalent parameters; wall response is automatic and cannot be tuned or disabled. | [confirmed] absence/mechanism |
| `WaypointLogic`, `WaypointTurnRate`, map `SpawnPoint.Path/LoopingPath`, `Waypoint.BotPauseTime*` | none | No waypoint-following bot logic in Aimbeast; bots only roam relative to markers/player-distance. | [confirmed] absence |
| `DamageReaction*` (10 keys), `LOSReact*` (11 keys) | none | No damage/LOS reactions in LMP/TDS. Aimbeast has hit-triggered defensive options `BlinkOnHit?`/`LeapOnHit?` (outside movement profiles), and the event `ON HIT` of a bot can turn it around (`porting-followup.md`, C-014). | [confirmed] absence |
| `MinTimeBeforeShot`, `MaxTimeBeforeShot`, `IgnoreShotChance`, `DelayBeforeShot` | none in movement profiles | Aimbeast fire timing is a shooting timer (AB shooting timer + weapon profiles), not a dodge-profile parameter. | [confirmed] absence |
| `InitialForwardMovementState`, `InitialRightMovementState`, `InitialLeftRightStrafeResetBehavior`, `InitialForwardBackStrafeResetBehavior` | none | Aimbeast starts each direction with the weighted draw (or TDS chunk start, random); no initial-state or reset-behaviour selection. With `ForcedLR?`/`ForcedFB?` and `AvoidRepeatingDodgeDirections`, the weights only decide the first direction of each life, so 1 and 0 set it (porting-followup.md, C-040). | [confirmed] |
| `CooldownTime` | none (only internal `Add Movement Dodge Cooldowns`) | No exposed parameter. | [confirmed] absence |
| `PlaybackProfile`, `PlaybackOptions.*` | closest: TDS `A_*_Times/A_*_Actions` playback | Different level: TDS is a profile format with recorded tracks; no per-scenario playback file binding exists in `.bot`/LMP/TDS. | [confirmed] formats; [inferred] relation |
| `[Bot Profile]` `NoDodging`, `StandStillUntilHurt`, `ResetDodgeProfileEntries`, `RestartDodgeProfileTimerOnRespawn` | none (partial via `EnableBotMovement?`, `SwapMovementProfiles?`) | `EnableBotMovement?=false` is the closest to NoDodging; no stand-still-until-hurt / reset triggers. | [confirmed] absence |
| `[Character Profile]` `MaxSpeed`, `Acceleration`, `Friction`, `BrakingFrictionFactor`, `BrakingDeceleration`, `Gravity`, `AirControl`, `JumpVelocityMin/Max`, `CanCrouch` | BOT `MovementSpeed`, `MovementAcceleration`, `GroundFriction`, `BrakingFriction`, `BrakingDeceleration`, `GravityScale`, `AirControl`, `JumpVelocity`, plus BOT `MaxStepHeight`, `MaxWalkableFloorAngle` | 1:1 name mapping to `CharacterMovement` (§2.4.2), units cm/s, cm/s², cm/s 1:1; gravity is multiplier→multiplier; `JumpVelocity = blend(JumpVelocityMin, JumpVelocityMax)` (single value); `Gravity=0` matches `.bot GravityScale=0` (45/78 bots), `Gravity=3` maps to `GravityScale=3`. `UseCharMovSettings? = false` keeps these values (true 21/78 overrides them from trainer/scenario). | [confirmed] assignments/units; [inferred] Kovaaks side and blend |
| `[Character Profile]` `MaxCrouchSpeed` | BOT none; LMP `CrouchSpeedMultiplier` | `CrouchSpeedMultiplier = MaxCrouchSpeed / MaxSpeed` | [inferred] |
| `[Character Profile]` `AirAcceleration`, `CrouchingAcceleration`, `MaxAirSpeed`, `StopSpeed`, `StopSpeedThreshold`, `CanCrouchInAir`, `CanJumpFromCrouch`, `CanPogoJump`, `Friction` extras | none | No `.bot`/LMP/TDS field. | [confirmed] absence |
| `[Character Profile]` `MainBBType`, `MainBBHeight`, `MainBBRadius` | BOT `BotType`, `CapsuleRadiusMin/Max`, `CapsuleHeightMin/Max`, `SphereRadiusMin`, `BoxWidthMin/BoxHeightMin/BoxLengthMin`, `HumanBodyScale` (+ Random flags) | See §2.5.2 formulas. Mapping: Spheroid → `SPHERE` (`SphereRadiusMin = MainBBRadius/25`); Cylindrical → `CAPSULE` (`CapsuleRadiusMin = MainBBRadius/35`, `CapsuleHeightMin = (MainBBHeight/2 − MainBBRadius)/50`); Cuboid → `BOX` (`BoxWidthMin = MainBBRadius/25`, `BoxHeightMin = MainBBHeight/50`, `BoxLengthMin ≈ BoxWidthMin` since box collision is a capsule); HUMAN → capsule `45/90 × HumanBodyScale` with humanoid mesh. | [confirmed] Aimbeast formulas; [inferred] Kovaaks units and shape correspondence |
| `[Character Profile]` `MainBBHasHead`, `MainBBHeadRadius`, `MainBBHeadOffset`, `MainBBHide` | BOT `CapsuleHeadRadiusMin`, `CapsuleHeadVerticalOffset`, `CapsuleHideHead?` | Only CAPSULE bots have a `c_head` sphere: `CapsuleHeadRadiusMin = MainBBHeadRadius / 35` (if `c_head` base sphere radius is 100 cm; [inferred]); `CapsuleHeadVerticalOffset ≈ ±MainBBHeadOffset` (sign/origin not verified, [unresolved]); `CapsuleHideHead?` ≈ `MainBBHide`. Non-capsule bots have no head component. | [inferred]/[unresolved] |
| `[Character Profile]` flight (`IsFlyer`, `Flight*`, `HasJetpack`, `Jetpack*`) | BOT Fly system (`Fly System` "V1"/"V2 (LMP)"/"JETPACK", fly fields) | Mapping only at feature level; full `.bot` fly field names exist in `DOC:SGO §6.3`, not documented here. | [unresolved] |

#### 2.5.2 Conversion formulas and unit scaling (summary)

- Time: seconds → seconds, factor 1 [confirmed].
- Hold times: native LR delay `rand(MinLRTimeChange, MaxLRTimeChange) × mult(side)` ⇒ LMP per-side bounds (see table). Native FB delay `rand(MinFB, MaxFB) × mult(new state)` ⇒ LMP per-side bounds. Equivalent weighted hold time: `Hold(dir) = 0.5·(DirMinTime + DirMaxTime)`. [confirmed]/[inferred]
- Speed / acceleration / jump velocity: cm/s and cm/s² → identical numeric values (factor 1) [C for Aimbeast side; Kovaaks units I].
- Gravity: both are multipliers, but 1 is 800 cm/s² in KovaaKs and 1350 cm/s² in Aimbeast ⇒ factor 800 / 1350 to Aimbeast [read, C-096 in porting-followup.md].
- Crouch speed multiplier: `CrouchSpeedMultiplier = MaxCrouchSpeed / MaxSpeed` [inferred].
- Hitbox (Aimbeast is authoritative; constants from `LoadBotModel` [confirmed]):
  - CAPSULE: `radius_cm = 35·CapsuleRadius`, `halfHeight_cm = 50·CapsuleHeight + 35·CapsuleRadius`, `fullHeight_cm = 100·CapsuleHeight + 70·CapsuleRadius`.
  - SPHERE: `radius_cm = 25·SphereRadius` (diameter `50·SphereRadius`).
  - BOX: `radius_cm = 25·BoxWidth`, `halfHeight_cm = 25·BoxHeight` (Length visual only).
  - HUMAN: `radius_cm = 45·HumanBodyScale`, `halfHeight_cm = 90·HumanBodyScale` is the capsule that moves. Shots only hit the mesh, which is
    narrower and has a head (C-091).
  - Inverting to KovaaKs (`MainBBHeight` full Z extent, `MainBBRadius` half-extent X/Y):
    - Spheroid → SPHERE: `SphereRadiusMin = MainBBRadius / 25`.
    - Cylindrical → CAPSULE: `CapsuleRadiusMin = MainBBRadius / 35`, `CapsuleHeightMin = (MainBBHeight/2 − MainBBRadius) / 50` (e.g. 180 cm tall, 45 cm radius → R 1.286, H 0.90).
    - Cuboid → BOX: `BoxWidthMin = MainBBRadius / 25`, `BoxHeightMin = MainBBHeight / 50`, `BoxLengthMin = BoxWidthMin`.
  - Bounds clamp: `CapsuleRadiusMax`/`CapsuleHeightMax` must be set equal to the Min value when the corresponding `*RandomDimensions?` flag is false if the loader reads Max first — selection direction unverified [unresolved]; set both Min and Max to the same value.
  - Typical KovaaKs humanoid hitbox: Cylindrical Height 230 cm, Radius 55–60 cm (Cata IC Long Strafes h320 r58; LDDH Fixed h230 r55; MSS Raspberry v2 h320 r50; Switching Humanoid h150 r32) → CAPSULE R 1.57–1.71, H 1.10–2.04; Aimbeast installed/default H=1.0/1.32 (half-height 85/101 cm) are smaller than typical KovaaKs bots; Aimbeast SPHERE R=1.0 → diameter 50 cm matches typical Kovaaks spheres (Spheroid Height 55.2/Radius 27.6, Pasu 150/75, Sphere 55.2/27.6 examples). [confirmed] values, [inferred] comparison.
- Cadence: native updates inputs every frame via `AddMovementInput`; Aimbeast recomputes the target marker every `Delta × 3` s and moves by BT `MoveToWithTime` [confirmed]. No direct formula; see §2.5.5.

#### 2.5.3 Direction choice, randomness and timing differences

- Native axis model: LR and FB are independent 2-state axes (plus 0) each with its own timer; the next hold length is sampled uniformly from one shared `[Min,Max]` range and scaled per side by a multiplier; there are no weights and each axis ignores the other [confirmed]. Aimbeast LEGACY: direction chosen by weights relative to the sum (`LeftWeight:RightWeight`, `ForwardWeight:BackWeight`), then hold sampled from the chosen direction's own bounds → supports asymmetric bias and asymmetric ranges; `ForcedLR?`/`ForcedFB?` enforce alternation [confirmed]. Aimbeast TDS: deterministic recorded action sequence, no randomness in direction (only the chunk start index is random), track chosen by the player's current movement direction [confirmed].
- Pause on reversal: native LR can pause (`StrafeSwapMinPause/MaxPause`) on every flip when override is 0/3 and bot+0x550==0; native FB never pauses [confirmed]; LMP can pause on either axis, but only on an actual direction change, with probability per change (`*Swap Pause Chance`), duration clamped `max(rand(Time, TimeMax), 0.001)` s, emitted as a `"None"` hold whose timer resumes the committed direction (`OverrideNextMovementLR/FB`) [confirmed].
- Override / reaction systems (native): target-distance band on FB inputs; Mimic/Oppose target strafing; blocked-movement and collision counter-strafe; damage and LOS reactions; waypoint following; cooldowns [C functions/stats]. Aimbeast: only wall-proximity candidate rejection and `KeepDistanceFromPlayer?` range check exist; no reaction systems [C absence].
- Profile switching: native profile names/weights live in the Bot Profile and are switched by timers driven by dodge/bot min-max change times with random/repeat flags [C keys; runtime function roles partly I]; Aimbeast: `.bot` holds up to 10 profiles with weights; `SwapProfileTimeMin/Max` (+ per-profile overrides); `RandomizeProfileOnSpawn?` picks the first profile; `CycleMovementProfiles?` advances to next index on each swap; `FinishDodgeBeforeSwap?`, `ChooseOppositeDirectionOnSwapLR/FB?` [confirmed].
- First-direction behaviour: native explicit enum `Initial*MovementState` (Forward/Right/Random/Back/Left); Aimbeast first direction from weighted draw (LEGACY) or chunk start (TDS) [confirmed].

#### 2.5.4 Jump behaviour comparison

| Aspect | KovaaKs native | Aimbeast LMP/TDS |
|---|---|---|
| Trigger | jump timer every `rand(MinJumpTime, MaxJumpTime)` s; press when `rand01 < JumpFrequency` (press probability = `JumpFrequency`) [confirmed] | jump timer; `RandomBoolWithWeight(JumpChance)` then `Check Ceiling Clearance(Min Ceiling Jump Clearance)` then ground check for first jump [confirmed] |
| Air/ground | single timer; guards include target valid and several flags [confirmed] | first jump needs `IsMovingOnGround()`; later jumps in a `JumpMaxCount` sequence don't; in-air timer `InAirJumpTimer/Max` for profile version ≥ 2.2 [confirmed] |
| Multi-jump | none (single press/release) | `JumpMaxCount` (default 1; 2/3 in 4 workshop `.lmp`); separate `EnableMultipleJump?` burst (all 78 `.bot` false) [confirmed] |
| Crouch | separate loop keyed on in-air vs on-ground frequency; optional alternate jump/crouch mode with its own timings/pause [confirmed] | separate timer `CrouchTimer`; single `CrouchChance`; crouch for `CrouchTimeMin..Max` s; speed×`CrouchSpeedMultiplier`, height×`CrouchHeightMultiplier`; only CAPSULE/HUMAN bot types [confirmed] |
| Active in shipped data | jump/crouch frequencies nonzero in ~40% of dodge profiles [C stats] | installed `.lmp`: `CanJump?=CanCrouch?=False` ⇒ overlays off; all 25 `.tds`: `JumpChance=0`, Crouch*=0; only workshop `Bouncer.lmp` enables jump [confirmed] |

#### 2.5.5 Acceleration and locomotion model

- KovaaKs: direction state machine → per-frame `AddMovementInput` axis values (`KB:FUN_14120e3f0`/`FUN_14120e290` → `KB:FUN_14120d600`); pawn velocity/acceleration are produced by UE `CharacterMovement` configured from the `[Character Profile]` (mapping of profile keys to `CharacterMovement` not located, [unresolved]); therefore "MaxSpeed/Acceleration" are UE walk-speed/acceleration semantics [inferred]. The axis input is normalized direction × 1.0, so response is governed by CharacterMovement acceleration/friction/braking [inferred].
- Aimbeast: the bot logic outputs a world-space marker (`NextMovementPosition`) every `Delta × 3` s; the controller's behaviour tree runs `MoveToWithTime` toward it [confirmed]; `CharacterMovement` uses the explicitly assigned `MaxWalkSpeed`, `MaxAcceleration`, `GroundFriction`, `BrakingFrictionFactor`, `BrakingDecelerationWalking`, `AirControl`, `GravityScale`, `JumpZVelocity`, `MaxStepHeight`, `WalkableFloorAngle` from `.bot` [confirmed]. Dynamic speed changes (`Update Movement Speed`: idle 0, crouch multiplier, slow multiplier, events) rewrite `MaxWalkSpeed` [confirmed]. In air without `Force Max Air Acceleration?` the target string is not refreshed [confirmed].
- How `MoveToWithTime` walks [read in the code of the exe, Unreal 4.27, on 2026-12-24]: the task calls `MoveToLocation(NextMovementPosition, -1, bStopOnOverlap = false, bUsePathfinding = false, ...)` and ends at once, so the tree starts it again and again. A new call ends the one before and keeps the speed (`0x143372750`). `CharMoveComp` has `bUseAccelerationForPaths` and `bUseFixedBrakingDistanceForPaths` on, and no `FixedPathBrakingDistance`, which is 0 by default in the engine [inferred]. With the first one:
  - The input is the direction from the feet of the bot to the goal with length 1 (`FollowPathSegment`, `0x1433b4120`). It only gets smaller within the braking distance, so never here.
  - On the ground and in a fall, the part of it that leads up is taken away and its length stays 1 (`RequestPathMove`, `0x142a05b90`). So tall bots reach their whole speed too.
  - A walk that ends does not stop the body (`OnPathFinished`, `0x1433c3d80`, asks for bit 1 of `+0x124`). So a bot in a pause, whose goal is its own place, slows down by its friction.
- Porting consequence: both games move a body by input of length 1 and the friction of the character, so the same speed, acceleration and friction give the same turns. What differs is when a bot turns: Aimbeast takes over a new direction every third frame, and has other rules for distances (C-038) and walls (C-039). Nothing of it was measured in the running games.

#### 2.5.6 No-equivalent lists

KovaaKs-only (no Aimbeast `.bot`, `.lmp` or `.tds` parameter; evidence: full `.bot` field table `DOC:SGO §6.3`, LMP 32-property and TDS 27-record schemas [confirmed]):
- Dodge: `TargetStrafeOverride`, `TargetStrafeMinDelay`, `TargetStrafeMaxDelay`; `BlockedMovementPercent`, `BlockedMovementReactionMin/Max`, `CounterStrafeOnCollision`; `WaypointLogic`, `WaypointTurnRate`; all `DamageReaction*` keys (ChanceToIgnore, Cooldown, Threshold, ChangesDirection, ChangesFB, MinimumDelay, MaximumDelay, ResetTimer, TriggersProfileChange); all `LOSReact*` keys (Type, ChanceIgnore, CooldownTime, InitMin/Max, DurationMin/Max, KillBot, KillBotTimerMin/Max); `MinTimeBeforeShot`, `MaxTimeBeforeShot`, `IgnoreShotChance`, `DelayBeforeShot`; `ToggleUpDownMinTime/MaxTime`, `UpDownSwapPauseMinTime/MaxTime`, `AlterateJumpCrouchInput`; `InitialForwardMovementState`, `InitialRightMovementState`, `InitialLeftRightStrafeResetBehavior`, `InitialForwardBackStrafeResetBehavior`; `CooldownTime`; per-side strafe time multipliers (folded into per-direction LMP times, but there is no multiplier field); `PlaybackProfile`/`PlaybackOptions.*` (TDS playback is a format, not a binding).
- Bot: `NoDodging`, `StandStillUntilHurt`, `ResetDodgeProfileEntries`, `RestartDodgeProfileTimerOnRespawn` (closest `EnableBotMovement?`, `SwapMovementProfiles?`), `RepeatDodgeProfileEntries`/`RandomizeDodgeProfiles` map to `CycleMovementProfiles?`/`RandomizeProfileOnSpawn?` only approximately.
- Character: `MaxCrouchSpeed` (only ratio via LMP `CrouchSpeedMultiplier`), `CrouchingAcceleration`, `AirAcceleration`, `MaxAirSpeed`, `StopSpeed`, `StopSpeedThreshold`, `CanCrouchInAir`, `CanJumpFromCrouch`, `CanPogoJump`, `JumpVelocityMin/Max` range (single `JumpVelocity`), `MainBBType` families do not map one-to-one onto Aimbeast's capsule-based collision (BOX/Cuboid collide as a capsule), flight/jetpack parameters differ in structure.

Aimbeast-only (no KovaaKs dodge/bot/character parameter; evidence: `DOC:SCE` §4.3-§4.5 key inventory and `SCE-STAT` [confirmed]):
- Blink system: `EnableBlink?`, `BlinkChance`, `BlinkInterval`, `Blink Interval Max`, `Blink Randomize Interval`, 8-direction `Blink*Weight`, `BlinkDistanceMin/Max`, `Blink Speed Min/Max`, `BlinkDurationMin/Max`, `Blink Interpolation Type`, `EnableBlinkWallDetection?`, `Blink Towards Mov Dir?`, `BlinkOnHit?`, `Override Active Blink?`, `BlinkActive?`.
- Leap system: `EnableLeap?`, `LeapChance`, `LeapInterval`, `Leap Interval Max`, `Leap Randomize Interval`, `LeapDistanceMin/Max`, `LeapZForceMin/Max`, `Leap*Weight`, `LeapOnHit?`.
- Multi-jump burst: `EnableMultipleJump?`, `MultipleJumpNumberMin/Max`, `MultipleJumpInterval`, `MultipleJumpChance`; plus `Min Ceiling Jump Clearance`, `JumpMaxCount`.
- Direction parameters: `ForcedLR?`, `ForcedFB?`, `AvoidRepeatingDodgeDirections`, `LR Swap Pause Time/Time Max/Chance`, `FB Swap Pause Time/Time Max/Chance`, directional weights and asymmetric per-direction hold ranges.
- Profile system parameters: `SwapMovementProfiles?`, `CycleMovementProfiles?`, `FinishDodgeBeforeSwap?`, `ChooseOppositeDirectionOnSwapLR/FB?`, per-profile `MovementProfile0NOverrideSwapTime/SwapTimeMin/OverrideSwapTimeMax`, `MovementProfilesType` (LEGACY/TDS), `RandomizeProfileOnSpawn?`.
- Player-relative behaviour: `KeepDistanceFromPlayer?`, `DistanceFromPlayerMin/Max`, TDS player-movement track selection, wall-proximity candidate rejection (`TooCloseToLeft?/TooCloseToRight?`, `CheckWallDistance`).
- Character/bot systems: `UseCharMovSettings?` + scenario gravity multiplier, `EnableBotMovement?`, `IdleChance/IdleTimer/IdleTimeMin/Max` (standing still), `CrouchHeightMultiplier`, `CrouchSpeedMultiplier`, `Apply Slow`, Fly systems `V1`/`V2 (LMP)`/`JETPACK`/jetpack fields, size-shift timelines (`Update Bot Size By Multiplier`) and random spawn dimensions, hitbox families `CAPSULE`/`SPHERE`/`BOX`/`HUMAN` with `CapsuleHead*`; in TDS the recorded 9-track time/action format itself.

#### 2.5.7 Named Aimbeast profiles vs KovaaKs dodge profiles (corpus-verified)

`MATCH` compares feature vectors: effective LR/FB hold mean, spread (Max/Min), asymmetry (Right/Left, Forward/Back), jump and crouch probabilities; distance = weighted squared difference (weights in §2.1); lower is closer. Two rows per installed `.lmp`: `raw` uses the profile's serialized `JumpChance=0.2`/`CrouchChance=0.2` as the script computes; `effective` zeroes jump and crouch because `CanJump?`/`CanCrouch?` are false in all 10 installed files [confirmed].

| Aimbeast `.lmp` (installed) | Effective nearest KovaaKs `[Dodge Profile]` (d²) | Raw nearest (d²) | Assessment |
|---|---|---|---|
| FAST STRAFES 01 | `vert` [1w6tmulti layer close dodges slower smaller.sce] 0.87; `Very Short Strafes + Jump` [LDDH Fixed/Slow.sce] 1.34 | `vert` 0.63; `Very Short Strafes + Jump` 1.02 | Close to short-strafe profiles; note LMP hold 0.10..0.35 vs `vert` 0.1..0.3, LR weights equal, jump disabled |
| FAST STRAFES 02 | `idk` [1w1ts flick pressure Test.sce; Frog House Revolving; Bounce House Precise Avasive Easier] 2.51 (next `Short Strafes` 2.81 raw) | `vert` 2.57; `idk` 2.67; `Short Strafes` 2.81 | Weak match: no strong KovaaKs counterpart (short hold 0.15..0.40 with 0.05..0.10 FB) |
| FAST STRAFES 03 | `vert` 1.84; `Very Short Strafes + Jump` 2.31 | `vert` 1.60 | Moderate; short-strafe family |
| LONG STRAFES 01 | `Long Strafes` [KovaaKs Sandbox Intro Scenario.sce; Midair Mix.sce] 0.24 | `Long Strafes` / `Circle Strafe` [Bassel - 1w2ts.sce] 0.32 | Strong: corpus has a profile family literally named "Long Strafes" (168 blocks); hold 0.5..1.5 matches |
| LONG STRAFES 02 | `Long Strafes` [KovaaKs Sandbox Intro Scenario; Midair Mix] 0.36 | same `Long Strafes` set 0.44 | Strong |
| LONG STRAFES 03 | `Long Strafes` [lgc3 Reborn Easy; lgc3 Reborn; iiTzTimmy - Amphi LG 1v1 Easy] 0.24 | `Short Strafes Close 7/Mid` [Smoothair Voltaic] 0.39; `Long Strafes` [lgc3 Reborn Easy] 0.40 | Strong toward "Long Strafes" |
| MIXED STRAFES 01 | `SMS 02507` [VT PatStrafe Advanced; lgc3 Reborn Varied Easy Meso] 0.26 | `SMS 02507` 0.42 | Close (mixed 0.25..0.75 LR, FB 0.15..0.35 at 0.1 weight) |
| MIXED STRAFES 02 | `css_rasp1` [MSS Raspberry v2; MSSI Raspberry Easy] 0.55; `Short Strafes` [Switching Humanoid] 0.62 | `Medlong Strafes Close` [Kindaclose long stop strafes] 0.59; `css_rasp1` 0.71 | Moderate |
| MIXED STRAFES 03 | `css_rasp1` [MSS Raspberry v2; MSSI Raspberry Easy] 1.24; `VSFSI Raspberry 85%` 1.50 (raw) | `css_rasp1` 1.40 | Moderate-weak |
| Tile | none (nearest `Seeking` [1w1t Race WIP...] 186.35) | none 186.5 | No counterpart; profile has all weights/times 0 (bot does not dodge; Tile is a wall/surface target config) |

Named reference profiles quoted above (raw `.sce` values, `SCE-STAT`/MATCH): `vert` both toggles True, LR 0.1-0.3, FB 0.1-0.3, JumpFreq 0.25, jump 0.1-0.3, CrouchOnGround 0.25, StrafeSwapPause 0-1, MaxSpeed 952.5, Accel 5238.75, Gravity 3.8, Cylinder h224.79 r76; `Cata IC Long Strafes` LR True/FB False, LR 0.5-1.5, FB 0.2-0.5, JumpFreq 0.2, CrouchOnGround 0, MaxSpeed 1300, Accel 9000, Gravity 3, Cylinder h320 r58, DodgeProfileNames ["Long Strafes"], change 1-5 s; `Bassel - 1w2ts` Circle Strafe has TargetStrafeOverride Oppose; `LDDH Fixed` LR 0.05-0.3, jump 0, MaxSpeed 1300, Accel 9000, Cylinder h230 r55; `MSS Raspberry v2` LR 0.1-0.65, FB 0.2-0.5, jump 0, Cylinder h320 r50; `Switching Humanoid` LR 0.2-0.7, FB 0.2-0.5, jump 0, crouch 0, MaxSpeed 428.87, Accel 4000, Cylinder h150 r32; `1w1t Race WIP` both toggles False, times 0.01, jump 0, Spheroid h2 r1 [confirmed].

TDS counterparts: TDS FAST/LONG/MIXED files contain only the Idle track, i.e. they are recorded strafe sequences; their measured hold statistics (mean 0.12-0.14 s FAST, 0.82/0.65/0.61 s LONG, 0.18-0.21 s MIXED) and action shares (LONG = 50/50 L/R; FAST ≈ 28% L + 28% R + 14% FL + 12% FR + small FB; MIXED ≈ 23-24% L/R + 15-17% FL + 13-15% FR + 9-10% F) are the best available match criteria for recorded KovaaKs patterns; the corpus has no direct TDS equivalent format (no time-stamped action arrays in `.sce`) [C stats; [inferred] correspondence].

### 2.6 Open questions and evidence required

KovaaKs native:
1. `CharacterProfileNative` reader not located: field → `CharacterMovement` mapping, unit confirmation (speed, accel, gravity scale), `JumpVelocityMin/Max` selection rule, and `MainBB*` shape construction are [unresolved]. Evidence: xrefs of the `CharacterProfileNative` type registration (analogous to `FUN_14191dc40` for `DodgeProfileNative`) and its setter/tick functions.
2. `BotProfileNative` ↔ `DodgeProfileNative` field names: the bot-struct side of profile-change times (`DodgeProfileMinChangeTime/MaxChangeTime` vs dodge `Min/MaxProfileChangeTime`), which one actually drives `FUN_1411cbfa0`/`FUN_1411d6cd0`, plus the native names of `+0x118..+0x11c` fields and remaining unmapped struct ranges (`+0x2c..0x47`, `+0x78..0x7b`, `+0xa8..0xab`, `+0xb0..0xbb`, `+0xc4`, `+0xcc..0xdf`, `+0xe8..0x117`) [unresolved].
3. Purpose of `KB:FUN_1411cc050`, fields `dodge+0x828/+0x82c`, bytes `bot+0x550`, `bot+0x7d9`, guards `bot+0x429/0x42a/0x541/0x7ec`, and `FUN_1411d6da0`/`FUN_1411dba80`/`FUN_1411d1310` [unresolved].
4. Exact predicates for blocked movement (`FUN_1411d1a30`/`FUN_1411d3a80`), counter-strafe (`FUN_1411d4330`), target override `FUN_1411c7920` (Mimic/Oppose and delays), damage reaction `FUN_1411c81a0`, LOS reaction `FUN_1411c7500`, and enum numeric orders for `TargetStrafeOverride` and `Initial*` states [unresolved].
5. Playback integration (`PlaybackProfile`/`PlaybackOptions`, `NoDodging`, `StandStillUntilHurt`, `RestartDodgeProfileTimerOnRespawn`, `ResetDodgeProfileEntries`) and waypoint path following (`TickWaypointMovement`, `TickTetherMovement`, `Path` string grammar, `JumpPad`/`Teleporter` movement) [unresolved].

Aimbeast:
1. Class-only LMP fields defaults: `JumpTimerMax`, `InAirJumpTimer`, `InAirJumpTimerMax`, `LR/FB Swap Pause Time/Time Max/Chance` are 0: the class of the installed game only stores `JumpMaxCount` = 1 [confirmed].
2. Exact TDS playback timing (whether `Times[i+1]-Times[i]` is scheduled before or after applying action `i+1`), and whether the 8 non-Idle tracks are ever populated by future `.tds` tools [unresolved].
3. Meaning of `InitLMP/InitTDS(bool)` parameter, runtime effect of `FinishDodgeBeforeSwap?`, and interaction between `LoadMovementProfile(Swap=true)` and `Force Next ... Direction Change` [unresolved].
4. FB swap-pause anomaly in the dump (bc 55341-55794 and 56548-57003 compare `NextMovementFB` to `"Left"/"Right"` and jump to LR commit offsets 55192/56445 while commits use "Forward"/"Back" at 57498/58910) — re-check via raw bytecode/editor or in-game [unresolved].
5. Exact wall-proximity logic (`TooCloseToLeft?/TooCloseToRight?`, `CheckWallDistance`, `Get Wall Detection Vectors`) and `KeepDistanceFromPlayer?`/`AdjustMovementTDS` algorithm and how they interact with LR/FB timers [unresolved].
6. Local offsets and attachment of the eight marker scene components (Left, Right, Forward, Back, LeftForward, RightForward, LeftBack, RightBack) — they set the steering target distance and therefore actual travel geometry; not exported by the blueprint dump read [unresolved].
7. Version gates: `UpdateNextMovementLR` reads `self.Bot_SGO.GameVersion >= 1.8` (bc 63100) rather than the LMP `GameVersion`; confirm whether `.bot` GameVersion and `.lmp` GameVersion are used interchangeably or this is deliberate [unresolved].
8. Blink/Leap exact preconditions and math (wall trace, 8-direction weights, `Blink Speed`/duration, base radius of `c_head` for `CapsuleHeadRadius` conversion), plus fly-system fields and behaviour [unresolved].
9. `.bot` random-dimension flags semantics: whether the `*RandomDimensions? = false` path uses Min or Max of each `*Min/*Max` pair in `LoadBotModel` [unresolved].
