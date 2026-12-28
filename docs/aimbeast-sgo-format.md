# Aimbeast SGO / `.bot`, `.char`, `.weap`, `.map` binary format specification

Reverse-engineered from installed game files (read-only). Everything below marked **verified** was
confirmed by parsing real files and re-encoding their payload byte-for-byte; **inferred** claims come
from the UE4 property layout (UAssetGUI dumps of the Blueprint classes and user-defined structs),
property names, or decompiled Blueprint; **unresolved** items are not exercised by any observed file.
Field-table meanings are inferred from property names and UAsset types unless the row carries a
`[code]` marker, which means decompiled Blueprint confirms the behaviour (details in
`docs/aimbeast-semantics.md` and `docs/aimbeast-decompiled-gaps.md`). Corpus statistics come from
every installed file.

Reference prototype and validator: `scripts/check_aimbeast_sgo.py` (Python 3, stdlib only).
Usage and full output are in §10.

Corpus result: **225 files** under the two install roots — **78 `.bot`**, **44 `.char`**,
**59 `.weap`**, **44 `.map`**. All 225 pass structural validation, payload round-trip and container
rebuild (**225/225**). Engines observed: UE 4.26.1 and 4.27.2 only. Class paths:
`/Game/Aimbeast/SGOs/Bot.Bot_C`, `/Game/Aimbeast/SGOs/Character.Character_C`,
`/Game/Aimbeast/SGOs/Weapon.Weapon_C`, `/Game/Aimbeast/SGOs/Map.Map_C`. Fresh zlib compression
reproduces the original compressed bytes in **0/225** files (§2.4); payload-level identity is the
guarantee. The container and save-header framing is the same SGO format documented for `.scen` in
`docs/aimbeast-scen-format.md`; this document is self-contained.

All integers/floats are little-endian. No padding or alignment anywhere.

---

## 1. Big picture

### 1.1 File grammar

```
file        = container_record*                      (48-byte header + zlib stream, repeated to EOF)
payload     = concat(inflate(comp) for each record)
payload     = save_header
              record * count                         (top-level property: name + P + value)
              4 zero bytes                           (tail)
save_header = total_minus4 u32, unk7 u32, ue4_version u32,
              major u16, minor u16, patch u16, changelist u32,
              branch FString, zero32 u32, one8 u8, class_path FString,
              end_marker u64, count u64
record      = name FString, P u64, value
struct_array_value = count u32, inner_name FString, "StructProperty" FString,
                     inner_size i32, index i32, struct_name FString,
                     guid[16], flag u8, tag_list * count
tag_list    = ( tag )* FString("None")
tag         = name FString, type FString, size i32, array_index i32, type-specific payload
```

An SGO ("save game object", a RamaSaveObject Blueprint) file is a zlib-chunked container whose
inflated payload is a save header naming the Blueprint class, followed by a flat list of top-level
properties. Each top-level property is a name + a `u64` back-pointer `P` + its value bytes. Values
are either plain scalar or top-level-array encodings known from the class schema, or a
top-level `Array<Struct>` whose elements are lists of UE4 `FPropertyTag`-like tagged entries
terminated by `"None"`. The `.bot`, `.char`, `.weap` and `.map` classes all use this same framing;
they differ only in `class_path` (hence header length) and in their field schemas (§5–§9).

### 1.2 Installed inventory

| ext | class_path | `hdr_end` | files (game / workshop) | unique files | unique payloads | engines | record counts | container chunks | payload bytes (min..max) | file bytes (min..max) |
|---|---|---|---|---|---|---|---|---|---|---|
| `.bot` | `/Game/Aimbeast/SGOs/Bot.Bot_C` | 100 | 78 (3 / 75) | 72 | 72 | 4.26.1×27, 4.27.2×51 | 171×7, 180×7, 182×4, 183×19, 186×2, 203×2, 244×1, 266×8, 271×1, 276×17, 280×10 | 1×78 | 5961..10180 | 1975..3405 |
| `.char` | `/Game/Aimbeast/SGOs/Character.Character_C` | 112 | 44 (3 / 41) | 22 | 22 | 4.26.1×27, 4.27.2×17 | 29×44 | 1×44 | 989..1022 | 582..608 |
| `.weap` | `/Game/Aimbeast/SGOs/Weapon.Weapon_C` | 106 | 59 (3 / 56) | 22 | 22 | 4.26.1×42, 4.27.2×17 | 45×36, 49×9, 58×2, 59×12 | 1×59 | 1659..2237 | 813..1016 |
| `.map` | `/Game/Aimbeast/SGOs/Map.Map_C` | 100 | 44 (3 / 41) | 38 | 38 | 4.26.1×21, 4.27.2×23 | 13×10, 14×34 | 1×33, 2×4, 3×4, 4×1, 5×2 | 2689..593497 | 689..50420 |

Locations (only these two roots contain target files; `other=0`):

- Game install: `C:\Program Files (x86)\Steam\steamapps\common\Aimbeast\Aimbeast\Trainer\` — three
  target files per type: `Bots\SPHERE FRENZY L.bot`, `Bots\TDS\Bots\IDLE.bot`,
  `Workshop\Temp\SPHERE FRENZY L.bot`; `Characters\PISTOL.char`, `Characters\SMG.char`,
  `Workshop\Temp\PISTOL.char`; `Weapons\PISTOL.weap`, `Weapons\SMG.weap`,
  `Workshop\Temp\PISTOL.weap`; `Maps\SPHERE FRENZY MAP.map`, `Maps\template.map`,
  `Workshop\Temp\SPHERE FRENZY MAP.map`.
- Steam Workshop: `C:\Program Files (x86)\Steam\steamapps\workshop\content\1100990\<itemid>\...`
  (75 `.bot`, 41 `.char`, 56 `.weap`, 41 `.map`; file and folder names are arbitrary, some contain
  spaces).
- Duplicate content (byte-identical file copies; unique payload counts equal unique file counts):
  - `.bot`: 4 groups, 6 extra copies — `SPHERE FRENZY L.bot` ×4 (two game copies plus workshop
    items 2696281096 and 3210482650), `Gridshot.bot` ×2, `CONTROLSPHERE BOT.bot` ×2,
    `PRESSURE.bot` ×2.
  - `.char`: 11 groups, 22 extra copies — `PISTOL.char` ×6 (includes game copies), `SMG.char` ×3
    (includes game copy), `RNKD PISTOL(RELOAD).char` ×6, `RNKD LG` ×3, and 7 pairs
    (`LG CONTROL`, `RNKD PISTOL 5 SHOT`, `SMOOTHLG`, `Gravity LG-2000`, `PISTOL`,
    `ZeroGravity LG-2000`, plus `ZeroGravity Pistol r-3` ×3).
  - `.weap`: 9 groups, 37 extra copies — `PISTOL.weap` ×4 (includes game copies), `SMG.weap` ×3
    (includes game copy), `Human gun` ×3, `PISTOL(RELOAD)` ×8, `PISTOL workshop` ×13,
    `LG` ×6, `LG` ×2 (two distinct contents sharing the stem), `LG-2000` ×4, `PISTOP r-3` ×3.
  - `.map`: 3 groups, 6 extra copies — `SPHERE FRENZY MAP.map` ×5 (includes game copies),
    `1W4T RKND MAP.map` ×2, `CONTROLSPHEREMAP.map` ×2.

### 1.3 Class, engine and version history

Each file's record count identifies a schema variant. Variants correlate with the `GameVersion`
record value (stored as f32; displayed below as human decimals), not with the engine version alone.

| ext | records | files | engines | GameVersion values |
|---|---|---|---|---|
| `.bot` | 171 | 7 | 4.26.1 | 1.0×7 |
| `.bot` | 180 | 7 | 4.26.1 | 1.0×7 |
| `.bot` | 182 | 4 | 4.26.1 | 1.0×4 |
| `.bot` | 183 | 19 | 4.26.1×9, 4.27.2×10 | 1.0×19 |
| `.bot` | 186 | 2 | 4.27.2 | 1.1×2 |
| `.bot` | 203 | 2 | 4.27.2 | 1.3×2 |
| `.bot` | 244 | 1 | 4.27.2 | 1.5×1 |
| `.bot` | 266 | 8 | 4.27.2 | 1.5×8 |
| `.bot` | 271 | 1 | 4.27.2 | 1.7×1 |
| `.bot` | 276 | 17 | 4.27.2 | 1.8×17 |
| `.bot` | 280 | 10 | 4.27.2 | 1.8×10 |
| `.char` | 29 | 44 | 4.26.1×27, 4.27.2×17 | 1.0×30, 1.1×1, 1.3×3, 1.4×4, 1.5×2, 1.8×4 |
| `.weap` | 45 | 36 | 4.26.1 | 1.0×36 |
| `.weap` | 49 | 9 | 4.26.1×6, 4.27.2×3 | 1.0×9 |
| `.weap` | 58 | 2 | 4.27.2 | 1.0×1, 1.1×1 |
| `.weap` | 59 | 12 | 4.27.2 | 1.2×1, 1.3×4, 1.4×4, 1.8×3 |
| `.map` | 13 | 10 | 4.26.1 | 1.0×10 |
| `.map` | 14 | 34 | 4.26.1×11, 4.27.2×23 | 1.0×15, 1.1×3, 1.3×1, 1.5×3, 1.7×1, 1.8×11 |

Notes: the same record count can appear on both engines (`.bot` 183, `.weap` 49, `.map` 14), and a
4.27.2 file can carry `GameVersion` 1.0; several `GameVersion` values map to more than one variant
(`.bot` 1.0 → 171/180/182/183, 1.5 → 244/266, 1.8 → 276/280). Engine counts overall: 4.26.1 = 117
files, 4.27.2 = 108 files. Exact f32 `GameVersion` values: 1.0, 1.1, 1.2, 1.3, 1.4, 1.5, 1.7, 1.8
(raw f32 e.g. 1.7999999523162842 displays as 1.8).

---

## 2. Container framing

### 2.1 Record header (48 bytes)

| offset | size | field | observed value / meaning |
|---|---|---|---|
| 0x00 | u64 | magic | `0x9E2A83C1`; bytes on disk `c1 83 2a 9e 00 00 00 00` |
| 0x08 | u64 | chunk_size | `0x20000` (131072) in every file observed |
| 0x10 | u64 | comp_size | byte length of the zlib stream that follows the 48-byte header |
| 0x18 | u64 | uncomp_size | expected inflated size (== chunk_size for every non-last chunk) |
| 0x20 | u64 | comp_size (dup) | always identical to 0x10 |
| 0x28 | u64 | uncomp_size (dup) | always identical to 0x18 |

Then `comp_size` bytes of a standard zlib stream (`78 9c ...`, DEFLATE + Adler-32). A file is one or
more such records concatenated to EOF.

Sample first 72 bytes (`Trainer\Characters\PISTOL.char`, single chunk):

```
c1 83 2a 9e 00 00 00 00  00 00 02 00 00 00 00 00   magic, chunk_size=0x20000
26 02 00 00 00 00 00 00  f0 03 00 00 00 00 00 00   comp=550 (0x226), uncomp=1008 (0x3f0)
26 02 00 00 00 00 00 00  f0 03 00 00 00 00 00 00   duplicated comp/uncomp
78 9c 7d 93 bf 6f d3 40  14 c7 5f 12 10 0a 04 48   zlib stream (starts 78 9c)
69 19 40 42 b2 c4 46 44 ...
```

### 2.2 Reading

Loop while `pos < len(file)`: read the 6 u64s, verify magic and duplicated sizes, inflate
`file[pos+48 .. pos+48+comp_size]` with zlib, verify inflated length == `uncomp_size`, append to
payload, `pos += 48 + comp_size`. Every non-last chunk must inflate to `chunk_size` and the last
chunk to at most `chunk_size`. Stop at exactly EOF (no trailing bytes after the last stream).

### 2.3 Writing

Split the payload into slices of `chunk_size` bytes (preserve the value read from the file if you
round-trip an unusual one), zlib-compress each slice, and emit the 48-byte header with
`(magic, chunk_size, len(comp), len(slice), len(comp), len(slice))` followed by the stream. The last
slice may be shorter than `chunk_size` (it may also be exactly `chunk_size`). All observed `.bot`,
`.char` and `.weap` files fit in one slice (all payloads < 131072 bytes); maps reach five slices
(§2.5).

### 2.4 Compressed bytes are not bit-reproducible

Fresh Python zlib (`zlib.compress` at level 6) produces a valid stream that inflates to the identical
payload but never reproduces the original compressed bytes: **0/78** `.bot`, **0/44** `.char`,
**0/59** `.weap`, **0/44** `.map` files (0/225 total) have byte-identical compressed streams under
recompression. Both streams start `78 9c`; the original encoder (UE's bundled zlib, different match
chooser / block splitting) is not reproduced. The 48-byte header is byte-identical in every file
when the two derived `comp_size` fields at 0x10 and 0x20 are allowed to change with the new stream;
all other header fields match. **Payload identity is the guarantee.** Validators compare the
re-encoded payload bytes (all 225 match, §10); a writer should recompute `comp_size` fields. Any
valid zlib stream is accepted on read; all observed streams use the zlib wrapper (not raw deflate).

### 2.5 Multi-chunk evidence

Chunk-count distribution: `.bot` 1×78; `.char` 1×44; `.weap` 1×59; `.map` 1×33, 2×4, 3×4, 4×1, 5×2.
All 11 multi-chunk files are maps; each chunk carries its own 48-byte header, non-last chunks always
inflate to 131072 bytes, and payload = concatenation of the inflated chunks.

| map file | copies | engine | payload bytes | file bytes | chunks (comp → uncomp) |
|---|---|---|---|---|---|
| `pressure v3.map` (item 3667140196) | 1 | 4.27.2 | 593497 | 50420 | 3864→131072, 13233→131072, 13147→131072, 13150→131072, 6786→69209 |
| `REACTIVE CLICK.map` | 1 | 4.27.2 | 536209 | 13415 | 2452→131072, 3391→131072, 3365→131072, 3321→131072, 646→11921 |
| `1W1T FAR.map` | 1 | 4.27.2 | 498691 | 12744 | 2485→131072, 4167→131072, 2611→131072, 3289→105475 |
| `PASU 5TGS MAP.map` | 1 | 4.26.1 | 332150 | 6491 | 2508→131072, 2244→131072, 1595→70006 |
| `1W4T RKND MAP.map` | 2 | 4.26.1 | 273006 | 5320 | 2470→131072, 2131→131072, 575→10862 |
| `1W6TCUBE_FAR1.map` | 1 | 4.26.1 | 268377 | 5161 | 2414→131072, 2082→131072, 521→6233 |
| `QUICK SHOT MICRO.map` | 1 | 4.27.2 | 204277 | 4301 | 2539→131072, 1666→73205 |
| `RECENTERING 1W1T MAP.map` | 1 | 4.26.1 | 196174 | 4285 | 2663→131072, 1526→65102 |
| `pressure v3.map` (small, 181859 B) | 1 | 4.27.2 | 181859 | 8614 | 6185→131072, 2333→50787 |
| `PRESSURE.map` | 1 | 4.27.2 | 181859 | 8624 | 6192→131072, 2336→50787 |

Example arithmetic: `1W6TCUBE_FAR1.map` file bytes = 3×48 + 2414 + 2082 + 521 = 5161, payload bytes =
131072 + 131072 + 6233 = 268377. The largest payload and file (`pressure v3.map`, 593497 B payload,
50420 B file) satisfy 5×48 + 3864+13233+13147+13150+6786 = 50420 and
4×131072 + 69209 = 593497. `1W4T RKND MAP.map` occurs twice (byte-identical copy in two workshop
items), accounting for the 4th 3-chunk file.

---

## 3. Payload header

Offsets relative to payload start (same layout as `.scen`; verified on all 225 files):

| offset | size | type | field | observed value / meaning |
|---|---|---|---|---|
| 0x00 | u32 | `total_minus4` | always `payload_len - 4` (== `end_marker + 4`) |
| 0x04 | u32 | `unk7` | constant `7` |
| 0x08 | u32 | `ue4_version` | constant `522` (0x20a) |
| 0x0c | u16 | `major` | 4 |
| 0x0e | u16 | `minor` | 26 (4.26.x) or 27 (4.27.x) |
| 0x10 | u16 | `patch` | 1 (4.26.1) or 2 (4.27.2) |
| 0x12 | u32 | `changelist` | constant `0` |
| 0x16 | FString | `branch` | `++UE4+Release-4.26` or `++UE4+Release-4.27` (19 bytes incl. NUL; FString 4+19=23 B) |
| 0x2d | u32 | `zero32` | constant `0` |
| 0x31 | u8 | `one8` | constant `1` |
| 0x32 | FString | `class_path` | one of the four class paths (§1.2), ASCII + NUL |
| variable | u64 | `end_marker` | always `payload_len - 8` (== last record's `P`) |
| variable | u64 | `count` | number of top-level records |

Engine pairs observed: `(4, 26, 1)` with branch `++UE4+Release-4.26` and `(4, 27, 2)` with branch
`++UE4+Release-4.27`. No other minor/patch/branch/`ue4_version` combination occurs. The header end
(`hdr_end`) is fixed per extension because the class path is fixed:

| ext | class_path FString bytes (incl. length prefix) | `hdr_end` = 50 + class_path FString + 16 |
|---|---|---|
| `.bot` | 4 + 30 (`/Game/Aimbeast/SGOs/Bot.Bot_C`, 29 chars + NUL) | 100 |
| `.char` | 4 + 42 (`/Game/Aimbeast/SGOs/Character.Character_C`, 41 chars + NUL) | 112 |
| `.weap` | 4 + 36 (`/Game/Aimbeast/SGOs/Weapon.Weapon_C`, 35 chars + NUL) | 106 |
| `.map` | 4 + 30 (`/Game/Aimbeast/SGOs/Map.Map_C`, 29 chars + NUL) | 100 |

Fixed prefix before the FString is 50 bytes (0x32): 22 bytes of fixed header + 23-byte branch
FString + 4-byte `zero32` + 1-byte `one8`; then `class_path` FString, 8-byte `end_marker`, 8-byte
`count`.

Sample `.char` payload first 64 bytes (`PISTOL.char`, payload length 1008, `hdr_end` 112):

```
0x0000  ec 03 00 00                                       total_minus4 = 1004
0x0004  07 00 00 00                                       unk7 = 7
0x0008  0a 02 00 00                                       ue4_version = 522
0x000c  04 00 1a 00 01 00                                 major=4 minor=26 patch=1
0x0012  00 00 00 00                                       changelist = 0
0x0016  13 00 00 00 2b 2b 55 45 34 2b 52 65 6c 65 61 73   branch FString len 19
0x0026  65 2d 34 2e 32 36 00                              "++UE4+Release-4.26\0"
0x002d  00 00 00 00                                       zero32 = 0
0x0031  01                                                one8 = 1
0x0032  2a 00 00 00 2f 47 61 6d 65 2f 41 69 6d 62 65 61   class_path FString len 42 (0x2a)
0x0042  73 74 2f 53 47 4f 73 2f 43 68 61 72 61 63 74 65   "...st/SGOs/Characte..."
...
0x0060  00 00 00 00 00 00 00 00                           end_marker = 1000 (0x3e8)
0x0068  1d 00 00 00 00 00 00 00                           count = 29
0x0070  ...                                               first record
```

The class path spans payload bytes 0x36..0x5f (`/Game/Aimbeast/SGOs/Character.Character_C\0`);
`end_marker` at 0x60 is 1000 = 1008 − 8; `count` at 0x68 is 29. Worked per-type headers:
`IDLE.bot` (`.bot`, 100, count 171), `PISTOL.weap` (`.weap`, 106, count 49), `template.map`
(`.map`, 100, count 13) in §6–§9.

---

## 4. Top-level records and value encodings

### 4.1 FString

```
FString = len i32, bytes
```

`len > 0`: `len` bytes follow, including a trailing NUL (`00`), decoded as ASCII/latin1. All corpus
strings are ASCII (no UTF-16 strings observed). `len == 0`: no bytes follow (just the 4-byte zero) —
this is how empty strings and empty class-path arrays are encoded. Negative `len` would mean UTF-16LE
(bug: not exercised by these four classes; the validator decodes it defensively). Examples:
`09 00 00 00 4D 6F 76 53 70 65 65 64 00` = length 9, `"MovSpeed\0"`; `00 00 00 00` = empty string.

### 4.2 Top-level record framing

```
record = name FString, P u64, value bytes
```

`name` is the UR property name (no GUID suffix at top level). `P` is a `u64` equal to
**`value_end - 4`**, where `value_end` is the payload offset immediately after the value. The value
starts immediately after the `P` field; its length is known from the field's schema (scalar size,
array count, or struct-array `inner_size` + element tag lists). Consequences (verified on all 225
files):

- For values of 4 or more bytes, `P` lies at or after the start of the value; for the common 4-byte
  scalar (`f32`, last record), `P == value_start == value_end - 4`.
- For values shorter than 4 bytes (1-byte bools), `P < value_start`: the `u64` `P` itself ends
  *after* the value byte. Example from `PISTOL.char`: record `Invincible?` has `P = 770` (0x302) but
  its value byte `01` is at offset 773 (0x305); `value_end = 774`, so `P = 774 - 4 = 770`.
- The header's `end_marker` equals the last record's `P`, and the last record is always
  `GameVersion` (4-byte f32): `P = value_start = payload_len - 8`, value occupies
  `[payload_len-8, payload_len-4)`, and the final 4 bytes of the payload are `00 00 00 00`.
- A reader parses `name`, reads `P`, parses the value from the current cursor according to the
  schema, then asserts `P == cursor_after_value - 4`. Do not use `P` alone to locate the value start
  or length.

First records of `PISTOL.char` (payload offset 0x70 = 112 = `hdr_end`):

```
000070  07 00 00 00 48 65 61 6c 74 68 00 83 00 00 00 00
000080  00 00 00 00 00 c8 42 09 00 00 00 4d 6f 76 53 70
000090  65 65 64 00 9c 00 00 00 00 00 00 00 00 80 09 44
```

Decoded:

| bytes | field | value |
|---|---|---|
| 0x70..0x73 `07 00 00 00`, 0x74..0x7a `"Health\0"` | name FString | `Health` (len 7) |
| 0x7b..0x82 `83 00 00 00 00 00 00 00` | P u64 | 131 (0x83) |
| 0x83..0x86 `00 00 c8 42` | f32 | 100.0 (`value_end` 0x87; 0x87−4 = 131 = P) |
| 0x87..0x8a `09 00 00 00`, 0x8b..0x93 `"MovSpeed\0"` | name FString | `MovSpeed` (len 9) |
| 0x94..0x9b `9c 00 00 00 00 00 00 00` | P u64 | 156 (0x9c) |
| 0x9c..0x9f `00 80 09 44` | f32 | 550.0 (`value_end` 0xa0; 0xa0−4 = 156 = P) |

The 1-byte-bool quirk in `PISTOL.char` (`Invincible?` record at 0x2ed, payload offsets):

```
0002ed  0c 00 00 00 49 6e 76 69 6e 63 69 62 6c 65 3f 00
0002fd  02 03 00 00 00 00 00 00 01
```

`name_start` 749; FString len 12 `"Invincible?\0"` (0x2ed..0x2fc); `P = 0x0302 = 770`
(0x2fd..0x304); value byte `01` at 0x305 (773); `value_end` = 774; 774 − 4 = 770. Note `P` bytes
0x302..0x303 overlap the region before the value.

### 4.3 Type codes and top-level value encodings

The schema tables (§6–§9) use these type codes (derived from the UAsset property type of each
field):

| code | UE property type | top-level value bytes | observed in corpus |
|---|---|---|---|
| `F` | FloatProperty | f32, 4 bytes | `.bot` 177, `.char` 22, `.weap` 40, `.map` 1 (GameVersion) |
| `I` | IntProperty | i32, 4 bytes | `.weap` 4 (e.g. `AmmoCount`, `BurstBulletsCount`, interpolation steps) |
| `B` | BoolProperty | 1 byte `00`/`01` | `.bot` 73, `.char` 4, `.weap` 9 |
| `S` | StrProperty | FString | `.bot` 30, `.char` 3, `.weap` 5, `.map` 1 (`LastEdited`) |
| `E` | ByteProperty (enum) | FString enum literal | `.weap` 2 (`RecoilInterpolationType` = `EEasingFunc::EaseOut`; `RecoilResetInterpolation` = `EEasingFunc::EaseInOut`) |
| `AC` | Array<Class> | `u32 count`, then `count` FStrings | `.map` 4 (`Objects`, `InvisibleWalls`, `AISpawnPoints`, `PSpawnPoints`) |
| `AI` | Array<Int> | `u32 count`, then `count` i32 | `.map` 1 (`AISpawnPointsGroups`) |
| `AS:<Struct>` | Array<Struct> | struct-array value (§4.4) | `.map` 7 names (Transform ×4, Jump_Pad_Struct, Teleporter_Struct, Container_Struct); `.weap` 1 (`RecoilPattern` → Vector2D) |

Notes:

- A `ByteProperty` top-level value is not a byte; it is the enum value's FString name
  (`EEasingFunc::EaseOut`, `EEasingFunc::EaseInOut`). This is confirmed for the two observed weapon
  fields; a `ByteProperty` inside a struct tag list is unobserved.
- `Vector` and `Quat` appear nested inside `Transform` tags (raw 3×f32 / 4×f32 bodies), and `Vector` and
  `Rotator` as items of lists in `Container_Struct` (§9.7);
  `Vector2D` appears only as the declared element struct of the always-empty `RecoilPattern`.
- `AC` strings are full UE class object paths such as
  `/Game/Aimbeast/Editor/Blocks/SM_Platform_4x4.SM_Platform_4x4_C`.
- No other top-level value forms occur in these four classes (no top-level `Array<Float>`,
  `Array<Str>`, `Map`, etc.).

### 4.4 Top-level `Array<Struct>` value header

Every `AS` record's value starts with a fixed header, present even when `count == 0`:

```
count        u32          number of elements
inner_name   FString      always equals the top-level record name
type_first   FString      always "StructProperty"
inner_size   i32          byte length of all count tag lists concatenated (incl. None terminators);
                          0 when count == 0
index        i32          always 0
struct_name  FString      element struct asset name (Transform, Vector2D, ...)
guid         16 bytes     fixed per struct type (all-zero for engine structs)
flag         u8           always 0
elements     tag_list * count
```

Tag lists inside elements are described in §4.5; `inner_size` equals the byte length of the
`elements` region (the validator enforces this) and is the value's size indicator for skipping.

Observed top-level struct arrays and their headers:

| record (ext) | struct_name | 16-byte GUID (raw hex, as stored) | counts observed |
|---|---|---|---|
| `ObjectsTransform`, `InvisibleWallsTransform`, `AISpawnPointsTransform`, `PSpawnPointsTransform` (`.map`) | `Transform` | 16 zero bytes | 0..154 |
| `JumpPads` (`.map`) | `Jump_Pad_Struct` | `747a385db8223944b99ea73e718b7d38` | 0, 135 |
| `Teleporters` (`.map`) | `Teleporter_Struct` | `fb23f4de89e36348a2d46962a5f84e33` | 0, 1 |
| `Containers` (`.map`) | `Container_Struct` | `f59a4723077d7e4e94609eb5a21c2d4a` | 0, 1, 2 |
| `RecoilPattern` (`.weap`) | `Vector2D` | 16 zero bytes | 0 only |

The user-defined-struct GUIDs correspond to UAsset Guid properties: Jump_Pad_Struct
`{5D387A74-4439-22B8-3EA7-9EB9387D8B71}`, Teleporter_Struct
`{DEF423FB-4863-E389-6269-D4A2334EF8A5}`, Container_Struct
`{23479AF5-4E7E-7D07-B59E-60944A2D1CA2}`; raw serialized bytes are the little-endian field order
shown in the table.

Example empty header (`JumpPads` in `template.map`, value length 81 bytes):

```
00 00 00 00                                             count = 0
09 00 00 00 4a 75 6d 70 50 61 64 73 00                  inner_name "JumpPads\0"
0f 00 00 00 53 74 72 75 63 74 50 72 6f 70 65 72 74 79 00 type "StructProperty\0"
00 00 00 00                                             inner_size = 0
00 00 00 00                                             index = 0
10 00 00 00 4a 75 6d 70 5f 50 61 64 5f 53 74 72 75 63   struct_name len 16 "Jump_Pad_Struct\0"
74 00
74 7a 38 5d b8 22 39 44 b9 9e a7 3e 71 8b 7d 38        16-byte GUID
00                                                      flag = 0
```

Other empty headers: `Teleporters` = 86 bytes, `Containers` = 84 bytes, `RecoilPattern` = 79 bytes,
`InvisibleWallsTransform` = 90 bytes (`inner_name` length difference); all are header-only when
count is 0. Example non-empty header (`ObjectsTransform` in `template.map`, 4 elements,
`inner_size = 1012 = 4 × 253`):

```
04 00 00 00                                             count = 4
11 00 00 00 4f 62 6a 65 63 74 73 54 72 61 6e 73 66 6f   inner_name len 17 "ObjectsTransform\0"
72 6d 00
0f 00 00 00 53 74 72 75 63 74 50 72 6f 70 65 72 74 79   type_first len 15 "StructProperty\0"
00
f4 03 00 00                                             inner_size = 1012 (0x3f4)
00 00 00 00                                             index = 0
0a 00 00 00 54 72 61 6e 73 66 6f 72 6d 00               struct_name len 10 "Transform\0"
00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00         16-byte GUID = zero
00                                                      flag = 0
09 00 00 00 52 6f 74 61 74 69 6f 6e 00                  first element tag: "Rotation\0"
...
```

### 4.5 Tag lists (struct elements)

Each element of a top-level struct array is a tag list: zero or more tags followed by the FString
terminator `"None"` (`05 00 00 00 4e 6f 6e 65 00`, 9 bytes). Observed element tag lists are never empty;
a `Transform` element is exactly three tags (`Rotation`, `Translation`, `Scale3D`) + `None` = 253
bytes.

```
tag = name FString, type FString, size i32, array_index i32 (=0 always), payload
```

| tag type | payload after `array_index` | `size` field | notes |
|---|---|---|---|
| `FloatProperty` | `u8 has_guid=0`, f32 | 4 | value bytes follow flag |
| `IntProperty` | `u8 has_guid=0`, i32 | 4 | |
| `BoolProperty` | `u8 value` (0/1), `u8 has_guid=0` | 0 | **value byte comes before the has-guid byte**, and there is no body after it; `01 00` = true, `00 00` = false |
| `StrProperty` | `u8 has_guid=0`, FString | byte length of FString | |
| `ByteProperty` | `u8 has_guid=0`, FString enum literal | byte length of FString | only in `Container_Struct` (§9.7) |
| `StructProperty` | `struct_name` FString, 16-byte GUID (all zero), `u8 struct_flag=0`, then `size` body bytes | body length | body parsed as nested tag list only when `struct_name == "Transform"` (253 bytes); other struct bodies are raw (`Quat` 16 = 4×f32, `Vector` 12 = 3×f32) |
| `ArrayProperty` | `inner_type` FString, `u8 has_guid=0`, then `size` body bytes | body length | body = `u32 count` + items. Scalar inner (`IntProperty`, `FloatProperty`, `StrProperty`, `BoolProperty`, `ByteProperty`): `count` raw items (4-byte int/float, FString, 1-byte bool/byte). Struct inner (`StructProperty`): after count, one repeated struct tag header (`name` FString, `"StructProperty"` FString, `size` i32, `array_index` i32, `struct_name` FString, 16-byte GUID, `u8 flag`) then `count` tag lists, or only the numbers of each item for `Vector2D`, `Vector`, `Rotator` and `Quat` (§9.7). |

Tag names inside user-defined-struct arrays carry a Blueprint GUID suffix of the form
`<FieldName>_<Index>_<32-hex GUID>` (e.g. `Transform_2_838FEC674885AD481EF67B97882E9264`);
`Transform` inner fields (`Rotation`, `Quat`, `Translation`, `Vector`, `Scale3D`) and
`None` have no suffix. Top-level field names have no GUID suffix.

Transform encoding details (verified on 1869 + 293 + 11748 + 44 + 270 + 1 map elements):

- A top-level `Transform` element tag list: `Rotation_StructProperty` body 16 bytes (Quat x,y,z,w
  f32) + `Translation_StructProperty` body 12 bytes (Vector x,y,z f32) + `Scale3D_StructProperty`
  body 12 bytes (Vector x,y,z f32) + `None` = 253 bytes (`inner_size = 253 × count`).
- Tag byte sizes inside a Transform list: `Rotation` tag = 66 header + 16 body = 82 B; `Translation`
  = 71 + 12 = 83 B; `Scale3D` = 67 + 12 = 79 B; `None` terminator = 9 B; total 253 B.
  Each StructProperty header = name FString + type FString (19 B) + size 4 + index 4 + struct_name
  FString (`Quat` 9 B or `Vector` 11 B) + 16-byte zero GUID + 1-byte flag.
- A nested `Transform_<n>_<guid>` StructProperty inside `Jump_Pad_Struct` / `Teleporter_Struct` /
  `Container_Struct` / `Image_Block_Settings` has `size = 253` and its body is exactly one Transform
  tag list (`Rotation`/`Translation`/`Scale3D`/`None`) — the same bytes as a top-level Transform
  element, wrapped in an outer StructProperty header (`struct_name = "Transform"`).
- Bool tag byte layout example from `APEXField.map` Teleporter tag `ShowInGame_22_...`:
  `... "ShowInGame_22_AC115820445E2329647E11A272F8D8CF\0" "BoolProperty\0" 00 00 00 00 00 00 00 00 01 00`
  (size = 0, array_index = 0, value = 01, has_guid = 00), followed immediately by the next tag name.
  A false bool ends `00 00` instead.
- ArrayProperty tag example (`OutIDs_35_...` in the same Teleporter):
  `... "OutIDs_35_FFF1EA614422E69651C6E59F1ACBE2E2\0" "ArrayProperty\0" 04 00 00 00 00 00 00 00
  0c 00 00 00 "IntProperty\0" 00 00 00 00 00` — size 4, index 0, inner_type `IntProperty`,
  has_guid 0, body `00 00 00 00` (count 0). `OutWeights_38_...` is identical with inner_type
  `FloatProperty`.

---

## 5. Schema conventions for §6–§9

Each class has one canonical record order, shown as the `#` column in the per-type tables. Every
file's record names are a strictly increasing subsequence of that order with no duplicates,
`GameVersion` last, and a record count in the class's known variant set; `.char` must equal the
29-name list exactly. Names never serialized by any installed file are listed in a separate table
under each type.

- `type` is the value code from §4.3: `F` f32, `I` i32, `B` bool u8, `S` FString, `E` enum
  ByteProperty literal (FString), `AC` Array<Class>, `AI` Array<Int>, `AS:<Struct>` Array<Struct>.
- `present`: `all` when every installed file of the type serializes the field, otherwise the
  file record counts (variants) that serialize it; `—` when never serialized.
- `CDO default` is the value from the class default object dump: 92 serialized properties for
  `Bot_C`, 7 for `Weapon_C` (the 58+ recoil fields: `RecoilInterpolationType/EaseExp/Steps`,
  `RecoilResetDelay`, `RecoilResetInterpolation/EaseExp/Steps`), none captured for `Character_C`
  or `Map_C`. `—` means no CDO entry was captured; the UE type zero value (0, 0.0, false, `""`)
  is the fallback class default, and files normally serialize their own explicit value.
- `corpus stats` aggregates every occurrence across the 225 installed files (duplicates included).
  Floats are printed as the shortest decimal that round-trips to the same f32; floats with
  `distinct 1` read `always x`. Booleans read `always true (n)`, `always false (n)` or
  `true×a, false×b`. Strings/enums list `N distinct: value×count` (leading values shown when more
  than 7–10). Class arrays list `len min..max, total N, distinct D` with trailing class names only
  (full paths in §9.3). Struct arrays list total elements, per-file min..max and empty-file count.
  `GameVersion` shows the exact f32 distribution as file counts.
- `meaning` is inferred from the property name, CDO value and decompiled Blueprint unless marked
  `[code: ...]`, which cites behavior confirmed in decompiled Blueprint (`aimbeast-semantics.md`).

---

## 6. `.bot` — Bot_C save objects

### 6.1 Overview

- Class `/Game/Aimbeast/SGOs/Bot.Bot_C`; `hdr_end = 100`; 78 files (3 game, 75 workshop), 72 unique
  payloads; engines 4.26.1×27, 4.27.2×51; payloads 5961..10180 bytes; always one container chunk.
- Canonical class schema: **324 names** = 323 fields + `GameVersion` last. 280 names occur in the
  corpus (279 fields + `GameVersion`); 44 class fields are never serialized by any installed file
  (listed in §6.3).
- Ordering rule (validator-enforced on all 78 files): records are serialized in class property
  order, i.e. strictly increasing index in the 324-name canonical list; `GameVersion` is always the
  last record; no duplicate names; `BotType`, `Health`, `MovementSpeed` are present in every file.
  Each file contains an order-preserving subset of the canonical list; the 11 observed variants
  (§6.2) are nested supersets built up over game versions.
- Defaults: the `Default__Bot_C` CDO (UAssetJSON dump) serializes 92 properties; those values appear
  in the `CDO default` column. `—` means the property has no serialized CDO entry and falls back to
  the UE type zero value (0 / 0.0 / false / empty string). Some class fields that no file serializes
  still have explicit CDO defaults (e.g. `MovementProfileNNSwapTimeMin = 1.0`,
  `...SwapTimeMax = 5.0`, `BlinkSpeedMin/Max = 200.0`).
- Units are inferred from UE conventions and names: `uu` = Unreal units (cm), `s` = seconds,
  angles in degrees, weights/factors 0..1. Quaternion/Transform semantics are inherited from UE.

### 6.2 Variants (11 record counts)

| records | files | engines / GameVersion | fields added relative to the previous variant | running field count (incl. GameVersion) |
|---|---|---|---|---|
| 171 | 7 | 4.26.1 / 1.0 | base record set (170 fields + GameVersion) | 171 |
| 180 | 7 | 4.26.1 / 1.0 | +9: `EnableSizeShifting?`, `InitialSizeMultiplier`, `MidSizeMultiplier`, `EndSizeMultiplier`, `InitialSizeDuration`, `MidSizeDuration`, `EndSizeDuration`, `SizeShiftEndTrigger`, `SizeShiftEndDamage` | 180 |
| 182 | 4 | 4.26.1 / 1.0 | +2: `EnableBlinkWallDetection?`, `EnableLeapWallDetection?` | 182 |
| 183 | 19 | 4.26.1×9, 4.27.2×10 / 1.0 | +1: `FlyIndipendedSpeed?` | 183 |
| 186 | 2 | 4.27.2 / 1.1 | +3: `CycleMovementProfiles?`, `BlinkTowardsMovDir?`, `LeapTowardsMovDir?` | 186 |
| 203 | 2 | 4.27.2 / 1.3 | +17: `OverrideActiveBlink?`, `BlinkRandomizeInterval`, `BlinkIntervalMax`, `LeapRandomizeInterval`, `LeapIntervalMax`, `EventIntervalMax_1..5`, `EventRandomizeInterval_1..5?`, `FlyEaseBlendExp`, `BlinkInterpolationType` | 203 |
| 244 | 1 | 4.27.2 / 1.5 | +41: `MinJumpCeilingClearance`, `FinishDodgeBeforeSwap?`, `ChooseOppositeDirectionOnSwapLR?`, `ChooseOppositeDirectionOnSwapFB?`, `SizeShiftingType`, `FlyIgnoreWallDetection`, `FlyAvoidRepeatingDodgeDirections`, `FlyForcedUD?`, `FlyUpMinTime`, `FlyUpMaxTime`, `FlyDownMinTime`, `FlyDownMaxTime`, `FlyUpWeight`, `FlyDownWeight`, `FlyUpSpeedRandomize?`, `FlyUpSpeed`, `FlyUpMaxSpeed`, `FlyDownSpeedRandomize?`, `FlyDownSpeed`, `FlyDownMaxSpeed`, `FlyUpAcceleration`, `FlyDownAcceleration`, `FlyUpDeceleration`, `FlyDownDeceleration`, `FlyPauseSwap`, `FlyPauseTimeMin`, `FlyPauseTimeMax`, `Fly System`, `WallDetectionForwardRange`, `WallDetectionBackRange`, `WallDetectionRightRange`, `WallDetectionLeftRange`, `WallDetectionUpRange`, `WallDetectionDownRange`, `SizeMultiplierAt0Health`, `SizeInterpolationSpeed(HB)`, `UseFlatBaseForFloorsChecks?`, `BlockWallDetectionFromOtherBots?`, `KillScoreMultiplier`, `BodyHitScoreMultiplier`, `HeadshotScoreMultiplier` | 244 |
| 266 | 8 | 4.27.2 / 1.5 | +22: `LimitTerminalVelocity?`, `TerminalVelocity`, `TerminalVelocityDrag`, `Override Movement Dir To Blink Dir?`, `EnableMovement/FlyDodgeCooldown`, `Movement/FlyDodgeCooldownMin`, `Movement/FlyDodgeCooldownMax`, `TimeScale`, `JetpackRandomizeActivationInterval`, `JetpackActivationIntervalMin`, `JetpackActivationIntervalMax`, `JetpackActivationChance`, `JetpackRandomizeForce`, `JetpackForceMin`, `JetpackForceMax`, `JetpackTimeToFullForce`, `JetpackForceDurationMin`, `JetpackForceDurationMax`, `JetpackMinCeilingClearance`, `JetpackFallingBrakingSpeedSpin`, `JetpackForceActivateWhenGrounded`, `JetpackMaxSpeed` | 266 |
| 271 | 1 | 4.27.2 / 1.7 | +5: `BackAngleMultiplier`, `BlinkForwardAngleMultiplier`, `BlinkBackAngleMultiplier`, `JetpackDeactivationChance`, `JetpackMinFloorClearance` | 271 |
| 276 | 17 | 4.27.2 / 1.8 | +5: `FlyUpSpeedRandomizeBehaviour`, `FlyDownSpeedRandomizeBehaviour`, `FlyNormalizeMovementSpeed`, `FlySpeedScaledAccelerationDeceleration`, `EnableJoinDirectionsBelowCooldown` | 276 |
| 280 | 10 | 4.27.2 / 1.8 | +4: `JetpackJumpBeforeActivation`, `JetpackActivationDelayAfterJumpMin`, `JetpackActivationDelayAfterJumpMax`, `JetpackAllowJumpInAir` | 280 |

Fields never serialized (44) are all in the class schema between or after the base fields; see the
separate table in §6.3. A writer should preserve the source variant's record list rather than
add/remove fields, because variant choice depends on the game build (see §1.3 and §11).

### 6.3 Field tables

Column definitions are in §5; `[code]` marks behavior confirmed in decompiled Blueprint.

| # | field | type | present | CDO default | corpus stats | meaning |
|---|---|---|---|---|---|---|
| 0 | `BotType` | S | all | — | 2 distinct: `SPHERE`×49, `CAPSULE`×29 | Bot collision/visual shape; string enum, observed `SPHERE`, `CAPSULE`. |
| 1 | `RandomHeightFromGround?` | B | all | — | always false (78) | Randomize spawn height inside [HeightFromGroundMin, HeightFromGroundMax]. |
| 2 | `HeightFromGroundMin` | F | all | — | 0.0..20.0; distinct 2; top: 0.0×77, 20.0×1 | Min spawn height offset (uu). |
| 3 | `HeightFromGroundMax` | F | all | — | 0.0..600.0; distinct 2; top: 0.0×74, 600.0×4 | Max spawn height offset (uu). |
| 4 | `Invincible?` | B | all | — | true×35, false×43 | Bot cannot be damaged. [code: copied by `AB_M_BOT.Load Bot Config`] |
| 5 | `Health` | F | all | — | 1.0..1000.0; distinct 7; top: 1.0×42, 100.0×27, 1000.0×4, 20.0×2, 15.0×1 | Health and max health. [code: copied by `AB_M_BOT.Load Bot Config`] |
| 6 | `LifeTime?` | B | all | — | true×36, false×42 | Enable finite lifetime. |
| 7 | `LifeTime` | F | all | — | 0.5..33.0; distinct 10; top: 0.5×42, 18.6×11, 18.0×8, 3.85×6, 15.0×5 | Bot lifetime in seconds when LifeTime? is enabled. [code: copied by Load Bot Config] |
| 8 | `JumpVelocity` | F | all | — | 0.0..950.0; distinct 5; top: 800.0×58, 0.0×16, 360.0×2, 500.0×1, 950.0×1 | Jump Z impulse (uu/s). [code: copied by Load Bot Config] |
| 9 | `MinJumpCeilingClearance` | F | 244,266,271,276,280 | — | 0.0..400.0; distinct 2; top: 0.0×35, 400.0×2 | Min free ceiling space needed to jump (uu). |
| 10 | `UseCharMovSettings?` | B | all | — | true×21, false×57 | Take movement settings from the character instead of this block. |
| 11 | `MovementSpeed` | F | all | — | 0.0..1710.0; distinct 27; top: 550.0×11, 0.0×10, 1300.0×10, 600.0×6, 400.0×5 | Ground movement speed (uu/s). [code: copied by Load Bot Config] |
| 12 | `MovementAcceleration` | F | all | — | 0.0..100000.0; distinct 27; top: 4096.0×14, 5000.0×10, 6000.0×10, 0.0×8, 2000.0×7 | Movement acceleration (uu/s²). |
| 13 | `GroundFriction` | F | all | — | 0.0..128.0; distinct 10; top: 4.0×49, 0.0×15, 2.0×4, 1.0×3, 128.0×2 | Ground friction. |
| 14 | `BrakingFriction` | F | all | — | 0.0..256.0; distinct 8; top: 2.0×46, 0.0×13, 1.0×6, 4.0×5, 36.0×4 | Braking friction. |
| 15 | `BrakingDeceleration` | F | all | — | 0.0..96000.0; distinct 21; top: 2048.0×35, 1000.0×10, 0.0×9, 2500.0×4, 25000.0×3 | Braking deceleration (uu/s²). |
| 16 | `MaxWalkableFloorAngle` | F | all | — | 0.0..100.0; distinct 6; top: 40.0×47, 0.0×24, 10.0×3, 2.0×2, 65.0×1 | Max walkable floor angle (degrees). |
| 17 | `MaxStepHeight` | F | all | — | 0.0..165.0; distinct 6; top: 75.0×47, 0.0×22, 90.0×4, 10.0×3, 100.0×1 | Max step height (uu). |
| 18 | `AirControl` | F | all | — | 0.0..1.0; distinct 5; top: 0.0×59, 1.0×12, 0.1×3, 0.25×2, 0.5×2 | Air control factor. |
| 19 | `GravityScale` | F | all | — | 0.0..2.2; distinct 6; top: 0.0×45, 2.2×29, 0.55×1, 0.6×1, 0.8×1 | Gravity scale. |
| 20 | `KeepSpawnHeightFromGround?` | B | all | — | true×10, false×68 | Spawn at ground-trace Z + CapsuleHeightMin; takes priority over SpawnInAir?. [code] |
| 21 | `LimitTerminalVelocity?` | B | 266,271,276,280 | — | true×5, false×31 | Clamp fall speed with TerminalVelocity / TerminalVelocityDrag. |
| 22 | `TerminalVelocity` | F | 266,271,276,280 | 2000.0 | 150.0..2000.0; distinct 5; top: 2000.0×31, 800.0×2, 150.0×1, 180.0×1, 360.0×1 | Terminal fall speed cap (uu/s). |
| 23 | `TerminalVelocityDrag` | F | 266,271,276,280 | 40.0 | 0.0..40.0; distinct 2; top: 40.0×31, 0.0×5 | Drag applied against terminal-velocity fall. |
| 24 | `SpawnInAir?` | B | all | — | true×44, false×34 | Spawn at the AI_Spawn block's own Z instead of snapping to ground. [code] |
| 25 | `EnableBotCollisions?` | B | all | — | true×1, false×77 | Enable collisions between bots. |
| 26 | `CapsuleRandomDimensions?` | B | all | — | always false (78) | Randomize capsule dimensions. |
| 27 | `CapsuleRadiusMin` | F | all | — | 0.05..1.0; distinct 18; top: 1.0×48, 0.75×10, 0.64×3, 0.84×2, 0.9×2 | Capsule radius min (scale; 1.0 = UE default). |
| 28 | `CapsuleRadiusMax` | F | all | — | always 1.0; distinct 1; top: 1.0×78 | Capsule radius max (scale). |
| 29 | `CapsuleHeightMin` | F | all | — | 0.0..1.74; distinct 19; top: 1.0×48, 1.32×8, 1.34×3, 1.5×3, 1.6×2 | Capsule half-height min (scale); also the Z offset used when spawning on ground. [code] |
| 30 | `CapsuleHeightMax` | F | all | — | always 1.0; distinct 1; top: 1.0×78 | Capsule half-height max (scale). |
| 31 | `CapsuleHeadRadiusMin` | F | all | — | 0.05..1.14; distinct 5; top: 1.0×74, 0.05×1, 0.94×1, 1.1×1, 1.14×1 | Capsule head hit-sphere radius min (scale). |
| 32 | `CapsuleHeadRadiusMax` | F | all | — | always 1.0; distinct 1; top: 1.0×78 | Capsule head hit-sphere radius max (scale). |
| 33 | `CapsuleHeadVerticalOffset` | F | all | — | -50.0..0.0; distinct 5; top: -25.0×71, 0.0×4, -50.0×1, -45.0×1, -30.0×1 | Head hit-sphere vertical offset (uu). |
| 34 | `CapsuleHideHead?` | B | all | — | true×26, false×52 | Hide the head hit zone. |
| 35 | `SphereRandomRadius?` | B | all | — | always false (78) | Randomize sphere radius. |
| 36 | `SphereRadiusMin` | F | all | — | 0.17..2.0; distinct 21; top: 1.0×29, 0.8×6, 0.6×5, 0.45×4, 0.5×4 | Sphere radius min (scale). |
| 37 | `SphereRadiusMax` | F | all | — | always 1.0; distinct 1; top: 1.0×78 | Sphere radius max (scale). |
| 38 | `BoxRandomDimensions?` | B | all | — | always false (78) | Randomize box dimensions. |
| 39 | `BoxHeightMin` | F | all | — | 1.0..1.9; distinct 3; top: 1.0×73, 1.4×4, 1.9×1 | Box height min (scale). |
| 40 | `BoxHeightMax` | F | all | — | always 1.0; distinct 1; top: 1.0×78 | Box height max (scale). |
| 41 | `BoxLengthMin` | F | all | — | 1.0..1.9; distinct 3; top: 1.0×73, 1.4×4, 1.9×1 | Box length min (scale). |
| 42 | `BoxLengthMax` | F | all | — | always 1.0; distinct 1; top: 1.0×78 | Box length max (scale). |
| 43 | `BoxWidthMin` | F | all | — | 1.0..1.9; distinct 3; top: 1.0×73, 1.4×4, 1.9×1 | Box width min (scale). |
| 44 | `BoxWidthMax` | F | all | — | always 1.0; distinct 1; top: 1.0×78 | Box width max (scale). |
| 45 | `HumanRandomDimensions?` | B | all | — | always false (78) | Randomize humanoid dimensions. |
| 46 | `HumanBodyScaleMin` | F | all | — | always 1.0; distinct 1; top: 1.0×78 | Humanoid body scale min. |
| 47 | `HumanBodyScaleMax` | F | all | — | always 1.0; distinct 1; top: 1.0×78 | Humanoid body scale max. |
| 48 | `EnableBotMovement?` | B | all | — | true×57, false×21 | Enable bot movement. |
| 49 | `MovementProfilesCount` | F | all | — | 1.0..9.0; distinct 8; top: 1.0×50, 3.0×11, 2.0×6, 4.0×3, 8.0×3 | Number of active movement-profile slots (float-encoded integer). |
| 50 | `MovementProfilesType` | S | all | — | 2 distinct: `LEGACY`×53, `TDS`×25 | Movement profile system; string enum, observed `LEGACY`, `TDS`. [code] |
| 51 | `MovementProfile01` | S | all | — | 35 distinct: `FAST STRAFES 02`×12, `Tile`×7, `FAST STRAFES 01`×6, `MIXED STRAFES 01`×6, `CloseLongStrafesTDS`×5, `CloseFastStrafesTDS`×4, `STARSTRAFE`×3, +28 more | Movement-profile slot 1 name (string id into the profile tables). [code: weights used by spawner] |
| 52 | `MovementProfile02` | S | all | — | 28 distinct: `FAST STRAFES 02`×15, `AIR MIXED 2`×13, `CloseFastStrafesTDS`×9, `FAST STRAFES 01`×8, `MIXED STRAFES 02`×5, `Bouncer`×3, `HASTY CLICK SS`×2, +21 more | Movement-profile slot 2 name (string id into the profile tables). [code: weights used by spawner] |
| 53 | `MovementProfile03` | S | all | — | 28 distinct: `AIR MIXED 2`×15, `FAST STRAFES 02`×14, `CloseFastStrafesTDS`×9, `FAST STRAFES 01`×8, `MIXED STRAFES 03`×5, `Bouncer`×3, `GROUND DEMONIC (3)`×2, +21 more | Movement-profile slot 3 name (string id into the profile tables). [code: weights used by spawner] |
| 54 | `MovementProfile04` | S | all | — | 22 distinct: `AIR MIXED 2`×17, `FAST STRAFES 02`×14, `FAST STRAFES 01`×13, `CloseFastStrafesTDS`×10, `Bouncer`×3, `AIR MIXED`×2, `GROUND DEMONIC (4)`×2, +15 more | Movement-profile slot 4 name (string id into the profile tables). [code: weights used by spawner] |
| 55 | `MovementProfile05` | S | all | — | 22 distinct: `AIR MIXED 2`×17, `FAST STRAFES 02`×14, `FAST STRAFES 01`×13, `CloseFastStrafesTDS`×10, `Bouncer`×3, `AIR MIXED`×2, `DEMON STRAFE (5)`×2, +15 more | Movement-profile slot 5 name (string id into the profile tables). [code: weights used by spawner] |
| 56 | `MovementProfile06` | S | all | — | 21 distinct: `AIR MIXED 2`×17, `FAST STRAFES 02`×14, `FAST STRAFES 01`×13, `CloseFastStrafesTDS`×10, `Bouncer`×3, `'REACTIVE HELL'`×3, `AIR MIXED`×2, +14 more | Movement-profile slot 6 name (string id into the profile tables). [code: weights used by spawner] |
| 57 | `MovementProfile07` | S | all | — | 20 distinct: `AIR MIXED 2`×17, `FAST STRAFES 02`×14, `FAST STRAFES 01`×13, `CloseFastStrafesTDS`×10, `Bouncer`×3, `'REACTIVE HELL'`×3, `AIR MIXED`×2, +13 more | Movement-profile slot 7 name (string id into the profile tables). [code: weights used by spawner] |
| 58 | `MovementProfile08` | S | all | — | 20 distinct: `AIR MIXED 2`×17, `FAST STRAFES 02`×14, `FAST STRAFES 01`×13, `CloseFastStrafesTDS`×10, `Bouncer`×3, `'REACTIVE HELL'`×3, `AIR MIXED`×2, +13 more | Movement-profile slot 8 name (string id into the profile tables). [code: weights used by spawner] |
| 59 | `MovementProfile09` | S | all | — | 19 distinct: `AIR MIXED 2`×17, `FAST STRAFES 02`×14, `FAST STRAFES 01`×13, `CloseFastStrafesTDS`×10, `'REACTIVE HELL'`×5, `Bouncer`×3, `AIR MIXED`×2, +12 more | Movement-profile slot 9 name (string id into the profile tables). [code: weights used by spawner] |
| 60 | `MovementProfile10` | S | all | — | 19 distinct: `AIR MIXED 2`×17, `FAST STRAFES 02`×14, `FAST STRAFES 01`×13, `CloseFastStrafesTDS`×10, `'REACTIVE HELL'`×5, `Bouncer`×3, `AIR MIXED`×2, +12 more | Movement-profile slot 10 name (string id into the profile tables). [code: weights used by spawner] |
| 61 | `MovementProfileWeight01` | F | all | — | 0.5..24.0; distinct 9; top: 1.0×69, 24.0×2, 0.5×1, 0.7×1, 0.8×1 | Selection weight for movement-profile slot 1. [code: spawner weighted pick] |
| 62 | `MovementProfileWeight02` | F | all | — | 0.5..24.0; distinct 7; top: 1.0×71, 24.0×2, 0.5×1, 0.7×1, 1.1×1 | Selection weight for movement-profile slot 2. [code: spawner weighted pick] |
| 63 | `MovementProfileWeight03` | F | all | — | 0.7..16.0; distinct 6; top: 1.0×72, 16.0×2, 0.7×1, 0.75×1, 2.0×1 | Selection weight for movement-profile slot 3. [code: spawner weighted pick] |
| 64 | `MovementProfileWeight04` | F | all | — | 0.5..48.0; distinct 5; top: 1.0×72, 0.5×2, 16.0×2, 4.0×1, 48.0×1 | Selection weight for movement-profile slot 4. [code: spawner weighted pick] |
| 65 | `MovementProfileWeight05` | F | all | — | 1.0..4.0; distinct 3; top: 1.0×74, 2.5×2, 4.0×2 | Selection weight for movement-profile slot 5. [code: spawner weighted pick] |
| 66 | `MovementProfileWeight06` | F | all | — | 0.5..4.0; distinct 4; top: 1.0×74, 2.0×2, 0.5×1, 4.0×1 | Selection weight for movement-profile slot 6. [code: spawner weighted pick] |
| 67 | `MovementProfileWeight07` | F | all | — | 1.0..4.0; distinct 2; top: 1.0×76, 4.0×2 | Selection weight for movement-profile slot 7. [code: spawner weighted pick] |
| 68 | `MovementProfileWeight08` | F | all | — | 1.0..2.0; distinct 2; top: 1.0×76, 2.0×2 | Selection weight for movement-profile slot 8. [code: spawner weighted pick] |
| 69 | `MovementProfileWeight09` | F | all | — | 1.0..2.0; distinct 2; top: 1.0×77, 2.0×1 | Selection weight for movement-profile slot 9. [code: spawner weighted pick] |
| 70 | `MovementProfileWeight10` | F | all | — | always 1.0; distinct 1; top: 1.0×78 | Selection weight for movement-profile slot 10. [code: spawner weighted pick] |
| 101 | `SwapMovementProfiles?` | B | all | — | true×27, false×51 | Enable swapping between movement profiles. |
| 102 | `CycleMovementProfiles?` | B | 186,203,244,266,271,276,280 | — | true×1, false×40 | Cycle through profiles in order instead of picking randomly. |
| 103 | `SwapProfileTimeMin` | F | all | — | 0.1..60.0; distinct 9; top: 5.0×50, 0.1×11, 3.0×5, 1.0×4, 0.25×3 | Min time between profile swaps (s). |
| 104 | `SwapProfileTimeMax` | F | all | — | 0.1..60.0; distinct 11; top: 15.0×48, 0.1×10, 3.0×5, 1.0×3, 5.0×3 | Max time between profile swaps (s). |
| 105 | `FinishDodgeBeforeSwap?` | B | 244,266,271,276,280 | — | true×16, false×21 | Finish current dodge before swapping profile. |
| 106 | `ChooseOppositeDirectionOnSwapLR?` | B | 244,266,271,276,280 | — | true×5, false×32 | Invert left/right choice when swapping. |
| 107 | `ChooseOppositeDirectionOnSwapFB?` | B | 244,266,271,276,280 | — | true×1, false×36 | Invert forward/back choice when swapping. |
| 108 | `KeepDistanceFromPlayer?` | B | all | — | true×25, false×53 | Keep a distance band from the player. |
| 109 | `DistanceFromPlayerMin` | F | all | — | 200.0..2000.0; distinct 19; top: 400.0×49, 300.0×5, 750.0×4, 500.0×2, 600.0×2 | Min distance from player (uu). |
| 110 | `DistanceFromPlayerMax` | F | all | — | 350.0..2000.0; distinct 16; top: 600.0×51, 450.0×4, 900.0×4, 800.0×3, 1144.0×3 | Max distance from player (uu). |
| 111 | `LockRotationOnSpawn?` | B | all | — | true×23, false×55 | Keep spawn rotation fixed. |
| 112 | `RandomizeProfileOnSpawn?` | B | all | — | true×20, false×58 | Pick a random profile at spawn. |
| 113 | `CanShoot?` | B | all | — | always false (78) | Enable bot shooting. |
| 114 | `Weapon` | S | all | — | 12 distinct: `PISTOL`×31, `Human gun`×14, `1000 RPM    15 DAMAGE`×11, `LG`×5, `cooler taf`×4, `AIR SWIPES WEAPON`×4, `LG-2000`×3, +5 more | Weapon name/id used when shooting. |
| 115 | `AverageAccuracy` | F | all | — | always 35.0; distinct 1; top: 35.0×78 | Average shot accuracy (percent). |
| 116 | `AverageCritRate` | F | all | — | always 5.0; distinct 1; top: 5.0×78 | Average crit rate (percent). |
| 117 | `PredictPlayerLocation?` | B | all | — | always false (78) | Lead shots at predicted player position. |
| 118 | `ShootingAngleOffset` | F | all | — | always 0.0; distinct 1; top: 0.0×78 | Aiming angle offset. |
| 119 | `EnableHealthRegen?` | B | all | — | true×1, false×77 | Enable health regeneration. |
| 120 | `HealthRegenAmount` | F | all | — | 10.0..15.0; distinct 2; top: 10.0×77, 15.0×1 | Health restored per regen tick. |
| 121 | `HealthRegenInterval` | F | all | — | 0.05..0.5; distinct 2; top: 0.5×77, 0.05×1 | Regen tick interval (s). |
| 122 | `EnableMultipleJump?` | B | all | — | always false (78) | Enable multi-jump bursts. |
| 123 | `MultipleJumpNumberMin` | F | all | — | always 2.0; distinct 1; top: 2.0×78 | Min jumps per burst. |
| 124 | `MultipleJumpNumberMax` | F | all | — | 2.0..4.0; distinct 3; top: 3.0×75, 4.0×2, 2.0×1 | Max jumps per burst. |
| 125 | `MultipleJumpInterval` | F | all | — | 1.0..5.0; distinct 2; top: 1.0×76, 5.0×2 | Interval between jumps in a burst (s). |
| 126 | `MultipleJumpChance` | F | all | — | 0.2..1.0; distinct 2; top: 0.2×75, 1.0×3 | Chance to trigger a multi-jump. |
| 127 | `EnableBlink?` | B | all | — | true×5, false×73 | Enable blink (directional teleport). |
| 128 | `EnableBlinkWallDetection?` | B | 182,183,186,203,244,266,271,276,280 | — | true×4, false×60 | Check walls before blinking. |
| 129 | `OverrideActiveBlink?` | B | 203,244,266,271,276,280 | — | always false (39) | Use active blink parameter override. |
| 130 | `Override Movement Dir To Blink Dir?` | B | 266,271,276,280 | — | true×2, false×34 | Set movement direction to the blink direction. |
| 131 | `BlinkTowardsMovDir?` | B | 186,203,244,266,271,276,280 | — | true×4, false×37 | Blink along current movement direction. |
| 132 | `BlinkRandomizeInterval` | B | 203,244,266,271,276,280 | — | true×7, false×32 | Randomize blink interval. |
| 133 | `BlinkInterval` | F | all | — | 0.6..4.0; distinct 6; top: 3.0×67, 4.0×4, 0.6×2, 2.0×2, 2.5×2 | Time between blinks (s). |
| 134 | `BlinkIntervalMax` | F | 203,244,266,271,276,280 | 5.0 | 3.0..6.0; distinct 4; top: 5.0×32, 6.0×4, 3.0×2, 4.2×1 | Max blink interval (s) when randomized. |
| 135 | `BlinkChance` | F | all | — | 0.5..1.0; distinct 3; top: 0.5×66, 1.0×11, 0.8×1 | Chance to blink each interval. |
| 136 | `BlinkLeftWeight` | F | all | — | 0.0..1.0; distinct 2; top: 1.0×76, 0.0×2 | Blink direction weight: left. |
| 137 | `BlinkLeftForwardWeight` | F | all | — | 0.0..1.0; distinct 4; top: 0.2×70, 0.0×5, 0.5×2, 1.0×1 | Blink direction weight: left-forward. |
| 138 | `BlinkLeftBackWeight` | F | all | — | 0.0..0.5; distinct 3; top: 0.2×69, 0.0×7, 0.5×2 | Blink direction weight: left-back. |
| 139 | `BlinkRightWeight` | F | all | — | 0.0..1.0; distinct 2; top: 1.0×76, 0.0×2 | Blink direction weight: right. |
| 140 | `BlinkRightForwardWeight` | F | all | — | 0.0..1.0; distinct 4; top: 0.2×70, 0.0×5, 0.5×2, 1.0×1 | Blink direction weight: right-forward. |
| 141 | `BlinkRightBackWeight` | F | all | — | 0.0..0.5; distinct 3; top: 0.2×69, 0.0×7, 0.5×2 | Blink direction weight: right-back. |
| 142 | `BlinkForwardWeight` | F | all | — | 0.0..1.0; distinct 2; top: 0.0×77, 1.0×1 | Blink direction weight: forward. |
| 143 | `BlinkBackWeight` | F | all | — | 0.0..1.0; distinct 2; top: 0.0×77, 1.0×1 | Blink direction weight: back. |
| 144 | `BlinkDistanceMin` | F | all | — | 200.0..600.0; distinct 7; top: 450.0×66, 200.0×4, 350.0×2, 400.0×2, 600.0×2 | Blink distance min (uu). |
| 145 | `BlinkDistanceMax` | F | all | — | 250.0..600.0; distinct 6; top: 450.0×68, 400.0×3, 250.0×2, 300.0×2, 600.0×2 | Blink distance max (uu). |
| 146 | `BlinkOnHit?` | B | all | — | always false (78) | Blink when hit. |
| 147 | `EnableLeap?` | B | all | — | always false (78) | Enable leap (directional dash). |
| 148 | `EnableLeapWallDetection?` | B | 182,183,186,203,244,266,271,276,280 | — | true×5, false×59 | Check walls before leaping. |
| 149 | `LeapRandomizeInterval` | B | 203,244,266,271,276,280 | — | true×2, false×37 | Randomize leap interval. |
| 150 | `LeapInterval` | F | all | — | 1.0..3.0; distinct 3; top: 3.0×75, 1.0×2, 1.1×1 | Time between leaps (s). |
| 151 | `LeapIntervalMax` | F | 203,244,266,271,276,280 | 5.0 | 2.0..5.0; distinct 2; top: 5.0×37, 2.0×2 | Max leap interval (s) when randomized. |
| 152 | `LeapChance` | F | all | — | 0.5..1.0; distinct 2; top: 0.5×77, 1.0×1 | Chance to leap each interval. |
| 153 | `LeapTowardsMovDir?` | B | 186,203,244,266,271,276,280 | — | true×2, false×39 | Leap along current movement direction. |
| 154 | `LeapLeftWeight` | F | all | — | always 1.0; distinct 1; top: 1.0×78 | Leap direction weight: left. |
| 155 | `LeapLeftForwardWeight` | F | all | — | always 0.2; distinct 1; top: 0.2×78 | Leap direction weight: left-forward. |
| 156 | `LeapLeftBackWeight` | F | all | — | always 0.2; distinct 1; top: 0.2×78 | Leap direction weight: left-back. |
| 157 | `LeapRightWeight` | F | all | — | always 1.0; distinct 1; top: 1.0×78 | Leap direction weight: right. |
| 158 | `LeapRightForwardWeight` | F | all | — | always 0.2; distinct 1; top: 0.2×78 | Leap direction weight: right-forward. |
| 159 | `LeapRightBackWeight` | F | all | — | always 0.2; distinct 1; top: 0.2×78 | Leap direction weight: right-back. |
| 160 | `LeapForwardWeight` | F | all | — | always 0.0; distinct 1; top: 0.0×78 | Leap direction weight: forward. |
| 161 | `LeapBackWeight` | F | all | — | always 0.0; distinct 1; top: 0.0×78 | Leap direction weight: back. |
| 162 | `LeapDistanceMin` | F | all | — | 200.0..450.0; distinct 2; top: 450.0×75, 200.0×3 | Leap distance min (uu). |
| 163 | `LeapDistanceMax` | F | all | — | 200.0..450.0; distinct 3; top: 450.0×75, 200.0×2, 420.0×1 | Leap distance max (uu). |
| 164 | `Leap Z Boost Min` | F | all | — | 200.0..450.0; distinct 3; top: 450.0×60, 200.0×17, 210.0×1 | Leap upward Z impulse min (uu/s). |
| 165 | `Leap Z Boost Max` | F | all | — | 200.0..450.0; distinct 3; top: 450.0×60, 200.0×17, 420.0×1 | Leap upward Z impulse max (uu/s). |
| 166 | `LeapOnHit?` | B | all | — | always false (78) | Leap when hit. |
| 167 | `EnableEvents?` | B | all | — | true×28, false×50 | Enable the timed event system. |
| 168 | `EventsCount` | F | all | — | 1.0..4.0; distinct 3; top: 1.0×68, 2.0×9, 4.0×1 | Number of active event slots (float-encoded integer). |
| 169 | `EventTrigger_1` | S | all | — | 6 distinct: `TIMER`×65, `ON DESPAWN`×6, `ON BLINK`×4, `ON DIRECTION CHANGED (L/R)`×1, `ON SPAWN`×1, `ON HIT`×1 | Event slot 1 trigger (string enum; see observed values). |
| 170 | `EventTrigger_2` | S | all | — | 4 distinct: `TIMER`×69, `ON HIT`×5, `ON DIRECTION CHANGED (L/R)`×3, `ON JUMP`×1 | Event slot 2 trigger (string enum; see observed values). |
| 171 | `EventTrigger_3` | S | all | — | 2 distinct: `TIMER`×77, `ON SPAWN`×1 | Event slot 3 trigger (string enum; see observed values). |
| 172 | `EventTrigger_4` | S | all | — | 1 distinct: `TIMER`×78 | Event slot 4 trigger (string enum; see observed values). |
| 173 | `EventTrigger_5` | S | all | — | 2 distinct: `TIMER`×77, `ON SPAWN`×1 | Event slot 5 trigger (string enum; see observed values). |
| 174 | `EventTriggered_1` | S | all | — | 9 distinct: `FLY UP/DOWN`×49, `JUMP (IN AIR)`×8, `END MATCH`×6, `FREEZE`×5, `SPEED UP/DOWN`×4, `SWITCH DIRECTION (F/B)`×2, `TIME PENALTY`×2, `JUMP`×1, `POINTS BONUS`×1 | Event slot 1 effect (string enum; see observed values). |
| 175 | `EventTriggered_2` | S | all | — | 7 distinct: `FLY UP/DOWN`×61, `SPEED UP/DOWN`×8, `JUMP (IN AIR)`×3, `FREEZE`×2, `TIME PENALTY`×2, `SWITCH DIRECTION (F/B)`×1, `POINTS PENALTY`×1 | Event slot 2 effect (string enum; see observed values). |
| 176 | `EventTriggered_3` | S | all | — | 2 distinct: `FLY UP/DOWN`×77, `SPEED UP/DOWN`×1 | Event slot 3 effect (string enum; see observed values). |
| 177 | `EventTriggered_4` | S | all | — | 2 distinct: `FLY UP/DOWN`×77, `SPEED UP/DOWN`×1 | Event slot 4 effect (string enum; see observed values). |
| 178 | `EventTriggered_5` | S | all | — | 2 distinct: `FLY UP/DOWN`×77, `JUMP (IN AIR)`×1 | Event slot 5 effect (string enum; see observed values). |
| 179 | `EventInterval_1` | F | all | — | 0.01..2.99; distinct 12; top: 2.0×46, 0.5×6, 0.2×5, 0.7×5, 0.01×4 | Event slot 1 interval (s). |
| 180 | `EventInterval_2` | F | all | — | 0.02..3.0; distinct 7; top: 2.0×67, 0.2×4, 2.59×2, 3.0×2, 0.02×1 | Event slot 2 interval (s). |
| 181 | `EventInterval_3` | F | all | — | 1.6..2.0; distinct 2; top: 2.0×77, 1.6×1 | Event slot 3 interval (s). |
| 182 | `EventInterval_4` | F | all | — | 0.8..2.0; distinct 2; top: 2.0×77, 0.8×1 | Event slot 4 interval (s). |
| 183 | `EventInterval_5` | F | all | — | 2.0..3.0; distinct 2; top: 2.0×77, 3.0×1 | Event slot 5 interval (s). |
| 184 | `EventIntervalMax_1` | F | 203,244,266,271,276,280 | 4.0 | 0.4..4.0; distinct 6; top: 4.0×31, 1.0×2, 1.5×2, 2.0×2, 0.4×1 | Event slot 1 max interval (s) when randomized. |
| 185 | `EventIntervalMax_2` | F | 203,244,266,271,276,280 | 4.0 | 4.0..7.0; distinct 2; top: 4.0×37, 7.0×2 | Event slot 2 max interval (s) when randomized. |
| 186 | `EventIntervalMax_3` | F | 203,244,266,271,276,280 | 4.0 | always 4.0; distinct 1; top: 4.0×39 | Event slot 3 max interval (s) when randomized. |
| 187 | `EventIntervalMax_4` | F | 203,244,266,271,276,280 | 4.0 | always 4.0; distinct 1; top: 4.0×39 | Event slot 4 max interval (s) when randomized. |
| 188 | `EventIntervalMax_5` | F | 203,244,266,271,276,280 | 4.0 | always 4.0; distinct 1; top: 4.0×39 | Event slot 5 max interval (s) when randomized. |
| 189 | `EventRandomizeInterval_1?` | B | 203,244,266,271,276,280 | — | true×5, false×34 | Event slot 1: randomize interval in [EventInterval_1, EventIntervalMax_1]. |
| 190 | `EventRandomizeInterval_2?` | B | 203,244,266,271,276,280 | — | true×2, false×37 | Event slot 2: randomize interval in [EventInterval_2, EventIntervalMax_2]. |
| 191 | `EventRandomizeInterval_3?` | B | 203,244,266,271,276,280 | — | always false (39) | Event slot 3: randomize interval in [EventInterval_3, EventIntervalMax_3]. |
| 192 | `EventRandomizeInterval_4?` | B | 203,244,266,271,276,280 | — | always false (39) | Event slot 4: randomize interval in [EventInterval_4, EventIntervalMax_4]. |
| 193 | `EventRandomizeInterval_5?` | B | 203,244,266,271,276,280 | — | always false (39) | Event slot 5: randomize interval in [EventInterval_5, EventIntervalMax_5]. |
| 194 | `EventChance_1` | F | all | — | 0.2..1.0; distinct 6; top: 0.5×39, 1.0×30, 0.7×3, 0.8×3, 0.2×2 | Event slot 1 trigger probability. |
| 195 | `EventChance_2` | F | all | — | 0.2..1.0; distinct 3; top: 0.5×63, 1.0×13, 0.2×2 | Event slot 2 trigger probability. |
| 196 | `EventChance_3` | F | all | — | 0.5..1.0; distinct 2; top: 0.5×76, 1.0×2 | Event slot 3 trigger probability. |
| 197 | `EventChance_4` | F | all | — | 0.5..1.0; distinct 2; top: 0.5×77, 1.0×1 | Event slot 4 trigger probability. |
| 198 | `EventChance_5` | F | all | — | 0.5..1.0; distinct 2; top: 0.5×77, 1.0×1 | Event slot 5 trigger probability. |
| 199 | `EventIsRandomized_1?` | B | all | — | true×71, false×7 | Event slot 1: randomize power between EventPowerMin_1 and EventPowerMax_1. |
| 200 | `EventIsRandomized_2?` | B | all | — | true×72, false×6 | Event slot 2: randomize power between EventPowerMin_2 and EventPowerMax_2. |
| 201 | `EventIsRandomized_3?` | B | all | — | always true (78) | Event slot 3: randomize power between EventPowerMin_3 and EventPowerMax_3. |
| 202 | `EventIsRandomized_4?` | B | all | — | true×77, false×1 | Event slot 4: randomize power between EventPowerMin_4 and EventPowerMax_4. |
| 203 | `EventIsRandomized_5?` | B | all | — | always true (78) | Event slot 5: randomize power between EventPowerMin_5 and EventPowerMax_5. |
| 204 | `EventPowerMin_1` | F | all | — | -2000.0..800.0; distinct 17; top: 1.0×45, -500.0×6, -200.0×4, -400.0×3, -250.0×3 | Event slot 1 min power. |
| 205 | `EventPowerMin_2` | F | all | — | -50.0..320.0; distinct 9; top: 1.0×67, 0.1×2, 2.0×2, 320.0×2, -50.0×1 | Event slot 2 min power. |
| 206 | `EventPowerMin_3` | F | all | — | -2000.0..1.2; distinct 3; top: 1.0×76, -2000.0×1, 1.2×1 | Event slot 3 min power. |
| 207 | `EventPowerMin_4` | F | all | — | always 1.0; distinct 1; top: 1.0×78 | Event slot 4 min power. |
| 208 | `EventPowerMin_5` | F | all | — | -250.0..1.0; distinct 2; top: 1.0×77, -250.0×1 | Event slot 5 min power. |
| 209 | `EventPowerMax_1` | F | all | — | 0.1..2000.0; distinct 15; top: 2.0×48, 500.0×6, 200.0×4, 250.0×4, 400.0×3 | Event slot 1 max power. |
| 210 | `EventPowerMax_2` | F | all | — | -250.0..2.75; distinct 9; top: 2.0×67, 1.0×3, 0.2×2, -250.0×1, 1.2×1 | Event slot 2 max power. |
| 211 | `EventPowerMax_3` | F | all | — | 1.6..2000.0; distinct 3; top: 2.0×76, 1.6×1, 2000.0×1 | Event slot 3 max power. |
| 212 | `EventPowerMax_4` | F | all | — | 1.44..2.0; distinct 2; top: 2.0×77, 1.44×1 | Event slot 4 max power. |
| 213 | `EventPowerMax_5` | F | all | — | 2.0..250.0; distinct 2; top: 2.0×77, 250.0×1 | Event slot 5 max power. |
| 214 | `ForceFullMovement?` | B | all | — | true×62, false×16 | Force full movement during events. |
| 215 | `MinimumDistanceThreshold` | F | all | — | 5.0..500.0; distinct 6; top: 200.0×69, 100.0×3, 5.0×2, 150.0×2, 250.0×1 | Min distance threshold for fly/event triggers (uu). |
| 216 | `FlyMovementSpeed` | F | all | — | 50.0..500.0; distinct 8; top: 500.0×58, 250.0×5, 100.0×4, 200.0×4, 50.0×3 | Fly movement speed (uu/s). |
| 217 | `FlyInterpType` | S | all | — | 3 distinct: `SMOOTH 2`×68, `LINEAR`×8, `SMOOTH 1`×2 | Fly speed interpolation type (string enum: `SMOOTH 1`, `SMOOTH 2`, `LINEAR`). |
| 218 | `OverrideCrouchHeightM?` | B | all | — | always false (78) | Override crouch height multiplier. |
| 219 | `OverrideCrouchSpeedM?` | B | all | — | always false (78) | Override crouch speed multiplier. |
| 220 | `OverrideCrouchHeight` | F | all | — | always 0.6; distinct 1; top: 0.6×78 | Crouch height multiplier. |
| 221 | `OverrideCrouchSpeed` | F | all | — | always 0.5; distinct 1; top: 0.5×78 | Crouch speed multiplier. |
| 222 | `BlinkAngleMin` | F | all | — | 0.0..1.0; distinct 2; top: 1.0×53, 0.0×25 | Blink direction cone min angle. |
| 223 | `BlinkAngleMax` | F | all | — | always 0.0; distinct 1; top: 0.0×78 | Blink direction cone max angle. |
| 224 | `BlinkDuration` | F | all | — | 0.05..0.4; distinct 6; top: 0.05×66, 0.2×3, 0.4×3, 0.15×2, 0.25×2 | Blink interpolation duration (s). |
| 225 | `ForwardAngleMultiplier` | F | all | — | 0.0..2.0; distinct 11; top: 1.0×37, 0.2×13, 0.0×9, 0.8×5, 0.25×4 | Forward angle weight multiplier. |
| 226 | `BackAngleMultiplier` | F | 271,276,280 | 1.0 | 0.0..1.0; distinct 7; top: 1.0×15, 0.0×7, 0.6×2, 0.1×1, 0.4×1 | Back angle weight multiplier. |
| 227 | `ForceMaxAirAcceleration?` | B | all | — | true×20, false×58 | Force max air acceleration. |
| 228 | `DisableWallDetection?` | B | all | — | always false (78) | Disable wall detection. |
| 229 | `EnableSizeShifting?` | B | 180,182,183,186,203,244,266,271,276,280 | — | always false (71) | Enable size-shifting sequence. |
| 230 | `SizeShiftingType` | S | 244,266,271,276,280 | `SEQUENCE` | 1 distinct: `SEQUENCE`×37 | Size shifting mode (string enum; observed `SEQUENCE`). |
| 231 | `InitialSizeMultiplier` | F | 180,182,183,186,203,244,266,271,276,280 | — | 0.0..1.0; distinct 2; top: 0.0×42, 1.0×29 | Size multiplier at start of sequence. |
| 232 | `MidSizeMultiplier` | F | 180,182,183,186,203,244,266,271,276,280 | — | 0.0..2.0; distinct 2; top: 0.0×42, 2.0×29 | Size multiplier at midpoint of sequence. |
| 233 | `EndSizeMultiplier` | F | 180,182,183,186,203,244,266,271,276,280 | — | 0.0..1.0; distinct 2; top: 0.0×42, 1.0×29 | Size multiplier at end of sequence. |
| 234 | `InitialSizeDuration` | F | 180,182,183,186,203,244,266,271,276,280 | — | 0.0..0.5; distinct 2; top: 0.0×42, 0.5×29 | Duration of initial size phase (s). |
| 235 | `MidSizeDuration` | F | 180,182,183,186,203,244,266,271,276,280 | — | 0.0..2.0; distinct 2; top: 0.0×42, 2.0×29 | Duration of mid size phase (s). |
| 236 | `EndSizeDuration` | F | 180,182,183,186,203,244,266,271,276,280 | — | 0.0..1.0; distinct 2; top: 0.0×42, 1.0×29 | Duration of end size phase (s). |
| 237 | `SizeShiftEndTrigger` | S | 180,182,183,186,203,244,266,271,276,280 | — | 2 distinct: `LOOP`×37, `NONE`×34 | What happens at sequence end (string enum: `LOOP`, `NONE`). |
| 238 | `SizeShiftEndDamage` | F | 180,182,183,186,203,244,266,271,276,280 | — | 0.0..50.0; distinct 2; top: 0.0×42, 50.0×29 | End-of-size-shift damage threshold. |
| 239 | `FlyEaseBlendExp` | F | 203,244,266,271,276,280 | 2.0 | always 2.0; distinct 1; top: 2.0×39 | Easing exponent for fly interpolation. |
| 240 | `FlyIndipendedSpeed?` | B | 183,186,203,244,266,271,276,280 | — | always false (60) | Use independent fly speed. |
| 242 | `BlinkForwardAngleMultiplier` | F | 271,276,280 | 1.0 | always 1.0; distinct 1; top: 1.0×28 | Forward angle weight multiplier for blink. |
| 243 | `BlinkBackAngleMultiplier` | F | 271,276,280 | 1.0 | 0.2..1.0; distinct 2; top: 1.0×26, 0.2×2 | Back angle weight multiplier for blink. |
| 244 | `BlinkInterpolationType` | S | 203,244,266,271,276,280 | `EASE OUT` | 3 distinct: `EASE OUT`×33, `LINEAR`×5, `EASE IN OUT`×1 | Blink interpolation type (string enum: `EASE OUT`, `EASE IN OUT`, `LINEAR`). |
| 245 | `FlyIgnoreWallDetection` | B | 244,266,271,276,280 | — | always false (37) | Fly ignores wall detection. |
| 246 | `FlyAvoidRepeatingDodgeDirections` | B | 244,266,271,276,280 | — | true×3, false×34 | Avoid repeating the previous fly dodge direction. |
| 247 | `FlyForcedUD?` | B | 244,266,271,276,280 | true | always true (37) | Force up/down fly directions. |
| 248 | `FlyUpMinTime` | F | 244,266,271,276,280 | 0.75 | 0.5..2.7; distinct 6; top: 0.75×32, 0.5×1, 0.54×1, 0.64×1, 1.0×1 | Min fly-up phase time (s). |
| 249 | `FlyUpMaxTime` | F | 244,266,271,276,280 | 1.0 | 0.96..3.6; distinct 6; top: 1.0×32, 0.96×1, 1.28×1, 1.5×1, 2.0×1 | Max fly-up phase time (s). |
| 250 | `FlyDownMinTime` | F | 244,266,271,276,280 | 0.75 | 0.5..2.7; distinct 6; top: 0.75×32, 0.5×1, 0.54×1, 0.64×1, 1.0×1 | Min fly-down phase time (s). |
| 251 | `FlyDownMaxTime` | F | 244,266,271,276,280 | 1.0 | 0.96..3.6; distinct 6; top: 1.0×32, 0.96×1, 1.28×1, 1.5×1, 2.0×1 | Max fly-down phase time (s). |
| 252 | `FlyUpWeight` | F | 244,266,271,276,280 | 1.0 | always 1.0; distinct 1; top: 1.0×37 | Fly-up direction weight. |
| 253 | `FlyDownWeight` | F | 244,266,271,276,280 | 1.0 | always 1.0; distinct 1; top: 1.0×37 | Fly-down direction weight. |
| 254 | `FlyUpSpeedRandomize?` | B | 244,266,271,276,280 | — | true×1, false×36 | Randomize fly-up speed. |
| 255 | `FlyUpSpeedRandomizeBehaviour` | S | 276,280 | `ON SWAP` | 2 distinct: `ON SWAP`×26, `ON TIMER`×1 | When fly-up speed re-randomizes (string enum: `ON SWAP`, `ON TIMER`). |
| 256 | `FlyUpSpeed` | F | 244,266,271,276,280 | 500.0 | 40.0..500.0; distinct 5; top: 500.0×32, 200.0×2, 40.0×1, 150.0×1, 400.0×1 | Fly-up speed (uu/s). |
| 257 | `FlyUpMaxSpeed` | F | 244,266,271,276,280 | 750.0 | 240.0..750.0; distinct 2; top: 750.0×36, 240.0×1 | Fly-up max speed (uu/s). |
| 258 | `FlyDownSpeedRandomize?` | B | 244,266,271,276,280 | — | true×1, false×36 | Randomize fly-down speed. |
| 259 | `FlyDownSpeedRandomizeBehaviour` | S | 276,280 | `ON SWAP` | 2 distinct: `ON SWAP`×26, `ON TIMER`×1 | When fly-down speed re-randomizes (`ON SWAP`, `ON TIMER`). |
| 260 | `FlyDownSpeed` | F | 244,266,271,276,280 | 500.0 | 40.0..500.0; distinct 5; top: 500.0×32, 200.0×2, 40.0×1, 150.0×1, 400.0×1 | Fly-down speed (uu/s). |
| 261 | `FlyDownMaxSpeed` | F | 244,266,271,276,280 | 750.0 | 240.0..750.0; distinct 2; top: 750.0×36, 240.0×1 | Fly-down max speed (uu/s). |
| 262 | `FlyUpAcceleration` | F | 244,266,271,276,280 | 4096.0 | 1024.0..8000.0; distinct 5; top: 4096.0×33, 1024.0×1, 2048.0×1, 2300.0×1, 8000.0×1 | Fly-up acceleration (uu/s²). |
| 263 | `FlyDownAcceleration` | F | 244,266,271,276,280 | 4096.0 | 1024.0..8000.0; distinct 5; top: 4096.0×33, 1024.0×1, 2048.0×1, 2300.0×1, 8000.0×1 | Fly-down acceleration (uu/s²). |
| 264 | `FlyUpDeceleration` | F | 244,266,271,276,280 | 2048.0 | 2048.0..8000.0; distinct 3; top: 2048.0×35, 2200.0×1, 8000.0×1 | Fly-up deceleration (uu/s²). |
| 265 | `FlyDownDeceleration` | F | 244,266,271,276,280 | 2048.0 | 2048.0..8000.0; distinct 3; top: 2048.0×35, 2200.0×1, 8000.0×1 | Fly-down deceleration (uu/s²). |
| 266 | `FlyPauseSwap` | B | 244,266,271,276,280 | — | always false (37) | Pause between up and down (C-028). |
| 267 | `FlyPauseTimeMin` | F | 244,266,271,276,280 | 0.25 | always 0.25; distinct 1; top: 0.25×37 | Min fly pause time (s). |
| 268 | `FlyPauseTimeMax` | F | 244,266,271,276,280 | 0.5 | always 0.5; distinct 1; top: 0.5×37 | Max fly pause time (s). |
| 269 | `FlyNormalizeMovementSpeed` | B | 276,280 | — | true×1, false×26 | Normalize movement speed during fly. |
| 270 | `Fly System` | S | 244,266,271,276,280 | `V1` | 4 distinct: `V1`×16, `DISABLED`×16, `JETPACK`×3, `V2 (LMP)`×2 | Fly system mode (string enum: `V1`, `V2 (LMP)`, `JETPACK`, `DISABLED`). |
| 271 | `WallDetectionForwardRange` | F | 244,266,271,276,280 | 300.0 | always 300.0; distinct 1; top: 300.0×37 | Forward wall detection range (uu). |
| 272 | `WallDetectionBackRange` | F | 244,266,271,276,280 | 300.0 | always 300.0; distinct 1; top: 300.0×37 | Back wall detection range (uu). |
| 273 | `WallDetectionRightRange` | F | 244,266,271,276,280 | 300.0 | always 300.0; distinct 1; top: 300.0×37 | Right wall detection range (uu). |
| 274 | `WallDetectionLeftRange` | F | 244,266,271,276,280 | 300.0 | always 300.0; distinct 1; top: 300.0×37 | Left wall detection range (uu). |
| 275 | `WallDetectionUpRange` | F | 244,266,271,276,280 | 50.0 | always 50.0; distinct 1; top: 50.0×37 | Up wall detection range (uu). |
| 276 | `WallDetectionDownRange` | F | 244,266,271,276,280 | 50.0 | always 50.0; distinct 1; top: 50.0×37 | Down wall detection range (uu). |
| 277 | `SizeMultiplierAt0Health` | F | 244,266,271,276,280 | 0.25 | always 0.25; distinct 1; top: 0.25×37 | Size multiplier at zero health. |
| 278 | `SizeInterpolationSpeed(HB)` | F | 244,266,271,276,280 | 15.0 | always 15.0; distinct 1; top: 15.0×37 | Size/health-bar interpolation speed. |
| 279 | `UseFlatBaseForFloorsChecks?` | B | 244,266,271,276,280 | — | always false (37) | Use flat base for floor checks. |
| 280 | `BlockWallDetectionFromOtherBots?` | B | 244,266,271,276,280 | — | always false (37) | Other bots block wall-detection rays. |
| 281 | `KillScoreMultiplier` | F | 244,266,271,276,280 | 1.0 | always 1.0; distinct 1; top: 1.0×37 | Score multiplier when this bot is killed. [code] |
| 282 | `BodyHitScoreMultiplier` | F | 244,266,271,276,280 | 1.0 | 0.0..1.0; distinct 2; top: 1.0×35, 0.0×2 | Score multiplier for body hits. [code] |
| 283 | `HeadshotScoreMultiplier` | F | 244,266,271,276,280 | 1.0 | 0.5..1.0; distinct 2; top: 1.0×35, 0.5×2 | Score multiplier for headshots. [code] |
| 284 | `EnableMovement/FlyDodgeCooldown` | B | 266,271,276,280 | — | true×2, false×34 | Postpone a change of direction shortly after one on another axis. Never a pause (C-028). |
| 285 | `Movement/FlyDodgeCooldownMin` | F | 266,271,276,280 | — | 0.0..0.36; distinct 4; top: 0.0×32, 0.36×2, 0.1×1, 0.16×1 | Min dodge cooldown (s). |
| 286 | `Movement/FlyDodgeCooldownMax` | F | 266,271,276,280 | 0.25 | 0.1..0.36; distinct 4; top: 0.25×32, 0.36×2, 0.1×1, 0.16×1 | Max dodge cooldown (s). |
| 287 | `TimeScale` | F | 266,271,276,280 | 1.0 | 0.5..1.0; distinct 2; top: 1.0×34, 0.5×2 | Bot-local time scale. |
| 288 | `JetpackRandomizeActivationInterval` | B | 266,271,276,280 | — | true×5, false×31 | Randomize jetpack activation interval. |
| 289 | `JetpackActivationIntervalMin` | F | 266,271,276,280 | 1.0 | 0.12..3.0; distinct 4; top: 1.0×32, 3.0×2, 0.12×1, 0.25×1 | Jetpack activation interval min (s). |
| 290 | `JetpackActivationIntervalMax` | F | 266,271,276,280 | 2.0 | 0.6..7.0; distinct 5; top: 2.0×31, 7.0×2, 0.6×1, 0.75×1, 1.5×1 | Jetpack activation interval max (s). |
| 291 | `JetpackActivationChance` | F | 266,271,276,280 | 1.0 | 0.6..1.0; distinct 3; top: 1.0×34, 0.6×1, 0.67×1 | Jetpack activation probability. |
| 292 | `JetpackRandomizeForce` | B | 266,271,276,280 | — | always false (36) | Randomize jetpack force. |
| 293 | `JetpackForceMin` | F | 266,271,276,280 | 4000.0 | 1500.0..4000.0; distinct 4; top: 4000.0×31, 1600.0×3, 1500.0×1, 2200.0×1 | Jetpack force min. |
| 294 | `JetpackForceMax` | F | 266,271,276,280 | 5000.0 | always 5000.0; distinct 1; top: 5000.0×36 | Jetpack force max. |
| 295 | `JetpackTimeToFullForce` | F | 266,271,276,280 | 0.25 | 0.0..0.25; distinct 2; top: 0.25×31, 0.0×5 | Ramp time to full jetpack force (s). |
| 296 | `JetpackForceDurationMin` | F | 266,271,276,280 | 0.8 | 0.24..1.0; distinct 5; top: 0.8×31, 0.25×2, 0.24×1, 0.4×1, 1.0×1 | Jetpack force duration min (s). |
| 297 | `JetpackForceDurationMax` | F | 266,271,276,280 | 1.2 | 0.75..1.5; distinct 4; top: 1.2×32, 0.75×2, 0.8×1, 1.5×1 | Jetpack force duration max (s). |
| 298 | `JetpackDeactivationChance` | F | 271,276,280 | 1.0 | 0.6..1.0; distinct 3; top: 1.0×26, 0.6×1, 0.666×1 | Jetpack deactivation probability. |
| 299 | `JetpackMinCeilingClearance` | F | 266,271,276,280 | — | 0.0..200.0; distinct 5; top: 0.0×31, 200.0×2, 10.0×1, 25.0×1, 50.0×1 | Min ceiling clearance for jetpack (uu). |
| 300 | `JetpackFallingBrakingSpeedSpin` | F | 266,271,276,280 | — | 0.0..8.0; distinct 3; top: 0.0×34, 2.0×1, 8.0×1 | Jetpack falling braking / spin speed. |
| 301 | `JetpackForceActivateWhenGrounded` | B | 266,271,276,280 | — | always false (36) | Force jetpack activation while grounded. |
| 302 | `JetpackMaxSpeed` | F | 266,271,276,280 | 500.0 | 90.0..500.0; distinct 4; top: 500.0×31, 200.0×3, 90.0×1, 150.0×1 | Jetpack max speed (uu/s). |
| 303 | `JetpackMinFloorClearance` | F | 271,276,280 | — | 0.0..50.0; distinct 3; top: 0.0×26, 25.0×1, 50.0×1 | Min floor clearance for jetpack (uu). |
| 304 | `FlySpeedScaledAccelerationDeceleration` | B | 276,280 | — | true×1, false×26 | The accelerations and decelerations of flights count as they are. Without it, they are multiplied by speed / 500 (C-028). |
| 305 | `EnableJoinDirectionsBelowCooldown` | B | 276,280 | — | true×1, false×26 | Join directions below cooldown. |
| 306 | `JetpackJumpBeforeActivation` | B | 280 | — | always false (10) | Jump before jetpack activates. |
| 307 | `JetpackActivationDelayAfterJumpMin` | F | 280 | 0.1 | always 0.1; distinct 1; top: 0.1×10 | Min delay from jump to jetpack activation (s). |
| 308 | `JetpackActivationDelayAfterJumpMax` | F | 280 | 0.2 | always 0.2; distinct 1; top: 0.2×10 | Max delay from jump to jetpack activation (s). |
| 309 | `JetpackAllowJumpInAir` | B | 280 | true | always true (10) | Allow jumping in air with jetpack. |
| 323 | `GameVersion` | F | all | — | files: 1.0×37, 1.1×2, 1.3×2, 1.5×9, 1.7×1, 1.8×27 | Format/game version marker (f32; observed 1.0, 1.1, 1.3, 1.5, 1.7, 1.8). |

Class fields never serialized by any installed `.bot` (44). Their indices show where they sit in
the canonical 324-name order; values in `CDO default` come from the Bot_C CDO dump and apply if the
field is ever serialized.

| # | field | type | present | CDO default | corpus stats | meaning |
|---|---|---|---|---|---|---|
| 71 | `MovementProfile01OverrideSwapTime` | B | — | — | never serialized in corpus | Slot 1: override global profile swap time. |
| 72 | `MovementProfile01SwapTimeMin` | F | — | 1.0 | never serialized in corpus | Slot 1: min swap time (s) when overriding. |
| 73 | `MovementProfile01SwapTimeMax` | F | — | 5.0 | never serialized in corpus | Slot 1: max swap time (s) when overriding. |
| 74 | `MovementProfile02OverrideSwapTime` | B | — | — | never serialized in corpus | Slot 2: override global profile swap time. |
| 75 | `MovementProfile02SwapTimeMin` | F | — | 1.0 | never serialized in corpus | Slot 2: min swap time (s) when overriding. |
| 76 | `MovementProfile02SwapTimeMax` | F | — | 5.0 | never serialized in corpus | Slot 2: max swap time (s) when overriding. |
| 77 | `MovementProfile03OverrideSwapTime` | B | — | — | never serialized in corpus | Slot 3: override global profile swap time. |
| 78 | `MovementProfile03SwapTimeMin` | F | — | 1.0 | never serialized in corpus | Slot 3: min swap time (s) when overriding. |
| 79 | `MovementProfile03SwapTimeMax` | F | — | 5.0 | never serialized in corpus | Slot 3: max swap time (s) when overriding. |
| 80 | `MovementProfile04OverrideSwapTime` | B | — | — | never serialized in corpus | Slot 4: override global profile swap time. |
| 81 | `MovementProfile04SwapTimeMin` | F | — | 1.0 | never serialized in corpus | Slot 4: min swap time (s) when overriding. |
| 82 | `MovementProfile04SwapTimeMax` | F | — | 5.0 | never serialized in corpus | Slot 4: max swap time (s) when overriding. |
| 83 | `MovementProfile05OverrideSwapTime` | B | — | — | never serialized in corpus | Slot 5: override global profile swap time. |
| 84 | `MovementProfile05SwapTimeMin` | F | — | 1.0 | never serialized in corpus | Slot 5: min swap time (s) when overriding. |
| 85 | `MovementProfile05SwapTimeMax` | F | — | 5.0 | never serialized in corpus | Slot 5: max swap time (s) when overriding. |
| 86 | `MovementProfile06OverrideSwapTime` | B | — | — | never serialized in corpus | Slot 6: override global profile swap time. |
| 87 | `MovementProfile06SwapTimeMin` | F | — | 1.0 | never serialized in corpus | Slot 6: min swap time (s) when overriding. |
| 88 | `MovementProfile06SwapTimeMax` | F | — | 5.0 | never serialized in corpus | Slot 6: max swap time (s) when overriding. |
| 89 | `MovementProfile07OverrideSwapTime` | B | — | — | never serialized in corpus | Slot 7: override global profile swap time. |
| 90 | `MovementProfile07SwapTimeMin` | F | — | 1.0 | never serialized in corpus | Slot 7: min swap time (s) when overriding. |
| 91 | `MovementProfile07SwapTimeMax` | F | — | 5.0 | never serialized in corpus | Slot 7: max swap time (s) when overriding. |
| 92 | `MovementProfile08OverrideSwapTime` | B | — | — | never serialized in corpus | Slot 8: override global profile swap time. |
| 93 | `MovementProfile08SwapTimeMin` | F | — | 1.0 | never serialized in corpus | Slot 8: min swap time (s) when overriding. |
| 94 | `MovementProfile08SwapTimeMax` | F | — | 5.0 | never serialized in corpus | Slot 8: max swap time (s) when overriding. |
| 95 | `MovementProfile09OverrideSwapTime` | B | — | — | never serialized in corpus | Slot 9: override global profile swap time. |
| 96 | `MovementProfile09SwapTimeMin` | F | — | 1.0 | never serialized in corpus | Slot 9: min swap time (s) when overriding. |
| 97 | `MovementProfile09SwapTimeMax` | F | — | 5.0 | never serialized in corpus | Slot 9: max swap time (s) when overriding. |
| 98 | `MovementProfile10OverrideSwapTime` | B | — | — | never serialized in corpus | Slot 10: override global profile swap time. |
| 99 | `MovementProfile10SwapTimeMin` | F | — | 1.0 | never serialized in corpus | Slot 10: min swap time (s) when overriding. |
| 100 | `MovementProfile10SwapTimeMax` | F | — | 5.0 | never serialized in corpus | Slot 10: max swap time (s) when overriding. |
| 241 | `BlinkDurationMax` | F | — | 0.0 | in 5 files of version 2.1 and later, all 0 | Longest time of a blink (s). Bots of version 2.0 and later draw the time between `BlinkDuration` and this one. |
| 310 | `JetpackOverrideAirControl` | B | — | — | never serialized in corpus | Override air control during jetpack (never serialized). |
| 311 | `JetpackAirControl` | F | — | 0.5 | never serialized in corpus | Air control during jetpack (never serialized). |
| 312 | `Wall Detection Horizontal Force Swap Threshold` | F | — | 0.2 | never serialized in corpus | Horizontal force swap threshold (never serialized; spaced name). |
| 313 | `Forward Wall Detection Range` | F | — | 300.0 | never serialized in corpus | Legacy forward range (never serialized; spaced name). |
| 314 | `Back Wall Detection Range` | F | — | 300.0 | never serialized in corpus | Legacy back range (never serialized; spaced name). |
| 315 | `Right Wall Detection Range` | F | — | 300.0 | never serialized in corpus | Legacy right range (never serialized; spaced name). |
| 316 | `Left Wall Detection Range` | F | — | 300.0 | never serialized in corpus | Legacy left range (never serialized; spaced name). |
| 317 | `Up Wall Detection Range` | F | — | 50.0 | never serialized in corpus | Legacy up range (never serialized; spaced name). |
| 318 | `Down Wall Detection Range` | F | — | 50.0 | never serialized in corpus | Legacy down range (never serialized; spaced name). |
| 319 | `BlinkSpeedMin` | F | — | 200.0 | in 5 files of version 2.1 and later, all 200 | Lowest speed of a blink (cm/s), with `BlinkDurationType` `SPEED`. |
| 320 | `BlinkSpeedMax` | F | — | 200.0 | in 5 files of version 2.1 and later, all 200 | Highest speed of a blink (cm/s), with `BlinkDurationType` `SPEED`. |
| 321 | `BlinkDurationType` | S | — | `TIME` | in 5 files of version 2.1 and later, all `TIME` | Whether a blink has a time (`TIME`) or a speed (`SPEED`). |
| 322 | `Force Human Ground Animations` | B | — | — | never serialized in corpus | Force humanoid ground animations (never serialized). |

Semantics highlights from decompiled Blueprint (details in `docs/aimbeast-semantics.md`):
`AB_M_BOT.Load Bot Config` copies `Health`/max health, `LifeTime`, `JumpVelocity`, `MovementSpeed`,
`SpawnInAir?`, `Invincible?`, `KeepSpawnHeightFromGround?`, `KillScoreMultiplier`,
`BodyHitScoreMultiplier`, `HeadshotScoreMultiplier`, and movement-profile weights. Spawn-Z rule:
trace downward from the AI_Spawn block; if `KeepSpawnHeightFromGround?` or not `SpawnInAir?`, spawn
at ground hit X/Y plus capsule height offset (`CapsuleHeightMin`); otherwise use the spawn actor's
own transform Z. `MovementProfilesType` is `TDS` or `LEGACY`, and `MovementProfileWeightNN` picks
among active profile slots (`MovementProfilesCount` entries). The bot's `Weapon` string names a
weapon config; `CanShoot?` was 0 in all installed files.

### 6.4 Worked example: `Trainer\Bots\TDS\Bots\IDLE.bot`

- File 2013 bytes; one container chunk `(chunk_size 131072, comp_size 1965, uncomp_size 6045)`;
  payload 6045 bytes. Engine 4.26.1.
- Header: `total_minus4 = 6041`, `unk7 = 7`, `ue4_version = 522`, `major/minor/patch = 4.26.1`,
  `changelist = 0`, `branch = "++UE4+Release-4.26"`, `zero32 = 0`, `one8 = 1`,
  `class_path = "/Game/Aimbeast/SGOs/Bot.Bot_C"` (30 bytes with length prefix: 4+30),
  `end_marker = 6037`, `count = 171`, `hdr_end = 100` (0x64).
- First 64 payload bytes:
  `99 17 00 00 07 00 00 00 0a 02 00 00 04 00 1a 00 01 00 00 00 00 00 13 00 00 00 2b 2b 55 45 34
  2b 52 65 6c 65 61 73 65 2d 34 2e 32 36 00 00 00 00 00 01 1e 00 00 00 2f 47 61 6d 65 2f 41 69 6d 62`
  (last bytes shown are the start of the class path: `1e 00 00 00` len 30, `"/Game/Aimbeast..."`).
- First records (starting at 0x64):

```
000064  08 00 00 00 42 6f 74 54 79 70 65 00 80 00 00 00
000074  00 00 00 00 08 00 00 00 43 41 50 53 55 4c 45 00
000084  18 00 00 00 52 61 6e 64 6f 6d 48 65 69 67 68 74
000094  46 72 6f 6d 47 72 6f 75 6e 64 3f 00 a5 00 00 00
0000a4  00 00 00 00 00 14 00 00 00 48 65 69 67 68 74 46
0000b4  72 6f 6d 47 72 6f 75 6e 64 4d 69 6e 00 c9 00 00
0000c4  00 00 00 00 00 00 00 00 00 14 00 00
```

| # | name | type | name_start | P | val_start | val_end | value | decode |
|---|---|---|---|---|---|---|---|---|
| 0 | `BotType` | S | 100 | 128 | 120 | 132 | `CAPSULE` | FString len 8 `"CAPSULE\0"`; 132−4 = 128 = P |
| 1 | `RandomHeightFromGround?` | B | 132 | 165 | 168 | 169 | 0 | 1-byte bool; P (165) < val_start (168) because 169−4 = 165 |
| 2 | `HeightFromGroundMin` | F | 169 | 201 | 201 | 205 | 0.0 | f32 `00 00 00 00`; 205−4 = 201 = P |
| 3 | `HeightFromGroundMax` | F | 205 | 237 | 237 | 241 | 0.0 | |
| 4 | `Invincible?` | B | 241 | 262 | 265 | 266 | 0 | P = 266−4 = 262 |
| 5 | `Health` | F | 266 | 285 | 285 | 289 | 100.0 | |
| ... | ... | ... | ... | ... | ... | ... | ... | ... |
| 170 | `GameVersion` | F | 6013 | 6037 | 6037 | 6041 | 1.0 | last record; P 6037 = `end_marker`; last 16 payload bytes `95 17 00 00 00 00 00 00 00 00 80 3f 00 00 00 00` (P, f32 1.0, 4-byte zero tail) |

`RandomHeightFromGround?` lies inside canonical range 0..280; the record set of this file has 171
records and is the base variant. Records 6..169 include further bot fields (random size, movement
profiles, blink/leap, fly, etc.) in canonical order; use the validator to dump any file's full
record list.

---

## 7. `.char` — Character_C save objects

### 7.1 Overview

- Class `/Game/Aimbeast/SGOs/Character.Character_C`; `hdr_end = 112`; 44 files (3 game, 41
  workshop), 22 unique payloads; engines 4.26.1×27, 4.27.2×17; payloads 989..1022 bytes (files
  582..608); always one container chunk.
- Fixed schema, **no variants**: all 44 files have exactly 29 records in the identical order below,
  and all 29 names are present in every file. The validator requires exact equality with the
  canonical 29-name list; there are no never-serialized class fields and no optional fields.
- Composition: 21 f32 fields (indices 0–20), 4 bools (21–24), 3 strings (25–27), then `GameVersion`
  f32 at index 28. No ints, enums or arrays.
- Defaults: no CDO defaults captured for `Character_C`; every value is written explicitly.
- Semantics (decompiled Blueprint; see `aimbeast-semantics.md`): the trainer loads the selected
  `.char` and copies `Health` (max health), the movement fields, `GravityScale`, `LeapBonusLR`,
  `LeapBonusFB`, `Invincible?` onto the player character. `Weapon` is the default weapon id; file
  stems usually match a `.weap` file (`PISTOL.char` → `PISTOL.weap`), but the value is a free-form
  string (`PISTOL(RELOAD)`, `CISA REACTIVE CLICK`, ...).
- Corpus highlights: `Health` always 100. `MovSpeed` 550×40, 700×3, 500×1; `ADSMovSpeed`,
  `CrouchMovSpeed`, `ADSCrouchMovSpeed` 550×41, 700×3. `MovAcceleration` 4096×43, 5544×1;
  `JumpVelocity` 800×41, 0×3; `AirControl` 0.5×36, 1.0×8; `GroundFriction` 4×43, 2×1;
  `BrakingFriction` 2×43, 0×1; `BrakingDeceleration` 2048×43, 1000×1; `GravityScale` 2.2×32, 0×12;
  `MaxWalkableAngle` 40×41, 0×3; `MaxStepHeight` 75×41, 0×3. Leap fields constant across the
  corpus: `LeapChargeTime` 5.0, `LeapBonusLR` 0.0, `LeapBonusFB` 0.0, `LeapDistanceMin/Max` 450.0,
  `Leap Z Force Min/Max` 450.0. `Invincible?` always true; `DisableThirdPerson?` true×20, false×24;
  `EnablePossession?` and `EnableLeap?` always false. `PossessionMovProfile`: `FAST STRAFES 01`×22,
  `ADV MX STRAFES 01`×9, `ControlSphereTDS`×8, empty×5. `LeapMode` always `LEAP`. `Weapon` has 15
  distinct values (see table). `GameVersion`: 1.0×30, 1.1×1, 1.3×3, 1.4×4, 1.5×2, 1.8×4.

### 7.2 Field table

Every canonical name is serialized; there is no absent-fields table.

| # | field | type | present | CDO default | corpus stats | meaning |
|---|---|---|---|---|---|---|
| 0 | `Health` | F | all | — | always 100.0; distinct 1; top: 100.0×44 | Character max health (HP). [code: applied by trainer] |
| 1 | `MovSpeed` | F | all | — | 500.0..700.0; distinct 3; top: 550.0×40, 700.0×3, 500.0×1 | Normal movement speed (uu/s). |
| 2 | `ADSMovSpeed` | F | all | — | 550.0..700.0; distinct 2; top: 550.0×41, 700.0×3 | Movement speed while aiming down sights (uu/s). |
| 3 | `CrouchMovSpeed` | F | all | — | 550.0..700.0; distinct 2; top: 550.0×41, 700.0×3 | Crouched movement speed (uu/s). |
| 4 | `ADSCrouchMovSpeed` | F | all | — | 550.0..700.0; distinct 2; top: 550.0×41, 700.0×3 | Crouched ADS movement speed (uu/s). |
| 5 | `MovAcceleration` | F | all | — | 4096.0..5544.0; distinct 2; top: 4096.0×43, 5544.0×1 | Movement acceleration (uu/s²). |
| 6 | `JumpVelocity` | F | all | — | 0.0..800.0; distinct 2; top: 800.0×41, 0.0×3 | Jump Z velocity (uu/s). |
| 7 | `AirControl` | F | all | — | 0.5..1.0; distinct 2; top: 0.5×36, 1.0×8 | Air control factor. |
| 8 | `GroundFriction` | F | all | — | 2.0..4.0; distinct 2; top: 4.0×43, 2.0×1 | Ground friction. |
| 9 | `BrakingFriction` | F | all | — | 0.0..2.0; distinct 2; top: 2.0×43, 0.0×1 | Braking friction. |
| 10 | `BrakingDeceleration` | F | all | — | 1000.0..2048.0; distinct 2; top: 2048.0×43, 1000.0×1 | Braking deceleration (uu/s²). |
| 11 | `GravityScale` | F | all | — | 0.0..2.2; distinct 2; top: 2.2×32, 0.0×12 | Gravity scale. [code: applied by trainer] |
| 12 | `MaxWalkableAngle` | F | all | — | 0.0..40.0; distinct 2; top: 40.0×41, 0.0×3 | Max walkable floor angle (degrees). |
| 13 | `MaxStepHeight` | F | all | — | 0.0..75.0; distinct 2; top: 75.0×41, 0.0×3 | Max step height (uu). |
| 14 | `LeapChargeTime` | F | all | — | always 5.0; distinct 1; top: 5.0×44 | Leap charge time (s). |
| 15 | `LeapBonusLR` | F | all | — | always 0.0; distinct 1; top: 0.0×44 | Leap distance bonus left/right (uu). [code: copied by trainer] |
| 16 | `LeapBonusFB` | F | all | — | always 0.0; distinct 1; top: 0.0×44 | Leap distance bonus forward/back (uu). [code: copied by trainer] |
| 17 | `LeapDistanceMin` | F | all | — | always 450.0; distinct 1; top: 450.0×44 | Leap distance min (uu). |
| 18 | `LeapDistanceMax` | F | all | — | always 450.0; distinct 1; top: 450.0×44 | Leap distance max (uu). |
| 19 | `Leap Z Force Min` | F | all | — | always 450.0; distinct 1; top: 450.0×44 | Leap upward Z force min (uu/s). |
| 20 | `Leap Z Force Max` | F | all | — | always 450.0; distinct 1; top: 450.0×44 | Leap upward Z force max (uu/s). |
| 21 | `Invincible?` | B | all | — | always true (44) | Player invincible. [code: copied by trainer] |
| 22 | `DisableThirdPerson?` | B | all | — | true×20, false×24 | Disable third-person body view. |
| 23 | `EnablePossession?` | B | all | — | always false (44) | Enable possession mechanic. |
| 24 | `EnableLeap?` | B | all | — | always false (44) | Enable leap. |
| 25 | `PossessionMovProfile` | S | all | — | 4 distinct: `FAST STRAFES 01`×22, `ADV MX STRAFES 01`×9, `ControlSphereTDS`×8, ""×5 | Movement profile name used while possessing; may be empty. |
| 26 | `LeapMode` | S | all | — | 1 distinct: `LEAP`×44 | Leap mode string (`LEAP` in all files). |
| 27 | `Weapon` | S | all | — | 15 distinct: `LG`×9, `PISTOL`×8, `PISTOL(RELOAD)`×6, `SMG`×4, `LG-2000`×4, `PISTOP r-3`×3, `PISTOL 5 SHOTS`×2, +8 more | Default weapon name/id (stems usually match a `.weap` file name). |
| 28 | `GameVersion` | F | all | — | files: 1.0×30, 1.1×1, 1.3×3, 1.4×4, 1.5×2, 1.8×4 | Format/game version marker (f32; observed 1.0, 1.1, 1.3, 1.4, 1.5, 1.8). |

### 7.3 Worked example: `Characters\PISTOL.char`

- File 598 bytes = 48-byte chunk header + 550 compressed bytes; one chunk `(131072, 550, 1008)`;
  payload 1008 bytes. Engine 4.26.1.
- Header (112 bytes, 0x00..0x6f): `total_minus4 = 1004` (`ec 03 00 00`),
  `unk7 = 7`, `ue4_version = 522`, `4.26.1`, `changelist = 0`,
  `branch = "++UE4+Release-4.26"` (len 19, 4+19 bytes), `zero32 = 0`, `one8 = 1`,
  `class_path = "/Game/Aimbeast/SGOs/Character.Character_C"` (`2a 00 00 00` len 42 + 42 bytes),
  `end_marker = 1000`, `count = 29`; `hdr_end = 112` (0x70).
- First record at 0x70:

```
0070  07 00 00 00 48 65 61 6c 74 68 00 83 00 00 00 00
0080  00 00 00 00 00 c8 42 09 00 00 00 ...
```

`Health` (F): name len 7 `"Health\0"` at 0x70..0x7a; `P = 0x83 = 131` at 0x7b..0x82; f32
`00 00 c8 42` = 100.0 at 131..134; next record (`MovSpeed`, name len 9) starts at 135 = P + 4.
The first five records from the offset dump:

| # | name | type | name_start | P | val_start | val_end | value |
|---|---|---|---|---|---|---|---|
| 0 | `Health` | F | 112 | 131 | 131 | 135 | 100.0 |
| 1 | `MovSpeed` | F | 135 | 156 | 156 | 160 | 550.0 |
| 2 | `ADSMovSpeed` | F | 160 | 184 | 184 | 188 | 550.0 |
| 3 | `CrouchMovSpeed` | F | 188 | 215 | 215 | 219 | 550.0 |
| 4 | `ADSCrouchMovSpeed` | F | 219 | 249 | 249 | 253 | 550.0 |

- Tail records from 0x2ed to end of payload (1008 = 0x3f0):

```
02ed  0c 00 00 00 49 6e 76 69 6e 63 69 62 6c 65 3f 00
02fd  02 03 00 00 00 00 00 00 01 14 00 00 00 44 69 73
030d  61 62 6c 65 54 68 69 72 64 50 65 72 73 6f 6e 3f
031d  00 23 03 00 00 00 00 00 00 01 12 00 00 00 45 6e
032d  61 62 6c 65 50 6f 73 73 65 73 73 69 6f 6e 3f 00
033d  42 03 00 00 00 00 00 00 00 0c 00 00 00 45 6e 61
034d  62 6c 65 4c 65 61 70 3f 00 5b 03 00 00 00 00 00
035d  00 00 15 00 00 00 50 6f 73 73 65 73 73 69 6f 6e
036d  4d 6f 76 50 72 6f 66 69 6c 65 00 90 03 00 00 00
037d  00 00 00 10 00 00 00 46 41 53 54 20 53 54 52 41
038d  46 45 53 20 30 31 00 09 00 00 00 4c 65 61 70 4d
039d  6f 64 65 00 ae 03 00 00 00 00 00 00 05 00 00 00
03ad  4c 45 41 50 00 07 00 00 00 57 65 61 70 6f 6e 00
03bd  cc 03 00 00 00 00 00 00 07 00 00 00 50 49 53 54
03cd  4f 4c 00 0c 00 00 00 47 61 6d 65 56 65 72 73 69
03dd  6f 6e 00 e8 03 00 00 00 00 00 00 00 00 80 3f 00
03ed  00 00 00
```

| # | name | type | name_start | P | val_start | val_end | value | decode |
|---|---|---|---|---|---|---|---|---|
| 21 | `Invincible?` | B | 749 | 770 | 773 | 774 | true | `01` at 0x305; next record at 774 |
| 22 | `DisableThirdPerson?` | B | 774 | 803 | 806 | 807 | true | |
| 23 | `EnablePossession?` | B | 807 | 834 | 837 | 838 | false | |
| 24 | `EnableLeap?` | B | 838 | 859 | 862 | 863 | false | |
| 25 | `PossessionMovProfile` | S | 863 | 912 | 896 | 916 | `FAST STRAFES 01` | FString len 16 incl NUL (0x10 at 0x380); P = 916−4 = 912 lies inside the string's own bytes |
| 26 | `LeapMode` | S | 916 | 942 | 937 | 946 | `LEAP` | len 5 |
| 27 | `Weapon` | S | 946 | 972 | 965 | 976 | `PISTOL` | len 7 |
| 28 | `GameVersion` | F | 976 | 1000 | 1000 | 1004 | 1.0 | P = 1000 = `end_marker`; tail `00 00 00 00` at 1004..1007 |

---

## 8. `.weap` — Weapon_C save objects

### 8.1 Overview

- Class `/Game/Aimbeast/SGOs/Weapon.Weapon_C`; `hdr_end = 106`; 59 files (3 game, 56 workshop),
  22 unique payloads; engines 4.26.1×42, 4.27.2×17; payloads 1659..2237 bytes (files 813..1016);
  always one container chunk.
- Canonical class schema: **64 names** = 60 fields serialized by at least one file + 3 never
  serialized + `GameVersion` last. Canonical order is the 58+ order: the two legacy fields
  `RandomRecoilVerticalStrength`/`RandomRecoilHorizontalStrength` sit directly after `RecoilType`
  (canonical #25/#26), and `ResetRecoil?` sits at canonical #42 between `RecoilInterpolationSteps`
  (#41) and `RecoilResetSpeed` (#43).
- Type composition (canonical 64 names): 41 `F` (40 present incl. `GameVersion`), 5 `S`, 9 `B`,
  6 `I` (4 present: `RecoilLoopRangeStart/End`, `RecoilInterpolationSteps`,
  `RecoilResetInterpolationSteps`; absent: `RefillAmmoOnKillAmount`, `RefillAmmoOnHitAmount`),
  2 `E`, 1 `AS:Vector2D`. Only `.weap` uses `I` (i32) records and top-level `E` records in the
  corpus; the two `E` records serialize ByteProperty enums as literal FStrings
  (`EEasingFunc::EaseOut`, `EEasingFunc::EaseInOut`).
- `RecoilPattern` (canonical #59) is a top-level `Array<Struct Vector2D>`; it is empty in all 59
  files, encoded as a 79-byte value: `u32 count = 0` + the 75-byte struct-array header (name
  `"RecoilPattern"`, type `"StructProperty"`, size 0, index 0, struct name `"Vector2D"`, 16 zero
  GUID bytes, flag 0).
- Defaults: 7 CDO defaults captured, all for the 58+ recoil fields
  (`RecoilInterpolationType = EEasingFunc::EaseOut`, `...EaseExp = 2.0`, `...Steps = 5`,
  `RecoilResetDelay = 0.1`, `RecoilResetInterpolation = EEasingFunc::EaseInOut`,
  `...EaseExp = 2.0`, `...Steps = 5`). All other fields have no captured CDO entry.
- Corpus highlights: `WeaponType` always `HITSCAN`; `WeaponCategory` `SEMI AUTO`×35, `FULL AUTO`×24;
  `RecoilType` always `RANDOM`; `ProjectileBulletType` `BALL`×43, empty×16; `CustomADSCrosshair`
  always empty; `EnableRecoil?`, `SlowEnemyOnHit?`, `CustomADSCrosshair?`, `ResetRecoil?` always
  false; `ProjectileShowTrails?` always true; `InfiniteAmmo?` true×37, false×22;
  `RefillAmmoOnKill?` true×14, false×45; `RefillAmmoOnHit?` (59 only) true×8, false×4.
  `FireRate` 800..2500 (2500×35, 800×7, 1200×7, 2000×6, 850×2, 1000×1); `AmmoCount` 2..30;
  `BodyDamage` 1/4/5/15; `HeadDamage` 0/1/2/10/15; `RecoilSpeed`, `RecoilScale*`, `Spread*` are 1.0
  or 0.0 constants in the corpus. `GameVersion`: 1.0×46, 1.1×1, 1.2×1, 1.3×4, 1.4×4, 1.8×3.

### 8.2 Variants and order rules (4 record counts)

| records | files | engines / GameVersion | field set | notes |
|---|---|---|---|---|
| 45 | 36 | 4.26.1×36 / 1.0×36 | 43 common fields + `RandomRecoilVerticalStrength`, `RandomRecoilHorizontalStrength` | no `ResetRecoil?`, no Min/Max recoil strengths, no `SpreadMoving` |
| 49 | 9 | 4.26.1×6, 4.27.2×3 / 1.0×9 | 43 common + `Min/MaxRecoilVerticalStrength`, `Min/MaxRecoilHorizontalStrength`, `SpreadMoving`, `ResetRecoil?` | legacy strengths dropped; **`ResetRecoil?` is serialized immediately after `RecoilPattern` (end of file)**, not at canonical #42; the validator checks this variant against the 49-name order with `ResetRecoil?` moved after `RecoilPattern` |
| 58 | 2 | 4.27.2×2 / 1.0×1, 1.1×1 | 49 + 9: `RecoilLoopRangeStart`, `RecoilLoopRangeEnd`, `RecoilInterpolationType`, `RecoilInterpolationEaseExp`, `RecoilInterpolationSteps`, `RecoilResetDelay`, `RecoilResetInterpolation`, `RecoilResetInterpolationEaseExp`, `RecoilResetInterpolationSteps` | `ResetRecoil?` at canonical position #42 |
| 59 | 12 | 4.27.2×12 / 1.2×1, 1.3×4, 1.4×4, 1.8×3 | 58 + `RefillAmmoOnHit?` | `RefillAmmoOnHit?` at canonical #12 |

Writer rule: preserve the source variant's record list and order exactly. 45 and 49 exist under
4.26.1; 49, 58 and 59 under 4.27.2; 45 is 4.26.1-only, 58/59 are 4.27.2-only. Because 49 puts
`ResetRecoil?` at a different position than 58/59, select the matching record order by record count
(45/49/58/59) rather than ordering a union of all names.

### 8.3 Field tables

| # | field | type | present | CDO default | corpus stats | meaning |
|---|---|---|---|---|---|---|
| 0 | `WeaponType` | S | all | — | 1 distinct: `HITSCAN`×59 | Weapon hit model; string enum (`HITSCAN` in all files). |
| 1 | `WeaponCategory` | S | all | — | 2 distinct: `SEMI AUTO`×35, `FULL AUTO`×24 | Fire mode category (string enum: `SEMI AUTO`, `FULL AUTO`). |
| 2 | `FireRate` | F | all | — | 800.0..2500.0; distinct 6; top: 2500.0×35, 800.0×7, 1200.0×7, 2000.0×6, 850.0×2 | Fire rate (rounds per minute). |
| 3 | `BulletsPerShot` | F | all | — | always 1.0; distinct 1; top: 1.0×59 | Projectiles per shot. |
| 4 | `BurstBulletsCount` | F | all | — | always 3.0; distinct 1; top: 3.0×59 | Bullets per burst. |
| 5 | `BurstInterval` | F | all | — | 0.1..0.5; distinct 2; top: 0.5×56, 0.1×3 | Delay between burst bullets (s). |
| 6 | `InfiniteAmmo?` | B | all | — | true×37, false×22 | Infinite magazine ammo. |
| 7 | `AmmoCount` | F | all | — | 2.0..30.0; distinct 6; top: 30.0×37, 3.0×16, 5.0×2, 6.0×2, 2.0×1 | Shots per magazine before reload. |
| 8 | `ReloadTime` | F | all | — | 0.5..2.0; distinct 4; top: 2.0×35, 1.0×20, 0.5×3, 0.8×1 | Reload duration (s). |
| 10 | `RefillAmmoOnKill?` | B | all | — | true×14, false×45 | Refill ammo on kill. |
| 12 | `RefillAmmoOnHit?` | B | 59 | — | true×8, false×4 | Refill ammo on hit (59-record variant only). |
| 14 | `BodyDamage` | F | all | — | 1.0..15.0; distinct 4; top: 5.0×49, 1.0×8, 4.0×1, 15.0×1 | Body shot damage. |
| 15 | `HeadDamage` | F | all | — | 0.0..15.0; distinct 5; top: 10.0×50, 1.0×4, 0.0×2, 2.0×2, 15.0×1 | Headshot damage. |
| 16 | `ProjectileVelocity` | F | all | — | always 2000.0; distinct 1; top: 2000.0×59 | Projectile speed (uu/s). |
| 17 | `ProjectileGravityScale` | F | all | — | 0.0..0.5; distinct 2; top: 0.0×56, 0.5×3 | Projectile gravity multiplier. |
| 18 | `ProjectileBulletType` | S | all | — | 2 distinct: `BALL`×43, ""×16 | Projectile visual type (string enum; observed `BALL` or empty). |
| 19 | `ProjectileBulletRenderScale` | F | all | — | 0.1..1.0; distinct 2; top: 1.0×56, 0.1×3 | Size of a projectile, which hits within 50 cm times this (C-028). |
| 20 | `ProjectileShowTrails?` | B | all | — | always true (59) | Show projectile trails. |
| 21 | `ProjectileSplashRange` | F | all | — | 0.0..100.0; distinct 2; top: 0.0×56, 100.0×3 | Splash radius (uu). |
| 22 | `ProjectileScaleKnockbackForce?` | B | all | — | true×3, false×56 | Scale knockback force by projectile. |
| 23 | `EnableRecoil?` | B | all | — | always false (59) | Enable recoil. |
| 24 | `RecoilType` | S | all | — | 1 distinct: `RANDOM`×59 | Recoil mode (string enum; observed `RANDOM`). |
| 25 | `RandomRecoilVerticalStrength` | F | 45 | — | always 1.0; distinct 1; top: 1.0×36 | Legacy vertical recoil strength (45-record variant only). |
| 26 | `RandomRecoilHorizontalStrength` | F | 45 | — | always 0.0; distinct 1; top: 0.0×36 | Legacy horizontal recoil strength (45-record variant only). |
| 27 | `MinRecoilVerticalStrength` | F | 49,58,59 | — | always 0.0; distinct 1; top: 0.0×23 | Random vertical recoil min strength (49+ variants). |
| 28 | `MaxRecoilVerticalStrength` | F | 49,58,59 | — | 0.0..1.0; distinct 2; top: 0.0×16, 1.0×7 | Random vertical recoil max strength. |
| 29 | `MinRecoilHorizontalStrength` | F | 49,58,59 | — | always 0.0; distinct 1; top: 0.0×23 | Random horizontal recoil min strength. |
| 30 | `MaxRecoilHorizontalStrength` | F | 49,58,59 | — | always 0.0; distinct 1; top: 0.0×23 | Random horizontal recoil max strength. |
| 31 | `RandomRecoilTendency` | F | all | — | always 0.0; distinct 1; top: 0.0×59 | Recoil randomness tendency. |
| 32 | `RecoilSpeed` | F | all | — | always 1.0; distinct 1; top: 1.0×59 | Recoil kick speed. |
| 33 | `RecoilScale` | F | all | — | always 1.0; distinct 1; top: 1.0×59 | Recoil strength scale. |
| 34 | `RecoilScaleADS` | F | all | — | always 1.0; distinct 1; top: 1.0×59 | Recoil scale while aiming down sights. |
| 35 | `RecoilScaleCrouch` | F | all | — | always 1.0; distinct 1; top: 1.0×59 | Recoil scale while crouched. |
| 36 | `RecoilScaleADSCrouch` | F | all | — | always 1.0; distinct 1; top: 1.0×59 | Recoil scale while crouched and aiming. |
| 37 | `RecoilLoopRangeStart` | I | 58,59 | — | always 0; distinct 1; top: 0×14 | Recoil pattern loop start index (58+). |
| 38 | `RecoilLoopRangeEnd` | I | 58,59 | — | always 0; distinct 1; top: 0×14 | Recoil pattern loop end index (58+). |
| 39 | `RecoilInterpolationType` | E | 58,59 | `EEasingFunc::EaseOut` | 1 distinct: `EEasingFunc::EaseOut`×14 | Recoil interpolation easing (ByteProperty enum serialized as a literal FString, e.g. `EEasingFunc::EaseOut`). |
| 40 | `RecoilInterpolationEaseExp` | F | 58,59 | 2.0 | always 2.0; distinct 1; top: 2.0×14 | Easing exponent for recoil interpolation. |
| 41 | `RecoilInterpolationSteps` | I | 58,59 | 5 | always 5; distinct 1; top: 5×14 | Interpolation steps for recoil. |
| 42 | `ResetRecoil?` | B | 49,58,59 | — | always false (23) | Reset recoil toggle; stored after RecoilPattern in 49-record files, at canonical position in 58/59. |
| 43 | `RecoilResetSpeed` | F | all | — | always 1.0; distinct 1; top: 1.0×59 | Recoil reset speed. |
| 44 | `Spread` | F | all | — | always 0.0; distinct 1; top: 0.0×59 | Base spread. |
| 45 | `SpreadMoving` | F | 49,58,59 | — | always 0.0; distinct 1; top: 0.0×23 | Spread while moving (49+ variants). |
| 46 | `SpreadADS` | F | all | — | always 0.0; distinct 1; top: 0.0×59 | Spread while aiming down sights. |
| 47 | `SpreadCrouch` | F | all | — | always 0.0; distinct 1; top: 0.0×59 | Spread while crouched. |
| 48 | `SpreadADSCrouch` | F | all | — | always 0.0; distinct 1; top: 0.0×59 | Spread while crouched and aiming. |
| 49 | `CustomADSCrosshair?` | B | all | — | always false (59) | Use custom ADS crosshair. |
| 50 | `CustomADSCrosshair` | S | all | — | 1 distinct: ""×59 | Custom ADS crosshair name (string). |
| 51 | `AimPunchBody` | F | all | — | 0.0..25.0; distinct 2; top: 0.0×56, 25.0×3 | Body aim punch strength. |
| 52 | `AimPunchHead` | F | all | — | 0.0..15.0; distinct 2; top: 0.0×56, 15.0×3 | Head aim punch strength. |
| 53 | `SlowEnemyOnHit?` | B | all | — | always false (59) | Slow the enemy on hit. |
| 54 | `SlowEnemyOnHitAmount` | F | all | — | 0.1..0.5; distinct 2; top: 0.5×56, 0.1×3 | Slow amount applied on hit. |
| 55 | `SlowEnemyOnHitDuration` | F | all | — | always 1.0; distinct 1; top: 1.0×59 | Slow duration (s). |
| 56 | `GroundKnockback` | F | all | — | always 0.0; distinct 1; top: 0.0×59 | Knockback applied to grounded targets. |
| 57 | `AirKnockback` | F | all | — | always 0.0; distinct 1; top: 0.0×59 | Knockback applied to airborne targets. |
| 58 | `RecoilResetDelay` | F | 58,59 | 0.1 | always 0.1; distinct 1; top: 0.1×14 | Delay before recoil reset starts (s; 58+). |
| 59 | `RecoilPattern` | AS:Vector2D | all | — | always empty (59 files) | Recoil pattern points; top-level Array<Struct Vector2D>, always empty in corpus (non-empty encoding unresolved). |
| 60 | `RecoilResetInterpolation` | E | 58,59 | `EEasingFunc::EaseInOut` | 1 distinct: `EEasingFunc::EaseInOut`×14 | Recoil reset easing (ByteProperty enum literal, e.g. `EEasingFunc::EaseInOut`; 58+). |
| 61 | `RecoilResetInterpolationEaseExp` | F | 58,59 | 2.0 | always 2.0; distinct 1; top: 2.0×14 | Easing exponent for reset interpolation (58+). |
| 62 | `RecoilResetInterpolationSteps` | I | 58,59 | 5 | always 5; distinct 1; top: 5×14 | Reset interpolation steps (58+). |
| 63 | `GameVersion` | F | all | — | files: 1.0×46, 1.1×1, 1.2×1, 1.3×4, 1.4×4, 1.8×3 | Format/game version marker (f32; observed 1.0, 1.1, 1.2, 1.3, 1.4, 1.8). |

Class fields that none of the 59 `.weap` files of this corpus has (3). Newer versions of the game save them
**[verified, 2026-12-28]**: of 616 installed weapons, all 122 of version 2.1 (99) and 2.2 (23) have the three, at their canonical
places right after `ReloadTime`, `RefillAmmoOnKill?` and `RefillAmmoOnHit?` and encoded like all other `F` and `I` records.

| # | field | type | present | CDO default | corpus stats | meaning |
|---|---|---|---|---|---|---|
| 9 | `ReloadTimeMax` | F | 2.1, 2.2 | — | not in corpus; 122 newer files | `[code]` Longest reload time, which only counts from `GameVersion` 2.0999999 on. Before, `ReloadTime` is the longest one too (`AB_C_Trainer`, offsets 7281 to 7436). |
| 11 | `RefillAmmoOnKillAmount` | I | 2.1, 2.2 | — | not in corpus; 122 newer files, and 9 conversions by AimPort of version 1.8 with it as their last record | Ammo refilled on kill. |
| 13 | `RefillAmmoOnHitAmount` | I | 2.1, 2.2 | — | not in corpus; 122 newer files | Ammo refilled on hit. |

### 8.4 Worked example: `Weapons\PISTOL.weap`

- File 852 bytes = 48-byte chunk header + 804 compressed bytes; one chunk `(131072, 804, 1799)`;
  payload 1799 bytes. Engine 4.26.1; 49-record variant (contains `ResetRecoil?` after
  `RecoilPattern`).
- Header (106 bytes, 0x00..0x69): `total_minus4 = 1795` (`03 07 00 00`), `unk7 = 7`,
  `ue4_version = 522`, `4.26.1`, `changelist = 0`, `branch = "++UE4+Release-4.26"` (len 19),
  `zero32 = 0`, `one8 = 1`, `class_path = "/Game/Aimbeast/SGOs/Weapon.Weapon_C"` (`24 00 00 00`
  len 36 + 36 bytes), `end_marker = 1791`, `count = 49`, `hdr_end = 106` (0x6a).
- First 64 payload bytes:
  `03 07 00 00 07 00 00 00 0a 02 00 00 04 00 1a 00 01 00 00 00 00 00 13 00 00 00 2b 2b 55 45 34
  2b 52 65 6c 65 61 73 65 2d 34 2e 32 36 00 00 00 00 00 01 24 00 00 00 2f 47 61 6d 65 2f 41 69 6d 62`
- First record at 0x6a:

```
006a  0b 00 00 00 57 65 61 70 6f 6e 54 79 70 65 00 89
007a  00 00 00 00 00 00 00 08 00 00 00 48 49 54 53 43
008a  41 4e 00 0f 00 00 00 57 65 61 70 6f 6e 43 61 74
009a  65 67 6f 72 79 00 b2 00 00 00 00 00 00 00 0a 00
00aa  00 00 53 45 4d 49 20 41 55 54 4f 00 09 00 00 00
00ba  46 69 72 65 52 61 74 65 00 cb 00 00 00 00 00 00
00ca  00 00 40 1c 45 ...
```

`WeaponType` (S): name len 11 `"WeaponType\0"` at 0x6a..0x78; `P = 0x89 = 137` at 0x79..0x80;
value FString len 8 `"HITSCAN\0"` (12 bytes) at 0x81..0x8c; next record starts at 141 = P + 4.
`WeaponCategory` (S): name at 141..159, P = 178, value len 10 `"SEMI AUTO\0"` at 168..181, end 182.
`FireRate` (F): name at 182..194, P = 203, f32 `00 40 1c 45` = 2500.0 at 203..206, end 207.

| rec | canonical # | name | type | name_start | P | val_start | val_end | value |
|---|---|---|---|---|---|---|---|---|
| 0 | 0 | `WeaponType` | S | 106 | 137 | 129 | 141 | `HITSCAN` |
| 1 | 1 | `WeaponCategory` | S | 141 | 178 | 168 | 182 | `SEMI AUTO` |
| 2 | 2 | `FireRate` | F | 182 | 203 | 203 | 207 | 2500.0 |
| 3 | 3 | `BulletsPerShot` | F | 207 | 234 | 234 | 238 | 1.0 |
| 4 | 4 | `BurstBulletsCount` | F | 238 | 268 | 268 | 272 | 3.0 |
| 5 | 5 | `BurstInterval` | F | 272 | 298 | 298 | 302 | 0.5 |
| 6 | 6 | `InfiniteAmmo?` | B | 302 | 325 | 328 | 329 | false |
| 7 | 7 | `AmmoCount` | F | 329 | 351 | 351 | 355 | 3.0 |
| 8 | 8 | `ReloadTime` | F | 355 | 378 | 378 | 382 | 1.0 |
| 9 | 10 | `RefillAmmoOnKill?` | B | 382 | 409 | 412 | 413 | true (canonical #9 `ReloadTimeMax` omitted) |
| ... | ... | ... | ... | ... | ... | ... | ... | ... |
| 46 | 59 | `RecoilPattern` | AS:Vector2D | 1636 | 1737 | 1662 | 1741 | count 0 (79-byte value) |
| 47 | 42 | `ResetRecoil?` | B | 1741 | 1763 | 1766 | 1767 | false (49-variant position after `RecoilPattern`) |
| 48 | 63 | `GameVersion` | F | 1767 | 1791 | 1791 | 1795 | 1.0 |

- Tail of payload from 0x67e (`RecoilPattern` value starts with 4-byte count 0, then the 75-byte
  struct-array header; `ResetRecoil?`; `GameVersion`; 4 zero tail bytes):

```
067e  00 00 00 00 0e 00 00 00 52 65 63 6f 69 6c 50 61
068e  74 74 65 72 6e 00 0f 00 00 00 53 74 72 75 63 74
069e  50 72 6f 70 65 72 74 79 00 00 00 00 00 00 00 00
06ae  00 09 00 00 00 56 65 63 74 6f 72 32 44 00 00 00
06be  00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 0d
06ce  00 00 00 52 65 73 65 74 52 65 63 6f 69 6c 3f 00
06de  e3 06 00 00 00 00 00 00 00 0c 00 00 00 47 61 6d
06ee  65 56 65 72 73 69 6f 6e 00 ff 06 00 00 00 00 00
06fe  00 00 00 80 3f 00 00 00 00
```

Byte walk: `00 00 00 00` count 0 (0x67e..0x681); `0e 00 00 00` len 14 (0x682..0x685); `"RecoilPattern\0"`
(0x686..0x693); `0f 00 00 00` len 15 (0x694..0x697); `"StructProperty\0"` (0x698..0x6a6);
size 0 (0x6a7..0x6aa); array_index 0 (0x6ab..0x6ae); `09 00 00 00` len 9 (0x6af..0x6b2);
`"Vector2D\0"` (0x6b3..0x6bb); 16 zero GUID bytes (0x6bc..0x6cb); flag `00` (0x6cc).
`ResetRecoil?` name len 13 at 0x6cd..0x6dd, P = 0x6e3 = 1763 at 0x6de..0x6e5, value `00` at
0x6e6, so next name starts at 1767. `GameVersion` name len 12 at 0x6e7..0x6f6, P = 0x6ff = 1791 at
0x6f7..0x6fe (equal to `end_marker`), f32 `00 00 80 3f` = 1.0 at 0x6ff..0x702, then the 4-byte
zero tail at 0x703..0x706.

---

## 9. `.map` — `Map_C`

### 9.1 Overview

- Class `"/Game/Aimbeast/SGOs/Map.Map_C"` (FString length field 30 = 29 chars + NUL); header end
  100 bytes (0x64). The `Map_C` class default object dump was not captured, so the CDO default
  column is `—` throughout §9.2.
- 44 installed files (3 game, 41 workshop); 38 unique files / 38 unique payloads on disk. Engines
  4.26.1 ×21, 4.27.2 ×23. File size 689..50420 bytes, payload 2689..593497 bytes; chunks 1 ×33,
  2 ×4, 3 ×4, 4 ×1, 5 ×2 (multi-chunk listing in §2.5).
- 15 canonical names (`#0..#14`); 14 are serialized in the corpus and `Image Planes` (#12) never
  occurs. Two variants [confirmed: all 44 files]:
  **13 records** (10 files; all 4.26.1, GameVersion 1.0) and **14 records** (34 files; 4.26.1 ×11,
  4.27.2 ×23; GameVersion 1.0 ×15, 1.1 ×3, 1.3 ×1, 1.5 ×3, 1.7 ×1, 1.8 ×11). The extra record in
  the 14-record variant is `Containers` (#11), serialized between `Teleporters` (#10) and
  `LastEdited` (#13). Record order is always a strictly increasing subsequence of the canonical
  order, with `GameVersion` last.
- Cross-record invariants in every installed file [confirmed; enforced by the validator]:
  `len(Objects) == ObjectsTransform.count`; `len(InvisibleWalls) == InvisibleWallsTransform.count`;
  `len(AISpawnPoints) == AISpawnPointsTransform.count == len(AISpawnPointsGroups)`;
  `len(PSpawnPoints) == 1 == PSpawnPointsTransform.count`; `LastEdited` is non-empty; every `AC`
  entry starts with `"/Game/"`.
- Runtime use [code, `docs/aimbeast-semantics.md`]: `Main_GI.LoadScenario` loads the scenario,
  map, character, weapon and bot SGOs; for the map it spawns the `Objects`, `InvisibleWalls`,
  `AISpawnPoints` (with `SpawnID` and group id), the single `PSpawnPoints` entry, `JumpPads`,
  `Teleporters` and `Containers`. `AI_Spawner.GetNextSpawnPoint(GroupID)` picks an AI spawn point
  whose group matches the requested `GroupID` (bots reference groups via `BotsGroups`). Overlap
  with a container's volume drives the end-game / kill checks. Blueprint formulas for the numeric
  fields below are not part of the serialized format; `meaning` text without a `[code]` marker is
  inferred from property names and context.

### 9.2 Top-level fields

`#` is the canonical index; `present` shows that a field occurs in every file (`all`) or only in
the listed record-count variants.

| # | field | type | present | CDO default | corpus stats | meaning |
|---|---|---|---|---|---|---|
| 0 | `Objects` | AC | all | — | len 3..154, total 1869, 17 distinct: `SM_Wall_4x4`×697, `SM_Platform_4x4`×622, `SM_Cube_1x1`×196, `SM_Angle_2x2`×134, `SM_Cylinder_2x2`×93, `SM_Tube_2x2`×27, +11 more | Class-path array of block meshes; element i pairs with ObjectsTransform[i]. |
| 1 | `ObjectsTransform` | AS:Transform | all | — | total 1869 elems, 3..154 per file, empty 0 | Transform array for Objects elements. |
| 2 | `InvisibleWalls` | AC | all | — | len 0..72, total 293, 1 distinct: `Invisible_Block`×293 | Class-path array of invisible collision blocks; element i pairs with InvisibleWallsTransform[i]. |
| 3 | `InvisibleWallsTransform` | AS:Transform | all | — | total 293 elems, 0..72 per file, empty 12 | Transform array for InvisibleWalls elements. |
| 4 | `AISpawnPoints` | AC | all | — | len 1..1887, total 11748, 1 distinct: `AI_Spawn`×11748 | Class-path array of AI spawn blocks; element i pairs with AISpawnPointsTransform[i] and AISpawnPointsGroups[i]. |
| 5 | `AISpawnPointsTransform` | AS:Transform | all | — | total 11748 elems, 1..1887 per file, empty 0 | Transform array for AISpawnPoints elements (spawn actor transform; Z semantics per bot spawn flags). |
| 6 | `AISpawnPointsGroups` | AI | all | — | len 1..1887, total 11748, 23 distinct: 1×9703, 2×322, 3×281, 4×128, 5×107, 7×91, 8×91, 19×90, +15 more | Per-spawn-point group id; matched against scenario bot group ids. [code: `AI_Spawn.LoadSettings` GroupID] |
| 7 | `PSpawnPoints` | AC | all | — | len 1..1, total 44, 1 distinct: `P_Spawn`×44 | Class-path array of player spawn blocks (P_Spawn). |
| 8 | `PSpawnPointsTransform` | AS:Transform | all | — | total 44 elems, 1..1 per file, empty 0 | Transform array for PSpawnPoints elements. |
| 9 | `JumpPads` | AS:Jump_Pad_Struct | all | — | total 270 elems, 0..135 per file, empty 42 | Array<Jump_Pad_Struct> jump pad placements. |
| 10 | `Teleporters` | AS:Teleporter_Struct | all | — | total 1 elems, 0..1 per file, empty 43 | Array<Teleporter_Struct> teleporter placements. |
| 11 | `Containers` | AS:Container_Struct | 14 | — | empty but for 4 Workshop maps (§9.7) | Array<Container_Struct>; present only in 14-record maps. |
| 13 | `LastEdited` | S | all | — | 33 distinct: `27/12/2021`×5, `21/09/2021`×3, `14/10/2021`×2, `07/11/2021`×2, `16/12/2021`×2, `10/02/2022`×2, `13/02/2023`×2, +26 more | Last-edited date string in DD/MM/YYYY format. |
| 14 | `GameVersion` | F | all | — | files: 1.0×25, 1.1×3, 1.3×1, 1.5×3, 1.7×1, 1.8×11 | Format/game version marker (f32; observed 1.0, 1.1, 1.3, 1.5, 1.7, 1.8). |

| # | field | type | present | CDO default | corpus stats | meaning |
|---|---|---|---|---|---|---|
| 12 | `Image Planes` | AS:Image_Block_Settings | — | — | never serialized in corpus | Array<Image_Block_Settings>; declared in the class schema, never serialized in corpus. |

Value-encoding notes [confirmed: all 44 files]:

- `AC` fields (`Objects`, `InvisibleWalls`, `AISpawnPoints`, `PSpawnPoints`): `u32 count` followed
  by `count` FStrings (§4.3). `InvisibleWalls` may be empty (0..72); `Objects` has 3..154
  elements; `AISpawnPoints` has 1..1887; `PSpawnPoints` always has exactly one element.
- `AS:Transform` fields (`*Transform`): top-level `Array<Struct>` using the §4.4 header
  (`struct_name = "Transform"`, all-zero GUID) followed by 253-byte Transform tag lists (§4.5,
  §9.4).
- `AISpawnPointsGroups`: `u32 count` + `count` i32 values; the count always equals
  `AISpawnPoints`'s count.
- `JumpPads`, `Teleporters`, `Containers`, `Image Planes`: top-level `Array<Struct>` elements are
  tag lists (§9.5–§9.8); each struct type has its own fixed 16-byte GUID (§4.4).
- `LastEdited`: FString; every corpus value is `DD/MM/YYYY` (not enforced by the validator).
- `GameVersion`: f32; always the last record, with `P == end_marker == payload_len - 8`, followed
  by the 4-byte zero tail (§4.2).

### 9.3 Class-path arrays and object catalog

An `AC` value is `u32 count` + `count` FStrings (`u32 length_including_NUL` + ASCII bytes + NUL);
the encoded value length is `4 + Σ(4 + len_i)`. There is no struct-array header and no per-element
tag list.

Single-class arrays (element totals across all 44 files) [confirmed]:

| field | elements per file | total | distinct | class path |
|---|---|---|---|---|
| `InvisibleWalls` | 0..72 | 293 | 1 | `"/Game/Aimbeast/Editor/Blocks/Invisible_Block.Invisible_Block_C"` |
| `AISpawnPoints` | 1..1887 | 11748 | 1 | `"/Game/Aimbeast/Editor/Blocks/AI_Spawn.AI_Spawn_C"` |
| `PSpawnPoints` | always 1 | 44 | 1 | `"/Game/Aimbeast/Editor/Blocks/P_Spawn.P_Spawn_C"` |

`Objects` has 1869 elements (3..154 per file) from 17 distinct class paths. Every path is
`"/Game/Aimbeast/Editor/Blocks/<Name>.<Name>_C"`; the `<Name>` values and their counts are
[confirmed]:

| # | `<Name>` | count |
|---|---|---|
| 1 | `SM_Wall_4x4` | 697 |
| 2 | `SM_Platform_4x4` | 622 |
| 3 | `SM_Cube_1x1` | 196 |
| 4 | `SM_Angle_2x2` | 134 |
| 5 | `SM_Cylinder_2x2` | 93 |
| 6 | `SM_Tube_2x2` | 27 |
| 7 | `SM_Platform_2x2_R_In` | 24 |
| 8 | `SM_Wall_1x4` | 18 |
| 9 | `SM_Angle_4x4` | 16 |
| 10 | `SM_Platform_2x2_R_Out` | 12 |
| 11 | `SM_Angle_1x1_B` | 11 |
| 12 | `SM_Cylinder_4x4_B` | 5 |
| 13 | `SM_Cylinder_4x4_A` | 4 |
| 14 | `SM_Wall_Corner_1x4` | 4 |
| 15 | `SM_Sphere_2x2` | 3 |
| 16 | `SM_Angle_1x1_A` | 2 |
| 17 | `SM_Platform_2x2_H` | 1 |
| | **total** | **1869** |

Index `i` of a class array describes the actor whose placement is element `i` of the paired
`*Transform` array (pairing is inferred from the parallel arrays; equal lengths are enforced).
The mesh names follow the UE block convention (`SM_<shape>_<size>[_A|_B|_In|_Out|_H]`); their
gameplay meaning is inferred from the names only.

### 9.4 Transform arrays

All four `*Transform` records are top-level `Array<Struct>` values with `Transform` elements:

```
u32 count
struct-array header (§4.4): inner_name = record name, type_first "StructProperty",
    inner_size = 253 * count, index 0, struct_name "Transform", 16 zero GUID bytes, flag 0
count × 253-byte Transform tag list (§4.5)
```

The header size differs only in the length of `inner_name`:

| record | `inner_name` length field | header bytes | value bytes (n elements) | corpus elements | empty files |
|---|---|---|---|---|---|
| `ObjectsTransform` | 17 (`"ObjectsTransform\0"`) | 79 | 83 + 253n | 1869 total, 3..154/file | 0 |
| `InvisibleWallsTransform` | 24 (`"InvisibleWallsTransform\0"`) | 86 | 90 + 253n | 293 total, 0..72/file | 12 |
| `AISpawnPointsTransform` | 23 (`"AISpawnPointsTransform\0"`) | 85 | 89 + 253n | 11748 total, 1..1887/file | 0 |
| `PSpawnPointsTransform` | 22 (`"PSpawnPointsTransform\0"`) | 84 | 88 + 253n | 44 total, always 1/file | 0 |

Element component ranges across the whole corpus (f32; Rotation is a quaternion `(x, y, z, w)`
stored as `Quat`, Translation is `(x, y, z)` in UE units (cm), Scale is `(x, y, z)` factors)
[confirmed]:

| record | Rotation (x,y,z,w) min .. max | Translation (x,y,z) min .. max | Scale (x,y,z) min .. max | frequent scales |
|---|---|---|---|---|
| `ObjectsTransform` | (-1.0, -1.0, -1.0, -0.271) .. (1.0, 1.0, 1.0, 1.0) | (-4671.069, -5300.0, 0.0) .. (5300.0, 3535.535, 3600.0) | (0.1, 0.1, 0.04) .. (64.0, 64.0, 48.0) | 186 distinct; (1,1,1)×1100, (1,2,1)×38, (1,0.5,8)×36, (0.5,1,8)×36 |
| `InvisibleWallsTransform` | (-0.707, -0.707, -1.0, 0.0) .. (0.707, 0.707, 1.0, 1.0) | (-2600.0, -4300.0, 100.0) .. (4300.0, 2350.0, 2100.0) | (0.0, 0.2, 0.25) .. (65.75, 54.0, 17.25) | 59 distinct; (1,2,8)×72, (0.25,3,10)×53, (1,1,7.5)×36, (2.5,16.25,1)×8 |
| `AISpawnPointsTransform` | (-1.0, -0.342, -1.0, 0.0) .. (1.0, 0.707, 1.0, 1.0) | (-1500.0, -2700.0, 150.0) .. (3050.0, 1600.0, 3790.0) | always (0.2, 0.2, 0.2) | 1 distinct ×11748 |
| `PSpawnPointsTransform` | (-0.0, 0.0, -1.0, 0.0) .. (-0.0, 0.0, 0.707, 1.0) | (-1600.0, -2700.0, 150.0) .. (2700.0, 1750.0, 3525.0) | always (0.2, 0.2, 0.2) | 1 distinct ×44 |

- Spawn blocks always carry scale `(0.2, 0.2, 0.2)` [confirmed]; `InvisibleWallsTransform` carries
  the block dimensions as large non-uniform scales (up to 65.75 × 54 × 17.25) [confirmed].
- AI spawn-player placement [code]: the spawner consumes the `AISpawnPointsTransform` element as
  the bot's `GroundPoint`; Z handling depends on the bot profile's `KeepSpawnHeightFromGround?` /
  `SpawnInAir?` flags and `CapsuleHeightMin` (§6.3 and `docs/aimbeast-semantics.md`). Exact
  gameplay formulas are outside the file format.

### 9.5 `Jump_Pad_Struct` (`JumpPads`)

Value layout (§4.4): `u32 count`, 77-byte header (`inner_name = "JumpPads"`, `type_first =
"StructProperty"`, `inner_size` = total element bytes, `index = 0`, `struct_name =
"Jump_Pad_Struct"`, GUID `74 7a 38 5d b8 22 39 44 b9 9e a7 3e 71 8b 7d 38`, flag 0), then
`count` tag-list elements. With `count = 0` the value is the 81-byte empty header shown in §4.4.

Corpus: present in all 44 files; 42 empty. The only non-empty arrays are
`3535368254\pressure v3.map` and `3535622942\PRESSURE.map`, each with 135 elements (270 total).
Both files have a 181859-byte payload and 2 chunks. The separately named
`3667140196\pressure v3.map` (593497-byte payload, 5 chunks, the largest map) has 0 jump pads.
Element 0 of `3535368254\pressure v3.map` starts at payload offset 22542 (0x580e); the record's
value starts at 22461, and its 81-byte header ends at 22542.

Element schema (tags in serialization order; observation column aggregates all 270 elements):

| # | tag field name | type | value layout | observed in corpus | meaning |
|---|---|---|---|---|---|
| 0 | `Transform_2_838FEC674885AD481EF67B97882E9264` | StructProperty | struct Transform, 253 B | 270 elems; quat components ≈ [-0.82, 0.79]; translation X -1246.8..1225.0, Y -966.2..966.2, Z 468.8..1931.2; scale (1,1,1)×126, (0.1,0.1,1)×144 | Placement Transform (Rotation/Translation/Scale3D). |
| 1 | `ShowinGame?_5_1E1F38194B7E264B843CEBAFC53C12F6` | BoolProperty | size 0; 1 value byte before has_guid byte | 0×270 (always false) | Show jump pad in game. |
| 2 | `MinHeight_8_57EF6FCC471720C46A6AD5966C553CBC` | FloatProperty | size 4; f32 | 1200.0×126, 1800.0×144 | Minimum launch height. |
| 3 | `MaxHeight_10_DF79E01744D1CB3544A8F0BC0B3E8BBE` | FloatProperty | size 4; f32 | 1200.0×126, 1800.0×144 | Maximum launch height. |
| 4 | `MinAngleX_12_BA7EC7DE41A39D764FF647AA168E6D5C` | FloatProperty | size 4; f32 | 0.0×270 | Min launch angle around X (degrees). |
| 5 | `MaxAngleX_14_F2F176A848A5E25766001BAF23DA8AE2` | FloatProperty | size 4; f32 | 0.0×270 | Max launch angle around X (degrees). |
| 6 | `MinAngleY_16_8F58FBDB44FE869629132EB2E6967E0D` | FloatProperty | size 4; f32 | 0.0×270 | Min launch angle around Y (degrees). |
| 7 | `MaxAngleY_18_3042FA36495CD7864E821ABCD0654EE1` | FloatProperty | size 4; f32 | 0.0×270 | Max launch angle around Y (degrees). |
| 8 | `DirectionX_20_AAC3136F4D232D1CC991B1A44535EE29` | FloatProperty | size 4; f32 | 0.0×270 | Launch direction X. |
| 9 | `DirectionY_22_4C26269C45CC53876BF5EC8E162F9C5A` | FloatProperty | size 4; f32 | 0.0×270 | Launch direction Y. |
| 10 | `DirectionZ_24_CA3C664B4563D457F6C840B718BBD81C` | FloatProperty | size 4; f32 | 0.0×270 | Launch direction Z. |

Every tag has a fixed size, so a complete JumpPad element is always 1178 bytes (11 tags + `None`):

| tag (prefix) | bytes | offset in element 0 |
|---|---|---|
| `Transform_2_…` | 360 | 0x000 |
| `ShowinGame?_5_…` | 78 | 0x168 |
| `MinHeight_8_…` | 80 | 0x1b6 |
| `MaxHeight_10_…` | 81 | 0x206 |
| `MinAngleX_12_…` | 81 | 0x257 |
| `MaxAngleX_14_…` | 81 | 0x2a8 |
| `MinAngleY_16_…` | 81 | 0x2f9 |
| `MaxAngleY_18_…` | 81 | 0x34a |
| `DirectionX_20_…` | 82 | 0x39b |
| `DirectionY_22_…` | 82 | 0x3ed |
| `DirectionZ_24_…` | 82 | 0x43f |
| `None` | 9 | 0x491 |
| **total** | **1178** | end 0x49a |

- `Transform_2_<guid>`: `StructProperty`, `struct_name = "Transform"`, `size = 253`, index 0,
  zero GUID, flag 0, then the standard 253-byte Transform tag list (360 bytes total). Inside the
  nested list, `Rotation` starts at +0x06b (82 B), `Translation` at +0x0bd (83 B), `Scale3D` at
  +0x110 (79 B), `None` at +0x15f (9 B).
- `ShowinGame?_5_<guid>`: `BoolProperty`, `size = 0`, value byte then has-guid byte. Note the
  property name uses `ShowinGame?` (lowercase `inG`), unlike the Teleporter's `ShowInGame`.
- The other nine tags are `FloatProperty`, `size = 4`, `has_guid = 0`, f32.
- **Run in the interpreter:** the pad gives the speed "up, turned by `DirectionX` (roll), `DirectionY` (pitch) and
  `DirectionZ` (yaw) in degrees, then like the pad", times a random number from `MinHeight` to `MaxHeight` in cm/s.
  Bodies touch a box of 96 x 96 x 13.2 cm whose middle is 10 cm above the place (C-041 in `porting-followup.md`).
- Corpus values: `ShowinGame?` is false in all 270 elements; `MinHeight == MaxHeight` in every
  element, 1200.0 ×126 and 1800.0 ×144; all four angle fields and all three direction fields are
  0.0 ×270. Scale is `(1,1,1)` ×126 and `(0.1,0.1,1)` ×144. The counts match the two height
  values exactly, suggesting 1200.0 pairs with `(1,1,1)` and 1800.0 with `(0.1,0.1,1)` [inferred
  correlation; not tested pairwise by the validator]. Rotation quat components span
  -0.819..0.793 (198..208 distinct values per component), Translation spans X -1246.79..1225.0,
  Y -966.21..966.21, Z 468.84..1931.16 (all distinct per axis). Only these 270 samples exist, so
  the angle/direction fields are never exercised with non-zero values.

Worked element (`3535368254\pressure v3.map`, payload offset 22542, first 0x170 bytes; the
remaining 906 bytes are the nine scalar tags and the final `None`):

```
+0000  2d 00 00 00 54 72 61 6e 73 66 6f 72 6d 5f 32 5f
+0010  38 33 38 46 45 43 36 37 34 38 38 35 41 44 34 38
+0020  31 45 46 36 37 42 39 37 38 38 32 45 39 32 36 34
+0030  00 0f 00 00 00 53 74 72 75 63 74 50 72 6f 70 65
+0040  72 74 79 00 fd 00 00 00 00 00 00 00 0a 00 00 00
+0050  54 72 61 6e 73 66 6f 72 6d 00 00 00 00 00 00 00
+0060  00 00 00 00 00 00 00 00 00 00 00 09 00 00 00 52
+0070  6f 74 61 74 69 6f 6e 00 0f 00 00 00 53 74 72 75
+0080  63 74 50 72 6f 70 65 72 74 79 00 10 00 00 00 00
+0090  00 00 00 05 00 00 00 51 75 61 74 00 00 00 00 00
+00a0  00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 30
+00b0  34 f3 04 35 bf 00 00 60 34 f2 04 35 3f 0c 00 00
+00c0  00 54 72 61 6e 73 6c 61 74 69 6f 6e 00 0f 00 00
+00d0  00 53 74 72 75 63 74 50 72 6f 70 65 72 74 79 00
+00e0  0c 00 00 00 00 00 00 00 07 00 00 00 56 65 63 74
+00f0  6f 72 00 00 00 00 00 00 00 00 00 00 00 00 00 00
+0100  00 00 00 00 00 20 99 44 72 9e aa b9 00 00 96 44
+0110  08 00 00 00 53 63 61 6c 65 33 44 00 0f 00 00 00
+0120  53 74 72 75 63 74 50 72 6f 70 65 72 74 79 00 0c
+0130  00 00 00 00 00 00 00 07 00 00 00 56 65 63 74 6f
+0140  72 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00
+0150  00 00 00 00 00 80 3f 00 00 80 3f 00 00 80 3f 05
+0160  00 00 00 4e 6f 6e 65 00 2f 00 00 00 53 68 6f 77
```

Byte walk:

- +0x000: name FString len 45 (`2d 00 00 00`) = `"Transform_2_838FEC674885AD481EF67B97882E9264\0"`
  (0x000..0x030).
- +0x031: type FString len 15 (`0f 00 00 00`) = `"StructProperty\0"` (0x035..0x043).
- +0x044: `size = fd 00 00 00` (253); +0x048 index `00 00 00 00`.
- +0x04c: struct_name len 10 = `"Transform\0"` (0x050..0x059); +0x05a..0x069 16 zero GUID bytes;
  +0x06a flag `00`.
- +0x06b..0x167: nested tag list:
  `Rotation` StructProperty `Quat` size 16 — body at 0x0ad..0x0bc
  `00 00 30 34 f3 04 35 bf 00 00 60 34 f2 04 35 3f` = quat (≈0.0, -0.707107, ≈0.0, 0.707107);
  `Translation` StructProperty `Vector` size 12 — body at 0x104..0x10f
  `00 20 99 44 72 9e aa b9 00 00 96 44` = (1225.0, -0.000325, 1200.0);
  `Scale3D` StructProperty `Vector` size 12 — body at 0x153..0x15e `00 00 80 3f` ×3 = (1,1,1);
  `None` at 0x15f..0x167 = `05 00 00 00 4e 6f 6e 65 00`.
- +0x168: next tag name len 47 (`2f 00 00 00`) begins `"ShowinGame?_5_..."`, confirming the
  Transform tag length 360.

Element 0 scalar values: `ShowinGame?` false; `MinHeight` 1200.0; `MaxHeight` 1200.0; `MinAngleX`,
`MaxAngleX`, `MinAngleY`, `MaxAngleY`, `DirectionX`, `DirectionY`, `DirectionZ` all 0.0. Element 1
has `MinHeight = MaxHeight = 1800.0`.

### 9.6 `Teleporter_Struct` (`Teleporters`)

Value layout: `u32 count`, 82-byte header (`inner_name = "Teleporters"`, `type_first =
"StructProperty"`, `inner_size` = total element bytes, `index = 0`, `struct_name =
"Teleporter_Struct"`, GUID `fb 23 f4 de 89 e3 63 48 a2 d4 69 62 a5 f8 4e 33`, flag 0), then
`count` tag-list elements. With `count = 0` the value is the 86-byte empty header.

Corpus: present in all 44 files; 43 empty. A single element exists in
`3561470921\APEXField.map` (payload 10804 bytes, engine 4.27.2, 14 records). The `Teleporters`
value starts at payload offset 9582; its 86-byte header ends at 9668 (0x25c4), where the 959-byte
element begins.

Element schema (tags in serialization order; observation column is the single element):

| # | tag field name | type | value layout | observed in corpus | meaning |
|---|---|---|---|---|---|
| 0 | `Transform_41_EA3AD2F14D8AFBF66B3664B69AAE6BF8` | StructProperty | struct Transform, 253 B | 1 elem: rot (0,0,0,1), trans (1878,0,1530), scale (0.95,0.08,0.58) | Placement Transform (Rotation/Translation/Scale3D). |
| 1 | `ShowInGame_22_AC115820445E2329647E11A272F8D8CF` | BoolProperty | size 0; 1 value byte before has_guid byte | 1×1 (true) | Show teleporter in game. |
| 2 | `ResetVelocity_24_A44393394D41DB6073DB688997FDDA24` | BoolProperty | size 0; 1 value byte before has_guid byte | 0×1 (false) | Reset player velocity on teleport. |
| 3 | `RandomizeOutIds_26_75E7E1704AEA0063732C8988B6AE57BD` | BoolProperty | size 0; 1 value byte before has_guid byte | 0×1 (false) | Pick a random destination among OutIDs. |
| 4 | `ResetRotation_43_C1E7CBCF4796FF810993B9A871B5A30B` | BoolProperty | size 0; 1 value byte before has_guid byte | 1×1 (true) | Reset player rotation on teleport. |
| 5 | `ID_29_35E044484BDD8813063BB0BE3A80E944` | IntProperty | size 4; i32 | 1×1 | Teleporter id. |
| 6 | `OutIDs_35_FFF1EA614422E69651C6E59F1ACBE2E2` | ArrayProperty | Array<IntProperty> | count 0 (size 4, four zero bytes) | Destination teleporter ids; tag body is ArrayProperty(IntProperty). |
| 7 | `OutWeights_38_0E51E19D4488CABBDEEC5D9D4E254B56` | ArrayProperty | Array<FloatProperty> | count 0 (size 4, four zero bytes) | Destination selection weights; tag body is ArrayProperty(FloatProperty). |

| tag (prefix) | bytes | offset in element |
|---|---|---|
| `Transform_41_…` | 361 | 0x000 |
| `ShowInGame_22_…` | 78 | 0x169 |
| `ResetVelocity_24_…` | 81 | 0x1b7 |
| `RandomizeOutIds_26_…` | 83 | 0x208 |
| `ResetRotation_43_…` | 81 | 0x25b |
| `ID_29_…` | 72 | 0x2ac |
| `OutIDs_35_…` | 94 | 0x2f4 |
| `OutWeights_38_…` | 100 | 0x352 |
| `None` | 9 | 0x3b6 |
| **total** | **959** | end 0x3bf |

- `Transform_41_<guid>`: `StructProperty`, `struct_name = "Transform"`, `size = 253`; nested list
  values: Rotation Quat (0.0, 0.0, 0.0, 1.0), Translation (1878.0, 0.0, 1530.0), Scale3D
  (0.94999999, 0.079999998, 0.57999998) — displayed as (0.95, 0.08, 0.58).
- `ShowInGame_22_<guid>` true, `ResetVelocity_24_...` false, `RandomizeOutIds_26_...` false,
  `ResetRotation_43_...` true. BoolProperty tags: size 0, value byte, has-guid byte (`01 00` for
  true, `00 00` for false).
- `ID_29_<guid>`: `IntProperty`, size 4, has_guid 0, i32 = 1.
- `OutIDs_35_<guid>`: `ArrayProperty`, inner_type `IntProperty`, size 4, body = u32 count 0.
- `OutWeights_38_<guid>`: `ArrayProperty`, inner_type `FloatProperty`, size 4, body = u32 count 0.
- **Run in the interpreter:** whoever touches the box of 15 x 100 x 200 cm above the place gets to the teleporter
  whose number is in `OutIDs`, and an empty list does nothing. The numbers count the teleporters from 1
  (C-041 in `porting-followup.md`).
- The numbered GUID suffixes are not in ascending order in the serialized tag order
  (`Transform_41`, `ShowInGame_22`, `ResetVelocity_24`, `RandomizeOutIds_26`, `ResetRotation_43`,
  `ID_29`, `OutIDs_35`, `OutWeights_38`). Keep the serialized order shown in the table; the
  numbers are Blueprint property ids, not an ordering key [confirmed on this one sample; no other
  Teleporter elements exist in the corpus].

`Teleporters` header + start of its element in `APEXField.map` (value offset 9582; header is
0x00..0x55, element starts at 0x56 with the len 46 `Transform_41_...` name):

```
0000  01 00 00 00 0c 00 00 00 54 65 6c 65 70 6f 72 74
0010  65 72 73 00 0f 00 00 00 53 74 72 75 63 74 50 72
0020  6f 70 65 72 74 79 00 bf 03 00 00 00 00 00 00 12
0030  00 00 00 54 65 6c 65 70 6f 72 74 65 72 5f 53 74
0040  72 75 63 74 00 fb 23 f4 de 89 e3 63 48 a2 d4 69
0050  62 a5 f8 4e 33 00 2e 00 00 00 54 72 61 6e 73 66
```

### 9.7 `Container_Struct` (`Containers`)

Value layout: `u32 count`, 80-byte header (`inner_name = "Containers"`, `type_first =
"StructProperty"`, `inner_size`, `index = 0`, `struct_name = "Container_Struct"`, GUID
`f5 9a 47 23 07 7d 7e 4e 94 60 9e b5 a2 1c 2d 4a`, flag 0), then `count` tag-list elements.
With `count = 0` the value is 84 bytes.

Corpus: the record exists only in the 14-record variant and is empty in the 34 maps that this document was first
written for. Four Workshop maps read on 2026-12-28 have elements: `FMSS CLOSE.map` has 1, and three
copies of `BIRDSWITCH.map` have 2 each. All 24 tags of the Blueprint layout are in each element, in
this order, and the files come out the same to the byte when written again.

The lists `Locations`, `Rotations` and `Scales` hold structs without fields: after the header of the
list, each item is only its numbers. A `Vector` has X, Y and Z, and a `Rotator` pitch, yaw and roll,
each as f32. That is 12 bytes for an item. The order in a `Rotator` is that of Unreal Engine 4
**[inferred]**, because all known ones are zero.

Element tag schema:

| # | tag field name | type | value layout | observed in corpus | meaning |
|---|---|---|---|---|---|
| 0 | `Transform_69_444A06D948B559B80983CC9AD160E5F1` | StructProperty | struct Transform, 253 B | 4 maps | Placement Transform (Rotation/Translation/Scale3D). |
| 1 | `BlockIndex_26_57EF6FCC471720C46A6AD5966C553CBC` | IntProperty | size 4; i32 | 4 maps | Container block index. |
| 2 | `ShowinGame?_5_1E1F38194B7E264B843CEBAFC53C12F6` | BoolProperty | size 0; 1 value byte before has_guid byte | 4 maps | Show container in game. |
| 3 | `EventTrigger_29_98F134434A1548476B466D8BB4C7C35D` | StrProperty | size = FString bytes | 4 maps | Container event trigger string. |
| 4 | `EventChance_32_3004C0394137F7059F6ADDBC312CC787` | FloatProperty | size 4; f32 | 4 maps | Container event chance. |
| 5 | `EventTimer_34_74E4823847AFDFD283B001B99DC87FD7` | FloatProperty | size 4; f32 | 4 maps | Container event timer (s). |
| 6 | `EventTriggered_38_86050C644D5367B0163105982B9ABABD` | StrProperty | size = FString bytes | 4 maps | Container event effect string. |
| 7 | `TransformsAmount_41_EEC40C574BBF725FC34838A1342B2E2F` | IntProperty | size 4; i32 | 4 maps | Number of keyframe transforms. |
| 8 | `Locations_84_DD51EB474C3F82414D3F6780FB8B71C3` | ArrayProperty | Array<StructProperty:Vector> | 4 maps | Keyframe locations. |
| 9 | `Rotations_86_526E963E4B905EA05E347DAA37A46ECC` | ArrayProperty | Array<StructProperty:Rotator> | 4 maps | Keyframe rotations. |
| 10 | `Scales_83_8E8FD2844124E81E70BCD5B61D6E3105` | ArrayProperty | Array<StructProperty:Vector> | 4 maps | Keyframe scales. |
| 11 | `OnTransformsEndCycle_50_1FA9C190438343A6AA9CCEBEBAD85BD1` | StrProperty | size = FString bytes | 4 maps | Behaviour when the transform cycle ends. |
| 12 | `RandomizeTransformsCycle?_54_2649443E48ADA992D797559904614F13` | BoolProperty | size 0; 1 value byte before has_guid byte | 4 maps | Randomize transform cycle order. |
| 13 | `TransformsInterpolationSpeed_57_3CED9C314C8FC93F204545ABF10169B2` | FloatProperty | size 4; f32 | 4 maps | Transform interpolation speed. |
| 14 | `DisableCollisionsOnHide?_60_B4E5AF8F4E0D001F09908E9B2DE96847` | BoolProperty | size 0; 1 value byte before has_guid byte | 4 maps | Disable collisions while hidden. |
| 15 | `HideWeight_65_DA1A4DAC44F3CC49A146239EA5BC19AD` | FloatProperty | size 4; f32 | 4 maps | Weight for hide selection. |
| 16 | `UnhideWeight_66_2B19F8E7435F4540EA05C2A9C283D17C` | FloatProperty | size 4; f32 | 4 maps | Weight for unhide selection. |
| 17 | `KillsRequired_72_6B2C1EAD4607682E8D4BD78113A49AF4` | IntProperty | size 4; i32 | 4 maps | Kills required to trigger. |
| 18 | `SessionTimeRequired_74_61B4739B4B648C279DA09D9449DD610E` | IntProperty | size 4; i32 | 4 maps | Session time required (s) to trigger. |
| 19 | `EaseFunction_90_2D5510F048452ADD5BD7138EA3C37C57` | ByteProperty | size = FString bytes (ByteProperty enum literal, such as `EEasingFunc::Linear`) | 4 maps | Easing function (ByteProperty enum). |
| 20 | `EaseBlendExp_94_8FDEC6814784543D4603F8A11192C66D` | FloatProperty | size 4; f32 | 4 maps | Easing blend exponent. |
| 21 | `EaseSteps_96_C158E6104FB6C78492C9B881DFD32830` | IntProperty | size 4; i32 | 4 maps | Easing steps. |
| 22 | `InitialStartDelay_99_EE63FFE0437DDAB12A6A6B8A65B67F51` | FloatProperty | size 4; f32 | 4 maps | Initial start delay (s). |
| 23 | `SessionTimeLessMore_102_8B854F9D41D1A2C009F731823D09C863` | StrProperty | size = FString bytes | 4 maps | Session-time comparison mode. |

Empty value in `APEXField.map` (payload offset 10650, 84 bytes):

```
0000  00 00 00 00 0b 00 00 00 43 6f 6e 74 61 69 6e 65
0010  72 73 00 0f 00 00 00 53 74 72 75 63 74 50 72 6f
0020  70 65 72 74 79 00 00 00 00 00 00 00 00 00 11 00
0030  00 00 43 6f 6e 74 61 69 6e 65 72 5f 53 74 72 75
0040  63 74 00 f5 9a 47 23 07 7d 7e 4e 94 60 9e b5 a2
0050  1c 2d 4a 00
```

If a populated container element is later observed, the per-tag encoding should follow the
generic tag rules of §4.5 (Bool 2-byte payload with size 0, Float/Int flag + 4 bytes, Str/Byte
flag + FString, ArrayProperty inner_type + flag + count + items, Transform wrapper with 253-byte
body); those specific cases (Str, Byte, non-empty scalar Array, struct-inner Array for
`Locations`/`Rotations`/`Scales`) are never exercised by the installed corpus and are listed in
§11.

### 9.8 `Image_Block_Settings` (`Image Planes`)

Canonical field #12 (`"Image Planes"`, note the space and capital P), type
`AS:Image_Block_Settings`. It is present in the class layout but never serialized in any of the
44 installed maps. Its struct-array GUID, `inner_size` and element encoding are **unresolved**; if
it followed the empty-header pattern with `inner_name = "Image Planes"` (len 13) and
`struct_name = "Image_Block_Settings"` (len 21), the empty value would be 4 + 86 = 90 bytes
[inferred, not observed]. A writer should keep the record absent, matching every installed map.

Element tag schema (2 tags from the class layout; nothing observed):

| # | tag field name | type | value layout | observed in corpus | meaning |
|---|---|---|---|---|---|
| 0 | `Transform_6_0A7E11564FA1A33CB5CFB49A8907B44A` | StructProperty | struct Transform, 253 B | never observed | Placement Transform (Rotation/Translation/Scale3D). |
| 1 | `ImageBytes_3_E7D9017F466B78A7BCA2A5818AB4F757` | ArrayProperty | Array<ByteProperty> | never observed | Image data; tag body would be ArrayProperty(ByteProperty). |

### 9.9 `AISpawnPointsGroups` and `LastEdited`

- `AISpawnPointsGroups` (`AI`): length always equals `AISpawnPoints` length; 11748 values total,
  1..1887 per file. Distinct values are exactly 1..23 [confirmed], distributed as
  `1×9703, 2×322, 3×281, 4×128, 5×107, 7×91, 8×91, 19×90, 18×90, 14×90, 13×90, 9×71, 10×71,
  20×70, 21×70, 16×70, 15×70, 11×51, 22×50, 17×50, 6×31, 12×31, 23×30`. Element `i` is the
  group id of `AISpawnPoints[i]` / `AISpawnPointsTransform[i]`; `AI_Spawner.GetNextSpawnPoint(GroupID)`
  matches against scenario bot groups [code, `docs/aimbeast-semantics.md`].
- `LastEdited` (`S`): 33 distinct non-empty strings across 44 files, all formatted `DD/MM/YYYY`;
  earliest `23/04/2021`, latest `24/02/2026`; most frequent `27/12/2021`×5, `21/09/2021`×3, then
  several values ×2. The date format is an observation, not enforced by the validator (only
  non-empty is enforced); copying a `DD/MM/YYYY` string is recommended.
- Size extremes [confirmed]: the smallest map file is 689 bytes (`template.map`, payload 2910);
  the largest is 50420 bytes (`3667140196\pressure v3.map`, payload 593497, 5 chunks). The largest
  per-file element counts are 1887 `AISpawnPoints` / transforms / groups and 154 `Objects`.
  Exactly one file has a non-empty `Teleporters` (1 element) and two files have non-empty
  `JumpPads` (135 elements each).

### 9.10 Worked example: `template.map` (13-record variant)

File `...\Aimbeast\Trainer\Maps\template.map`, 689 bytes = 48-byte chunk header + 641-byte zlib
stream. Chunk fields: `magic = 0x9E2A83C1`, `chunk_size = 0x20000`, `comp_size = 641`,
`uncomp_size = 2910`, both duplicate size fields equal. Payload = 2910 bytes (one chunk); engine
4.26.1.

Payload header (100 bytes, 0x00..0x63): `total_minus4 = 2906`, `unk7 = 7`, `ue4_version = 522`,
`4.26.1`, `changelist = 0`, `branch = "++UE4+Release-4.26"` (len 19), `zero32 = 0`, `one8 = 1`,
`class_path = "/Game/Aimbeast/SGOs/Map.Map_C"` (len 30), `end_marker = 2902`, `count = 13`,
`hdr_end = 100` (0x64).

Payload start (header 0x00..0x63; record 0 begins at 0x64, so the last row crosses the boundary):

```
0000  5a 0b 00 00 07 00 00 00 0a 02 00 00 04 00 1a 00
0010  01 00 00 00 00 00 13 00 00 00 2b 2b 55 45 34 2b
0020  52 65 6c 65 61 73 65 2d 34 2e 32 36 00 00 00 00
0030  00 01 1e 00 00 00 2f 47 61 6d 65 2f 41 69 6d 62
0040  65 61 73 74 2f 53 47 4f 73 2f 4d 61 70 2e 4d 61
0050  70 5f 43 00 56 0b 00 00 00 00 00 00 0d 00 00 00
0060  00 00 00 00 08 00 00 00 4f 62 6a 65 63 74 73 00
```

| rec | canonical # | name | type | name_start | P | val_start | val_end | value |
|---|---|---|---|---|---|---|---|---|
| 0 | 0 | `Objects` | AC | 100 | 388 | 120 | 392 | count 4, 4 × `SM_Platform_4x4` (272 B) |
| 1 | 1 | `ObjectsTransform` | AS:Transform | 392 | 1512 | 421 | 1516 | count 4 (1095 B; `inner_size` 1012) |
| 2 | 2 | `InvisibleWalls` | AC | 1516 | 1543 | 1543 | 1547 | count 0 |
| 3 | 3 | `InvisibleWallsTransform` | AS:Transform | 1547 | 1669 | 1583 | 1673 | count 0 (90 B) |
| 4 | 4 | `AISpawnPoints` | AC | 1673 | 1752 | 1699 | 1756 | count 1: `AI_Spawn` (57 B) |
| 5 | 5 | `AISpawnPointsTransform` | AS:Transform | 1756 | 2129 | 1791 | 2133 | count 1 (342 B) |
| 6 | 6 | `AISpawnPointsGroups` | AI | 2133 | 2169 | 2165 | 2173 | `[1]` (8 B) |
| 7 | 7 | `PSpawnPoints` | AC | 2173 | 2249 | 2198 | 2253 | count 1: `P_Spawn` (55 B) |
| 8 | 8 | `PSpawnPointsTransform` | AS:Transform | 2253 | 2624 | 2287 | 2628 | count 1 (341 B) |
| 9 | 9 | `JumpPads` | AS:Jump_Pad_Struct | 2628 | 2726 | 2649 | 2730 | count 0 (81 B, §4.4) |
| 10 | 10 | `Teleporters` | AS:Teleporter_Struct | 2730 | 2836 | 2754 | 2840 | count 0 (86 B) |
| 11 | 13 | `LastEdited` | S | 2840 | 2874 | 2863 | 2878 | `"23/04/2021"` (15 B) |
| 12 | 14 | `GameVersion` | F | 2878 | 2902 | 2902 | 2906 | 1.0 |

Notes:

- For records 0..11, the next record's `name_start` equals the current `P + 4`; for 1-byte
  values that rule would put `P` before the value byte (§4.2), but this file has no bool records.
- `Objects` value: `04 00 00 00` (count 4) then four copies of `3f 00 00 00` (len 63) + the
  63-byte string `"/Game/Aimbeast/Editor/Blocks/SM_Platform_4x4.SM_Platform_4x4_C\0"` (272 bytes
  total). `ObjectsTransform` begins `04 00 00 00 11 00 00 00 4f 62 6a 65 63 74 73 54 ...` (count 4,
  `inner_name` len 17).
- `LastEdited` record: name len 11 (`0b 00 00 00` + `"LastEdited\0"`, 15 bytes) at 2840..2854,
  `P = 2874` at 2855..2862, value len 11 (`0b 00 00 00` + `"23/04/2021\0"`) at 2863..2877.
- Tail from 2878 (0x0b3e) to end of payload (32 bytes = `GameVersion` record + 4-byte tail):

```
0b3e  0c 00 00 00 47 61 6d 65 56 65 72 73 69 6f 6e 00
0b4e  56 0b 00 00 00 00 00 00 00 00 80 3f 00 00 00 00
```

`GameVersion` name len 12 at 0x0b3e..0x0b4d (`"GameVersion\0"`), `P = 0x0b56 = 2902` at
0x0b4e..0x0b55 (equals `end_marker`), f32 `00 00 80 3f` = 1.0 at 0x0b56..0x0b59, then the
4-byte zero tail at 0x0b5a..0x0b5d (2906..2909).

---

## 10. Validation tool and corpus result

`scripts/check_aimbeast_sgo.py` is a stdlib-only Python 3 validator. It scans the installed game
and workshop directories recursively for `.bot`, `.char`, `.weap` and `.map` files, decodes and
validates every file against the schema in this document, re-encodes the payload from the parsed
model, rebuilds the container and prints per-type counts and failures.

### 10.1 Usage

```
python scripts/check_aimbeast_sgo.py [-h] [--verbose] [--json OUT] [paths ...]
```

- `paths`: zero or more files or directories. Default:
  `C:\Program Files (x86)\Steam\steamapps\common\Aimbeast\Aimbeast\Trainer` and
  `C:\Program Files (x86)\Steam\steamapps\workshop\content\1100990`. Directories are walked
  recursively; the extension match is case-insensitive. A path that does not exist is reported as
  missing and makes the run fail.
- `--verbose`: also print one `PASS <path>` or `FAIL <path>: <error>` line per file.
- `--json OUT`: write the summary as JSON to `OUT` (`-` prints the JSON to stdout instead of the
  text report).
- Output: one block per extension in the order `.bot`, `.char`, `.weap`, `.map`. Paths under the
  game directory count as `game`, under the workshop directory as `ws`, anything else as `other`.
  Per type it reports files, unique file contents and unique payloads (SHA-256), engine versions,
  record-count variants, chunk-count histogram, maximum payload size, and the pass line
  `PASS n/n structural+roundtrip; fresh-zlib compressed bytes identical k/n`.
- Exit code: 0 when all discovered files pass, 1 when any path is missing or any file fails.

### 10.2 What each file is checked for

1. **Container decode (§2)**: magic, `chunk_size` non-zero and constant across the file, duplicated
   size fields equal, contiguous 48-byte-header + zlib-stream framing to EOF, zlib inflate,
   inflated length equals `uncomp_size`, every non-final chunk inflates to exactly `chunk_size`
   (131072 in all installed files), last chunk does not exceed `chunk_size`.
2. **Payload header (§3)**: `unk7 == 7`, `ue4_version == 522`, `changelist == 0`, `zero32 == 0`,
   `one8 == 1`, `(major, minor, patch, branch)` in {(4.26.1, `++UE4+Release-4.26`),
   (4.27.2, `++UE4+Release-4.27`)}, `class_path` equals the extension's expected
   `/Game/Aimbeast/SGOs/...` path, header end offset equals 100/112/106/100, `total_minus4 ==
   payload_len - 4`, `end_marker == payload_len - 8`.
3. **Record framing and order (§4.2, §6–§9)**: for every record `P == value_end - 4` and the next
   record starts at `P + 4`; `GameVersion` is present and last with `P == end_marker`; the 4-byte
   tail is all zero; the total file-level `count` matches; record names are unique, in canonical
   order, with a known per-type variant and no missing required field; type codes match the
   per-type schema; `GameVersion` values are plain f32.
4. **Values and tags (§4.3–§4.5)**: FStrings (i32 length: positive = bytes + NUL, 0 = empty,
   negative = UTF-16LE code units), scalar payload sizes, enum-literal strings for `E` records,
   `Array<Struct>` headers (`inner_size == sum of element bytes`, zero `index`, expected
   `struct_name`, fixed GUID per struct, zero `flag`), tag lists terminated by `None`, tag payload
   rules per property type (size and payload layout, Bool 2-byte payload with size 0, Transform
   wrapper size 253, nested struct names), Transform 253-byte layout with `Rotation`,
   `Translation`, `Scale3D`.
5. **Map consistency (§9.1, §9.5–§9.7)**: paired class/transform array lengths, `AISpawnPointsGroups`
   length, `PSpawnPoints` length 1, non-empty `LastEdited`, `/Game/` prefix on every class path,
   per-tag schema checks on non-empty JumpPad, Teleporter and Container elements (only JumpPad
   and Teleporter are exercised by the corpus), and rejection of a non-empty `RecoilPattern`
   (`.weap`), whose element schema is unresolved.
6. **Payload round-trip**: `encode_payload` rebuilds the complete payload from the typed model
   (recomputing `P`, `end_marker`, `total_minus4`, `count` and each tag size) and compares it
   byte-for-byte with the original payload; a mismatch reports the first differing offset.
7. **Container rebuild**: the payload is recompressed with Python's fresh default zlib
   (`zlib.compress(chunk, 6)`, `chunk_size = 0x20000`) and re-wrapped; the rebuilt container must
   inflate to the original payload, have the same chunk count, same `chunk_size`/`uncomp_size`
   fields and identical raw chunk framing. Whether the compressed bytes equal the originals is
   reported but not required: fresh zlib reproduces 0/225 files (§2.4).

### 10.3 Output on the installed corpus

Verbatim output of `python scripts/check_aimbeast_sgo.py` on the default paths (all 225 installed
files):

```
Aimbeast SGO validator: 225 target files
.bot  files=78 (game=3, ws=75, other=0) unique_files=72 unique_payloads=72
      engines: 4.26.1=27, 4.27.2=51
      record counts: 171=7, 180=7, 182=4, 183=19, 186=2, 203=2, 244=1, 266=8, 271=1, 276=17, 280=10
      chunks: 1=78; max payload 10180 bytes
      PASS 78/78 structural+roundtrip; fresh-zlib compressed bytes identical 0/78
.char files=44 (game=3, ws=41, other=0) unique_files=22 unique_payloads=22
      engines: 4.26.1=27, 4.27.2=17
      record counts: 29=44
      chunks: 1=44; max payload 1022 bytes
      PASS 44/44 structural+roundtrip; fresh-zlib compressed bytes identical 0/44
.weap files=59 (game=3, ws=56, other=0) unique_files=22 unique_payloads=22
      engines: 4.26.1=42, 4.27.2=17
      record counts: 45=36, 49=9, 58=2, 59=12
      chunks: 1=59; max payload 2237 bytes
      PASS 59/59 structural+roundtrip; fresh-zlib compressed bytes identical 0/59
.map  files=44 (game=3, ws=41, other=0) unique_files=38 unique_payloads=38
      engines: 4.26.1=21, 4.27.2=23
      record counts: 13=10, 14=34
      chunks: 1=33, 2=4, 3=4, 4=1, 5=2; max payload 593497 bytes
      PASS 44/44 structural+roundtrip; fresh-zlib compressed bytes identical 0/44
TOTAL: 225/225 files pass structural validation, payload round-trip and container rebuild
FAILURES: 0
```

Interpretation:

- All 225 installed files (78 bot, 44 char, 59 weap, 44 map) decode, satisfy the documented
  schema and re-encode to a payload byte-identical to the original (**225/225**). The corpus
  includes copies across game and workshop folders: 72/72 bot file contents and payloads are
  unique among 78 files, char 22/44, weap 22/59, map 38/44; every duplicate pair also passes.
- Structural fields, record orders, tag names and sizes, and value ranges used in this document
  are taken from this corpus. The validator enforces the structural rules (names, types, sizes,
  orders, allowed enum literals, pairing invariants), not the numeric ranges; ranges quoted in
  §6–§9 are corpus statistics.
- Fresh zlib compression at level 6 with default settings is byte-identical to the original
  compressed stream in **0/225** files, although it always inflates back to the exact payload and
  produces the same chunk split. Converters should therefore guarantee payload identity and a
  structurally valid container, not compressed-byte identity.

---

## 11. Unknowns and unexercised paths

Items the installed corpus does not settle. A converter for the installed game files can follow
§6–§9 and this list only matters for files produced by other tools or future game versions.

**Header constants.** `unk7 = 7`, `ue4_version = 522`, `zero32 = 0`, `one8 = 1`, the `-4` offset
in `P = value_end - 4`, `total_minus4 = payload_len - 4` and `end_marker = payload_len - 8` are
constant in all 225 files; their origin (UE save-object serialization internals) and whether the
loader checks them are unresolved. The writer should reproduce them exactly as observed.

**Zlib encoder settings.** The game's compressed bytes are not reproduced by Python zlib level 6
(0/225 identical). The exact zlib version/level/strategy and the chunking the game uses when
compressing are not identified; whether Aimbeast's loader accepts any valid zlib stream at
`chunk_size = 0x20000` (as Python's `zlib.decompress` does) is untested in-game [unresolved].
No installed file has a payload that is an exact multiple of 131072 bytes, so the framing of an
exact-multiple payload (whether a final empty chunk is legal) is unobserved.

**Fields that exist in the class layout but are never serialized in the corpus.** Bot absent
fields (§6.3) and map `Image Planes` (§9.8), but no longer the three of weapons, which newer files have (§8.3). The encodings of the others (tag names, types,
sizes, order relative to serialized fields) are unresolved; the source UAsset type is the only
evidence. Character has no absent field (§7.2). Writers should omit them, as every installed file
does.

**Unexercised value encodings (present in schema, never observed non-empty):**

- Non-empty `RecoilPattern` (`Array<StructProperty Vector2D>` in `.weap`, §8.3): the inner
  `Vector2D` struct tag layout (header fields, 8-byte body, nested tag list or raw body) was
  inferred from `Transform`/`Vector` patterns, not observed.
- `Container_Struct` elements (§9.7): the order of the numbers in a `Rotator` is not observed, because all known
  ones are zero.
- `Image_Block_Settings` elements (§9.8): `Transform` wrapper plus `ImageBytes`
  (`Array<ByteProperty>`); the empty struct-array header size (90 bytes) and GUID are inferred, not
  observed.
- Teleporter `OutIDs` / `OutWeights` arrays are always `count = 0`; the scalar `ArrayProperty`
  item encoding is inferred from the two tag headers (`inner_type` + flag + `u32 count`) and the
  generic `IntProperty`/`FloatProperty` bodies.
- Non-empty `E` enum values beyond the corpus set; the full value domain of enum literals and the
  meanings of individual values are inferred from names.
- Any FString with a negative length (UTF-16LE) and any empty FString (length 0); all installed
  strings are non-empty ASCII/Latin-1, encoded as positive length (characters + NUL).
- Non-zero tag `array_index`, non-zero GUIDs inside tag headers or struct-array headers, non-zero
  struct `flag`, and BoolProperty value bytes other than 0/1.

**CDO defaults.** Class-default dumps were captured for Bot and Weapon (default columns in
§6.3, §8.3) but not for Character or Map, so `—` in §7.2 and §9.2 means "not captured", not
"zero". A missing optional field's engine default therefore is not documented for those two types.

**Enums and semantics.** Meanings in §6–§9 marked without `[code]` are inferred from property
names and UAsset types. In particular: the `OutWeights` of a Teleporter (always empty), Container event and easing
fields, and `ImageBytes` pixel format are not verified in Blueprint behavior; `LastEdited` is only
checked non-empty, and the `DD/MM/YYYY` format is an observation.

**Empirical correlations.** Engine version, `GameVersion` and record-count variant correlate in
the installed files as listed in §6–§9 (e.g. bot variants 244+ are all 4.27.2 and GameVersion >=
1.5; weapon variants 58/59 are all 4.27.2; map variant 14 with `Containers` includes all 23
4.27.2 files). Whether the loader enforces these combinations or accepts any consistent
engine/GameVersion pair is unresolved.

---

## 12. Writer invariants and checklist

The rules below are sufficient to produce files that pass `scripts/check_aimbeast_sgo.py` and
match the installed corpus. The practical route is to copy an existing payload of the desired
variant and change only field values (keeping every name, type code, tag name, GUID and order
untouched), then re-wrap with a fresh container. Building payloads from scratch is safe if every
rule here is followed; the validator's `encode_payload` demonstrates the recomputation.

### 12.1 Container

1. Payload is split into chunks of at most `chunk_size` bytes; `chunk_size` is 131072 (0x20000)
   in all installed files. Every non-final chunk is exactly 131072 bytes; the final chunk is
   1..131072 bytes.
2. Each chunk is written as six little-endian `u64` fields `magic = 0x9E2A83C1`, `chunk_size`,
   `comp_size`, `uncomp_size`, `comp_size`, `uncomp_size`, followed by `comp_size` bytes of a
   zlib stream (RFC 1950) that inflates to exactly `uncomp_size` bytes. Chunks are concatenated
   with no gap or padding until EOF.
3. Do not try to match the original compressed bytes; any valid stream that inflates to the
   payload and uses the same framing passes validation.

### 12.2 Payload header

1. `total_minus4 = payload_len - 4` (u32), `unk7 = 7` (u32), `ue4_version = 522` (u32).
2. Engine fields: either `4, 26, 1` with branch FString `"++UE4+Release-4.26"` or `4, 27, 2`
   with `"++UE4+Release-4.27"` (branch FString length field 19 = 18 chars + NUL).
3. `changelist = 0` (u32), then `zero32 = 0` (u32), `one8 = 1` (u8), then the class-path FString:
   `/Game/Aimbeast/SGOs/Bot.Bot_C` (length field 30) for `.bot`, `Character.Character_C` (42) for
   `.char`, `Weapon.Weapon_C` (36) for `.weap`, `Map.Map_C` (30) for `.map`.
4. `end_marker = payload_len - 8` (u64), `count = number of top-level records` (u64).
5. `hdr_end` is implied: 100 bytes for `.bot` and `.map`, 106 for `.weap`, 112 for `.char`.

### 12.3 Top-level records

1. An FString on disk is `u32 length` (includes the NUL) + ASCII bytes + one `0x00` byte. No
   padding or alignment anywhere in the payload.
2. For every record: serialize the value bytes first; then `value_end = value_start + len(value)`;
   write the name FString, the u64 `P = value_end - 4`, then the value bytes. The next record's
   name FString starts at `P + 4`. For 1-byte values (`B` top-level type), `P = value_start - 3`,
   i.e. before the value byte (§4.2).
3. The last record is always `GameVersion` (`F`, f32), its `P` equals `end_marker`, and the
   payload ends with the 4-byte zero tail (`00 00 00 00`) after the f32 value.
4. Record names, type codes, order and variants: keep exactly the orders in §6.2/§6.3 (bot,
   11 variants, canonical subsequence, required fields present), §7.2 (char, all 29 records in
   fixed order), §8.2/§8.3 (weap, 4 variants; respect the `ResetRecoil?` serialization position
   rule; the game itself only saves the three fields of §8.3 from version 2.1 on), §9.1–§9.2 (map, 13-record variant without
   `Containers`, 14-record variant with `Containers`; never emit `Image Planes`).
5. Type codes: `F` f32, `I` i32, `B` u8 0/1, `S` FString, `E` enum-literal FString, `AC`
   `Array<Class>` (`u32 count` + FStrings), `AI` `Array<Int>` (`u32 count` + i32s), `AS:<Struct>`
   struct array (§12.4).

### 12.4 Struct arrays and tag lists

1. Every top-level `AS:<Struct>` value starts with `u32 count`, then a struct-array header:
   `inner_name` FString (the record name, including the space in `"Image Planes"`),
   `"StructProperty"` FString, `inner_size = i32` equal to the total byte length of all element
   tag lists including their `None` terminators (0 when `count = 0`), `index = 0`, `struct_name`
   FString, 16-byte GUID (all zero for `Transform`; fixed per struct for others: JumpPads
   `747a385db8223944b99ea73e718b7d38`, Teleporters `fb23f4de89e36348a2d46962a5f84e33`,
   Containers `f59a4723077d7e4e94609eb5a21c2d4a`), `flag = 0`. Then `count` tag lists.
2. A tag list is a sequence of tags terminated by the 9-byte FString `"None"` (`05 00 00 00`
   `4e 6f 6e 65 00`). A tag is `name` FString, `type` FString, `size` i32, `array_index = 0`
   i32, then payload:
   - `FloatProperty` / `IntProperty`: `has_guid = 0` (u8) + f32/i32; `size = 4`.
   - `BoolProperty`: value u8 (0/1), `has_guid = 0` (u8); `size = 0`; no body bytes.
   - `StrProperty` / `ByteProperty`: `has_guid = 0` (u8) + FString; `size` = FString byte length
     (layout inferred from UE property tags; no such tag occurs in an installed file, §11).
   - `StructProperty`: `struct_name` FString, 16 zero GUID bytes, `flag = 0` (u8), then `size`
     body bytes. `Transform` body is itself a 253-byte tag list (below); `Quat` body is 16 raw
     bytes (4 f32); `Vector` body is 12 raw bytes (3 f32).
   - `ArrayProperty`: `inner_type` FString, `has_guid = 0` (u8), body of `size` bytes: `u32
     count` + items (raw scalars for `IntProperty`/`FloatProperty`; for `StructProperty` an
     unobserved layout, §11).
3. `Transform` element: always 253 bytes = `Rotation` StructProperty `Quat` (82 bytes: 66-byte
   header + 16-byte body) + `Translation` StructProperty `Vector` (83 bytes: 71 + 12) + `Scale3D`
   StructProperty `Vector` (79 bytes: 67 + 12) + `None` (9 bytes), in that order. When wrapped in
   a `Transform_<n>_<guid>` tag (e.g. inside `Jump_Pad_Struct`), the wrapper is a StructProperty
   with `struct_name = "Transform"`, `size = 253`, zero GUID, `flag = 0`, followed by the same
   253-byte tag list.
4. Fixed elements: a JumpPad element is 1178 bytes with the 11 tags in §9.5 order and exact names
   (including `ShowinGame?` with lowercase `inG`, `MinHeight`, `MaxHeight`, `MinAngleX`,
   `MaxAngleX`, `MinAngleY`, `MaxAngleY`, `DirectionX`, `DirectionY`, `DirectionZ`, each with its
   `_<n>_<32-hex>` suffix); a Teleporter element is 959 bytes with the 8 tags in §9.6 order
   (`Transform_41_...`, `ShowInGame_22_...`, `ResetVelocity_24_...`, `RandomizeOutIds_26_...`,
   `ResetRotation_43_...`, `ID_29_...`, `OutIDs_35_...`, `OutWeights_38_...`) — keep serialized
   order, not numeric suffix order. Copy tag-name GUID suffixes verbatim from a template; they
   are identical across every installed file.

### 12.5 Map cross-record rules

1. `len(Objects) == ObjectsTransform.count` (index `i` pairs actor with placement),
   `len(InvisibleWalls) == InvisibleWallsTransform.count`,
   `len(AISpawnPoints) == AISpawnPointsTransform.count == len(AISpawnPointsGroups)`,
   `len(PSpawnPoints) == 1 == PSpawnPointsTransform.count`.
2. Every class-path entry starts with `"/Game/"`; observed paths use the fixed
   `/Game/Aimbeast/Editor/Blocks/<Name>.<Name>_C` catalog in §9.3 for the current game.
3. `LastEdited` is a non-empty `DD/MM/YYYY` string; `AISpawnPointsGroups` holds i32 group ids
   (1..23 observed); `Containers` appears only in the 14-record variant (0 elements in all
   installed files); `Image Planes` is never written.
4. `GameVersion` is the last record; for the installed variants it is 1.0 for 13-record maps and
   1.0..1.8 for 14-record maps (§9.1). Keep observed combinations (engine 4.26.1/4.27.2, branch,
   variant) to remain indistinguishable from game-written files.

### 12.6 Practical verification

After writing any produced file, run
`python scripts/check_aimbeast_sgo.py --verbose <file or dir>`; exit code 0 and
`PASS n/n structural+roundtrip` mean the file satisfies every rule in this document, including the
byte-identical payload round-trip. Recommended target variants for new/modified files
[inferred from the newest corpus files]: `.bot` 280 (4.27.2, GameVersion 1.8), `.char` 29,
`.weap` 59 (4.27.2), `.map` 14 (with `Containers`, 4.27.2 where available), unless copying an
existing older file whose variant and engine must then be preserved.
