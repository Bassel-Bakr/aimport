# Aimbeast SGO / `.scen` binary format specification

Reverse-engineered from installed game files (read-only). Everything below marked **verified** was
confirmed by parsing real files and re-encoding them byte-for-byte (payload level); items marked
**unverified** / **unknown** are inferences that no observed file exercises.

Reference prototype: `scripts/decod_scen.py` (Python 3, stdlib only).
Corpus result: **43 `.scen` files** found on disk (1 in `Trainer/Scenarios`, 1 byte-identical copy in
`Trainer/Workshop/Temp`, and 41 in Steam Workshop content `1100990`). All 43 decode OK, and all 43
re-encode to **byte-identical payloads**; 41 distinct payloads exist (two byte-identical pairs, see
§7). `ue4_version`/engine and all 48-byte container headers were also checked on the 71 container
files under `Trainer/` (including `Config.cfg` and `workshop_cache.wspc`). Fresh zlib compression
changes only the two derived `comp_size` header fields (0x10, 0x20), see §2.4. The prototype's
`--check-corpus PATH ...` mode reproduces these totals; it is defined in §12.

All integers/floats are little-endian. No padding or alignment anywhere.

---

## 1. Big picture

```
file      = container_record*                       (48-byte header + zlib stream, repeated to EOF)
payload   = concat(inflate(comp) for each record)
payload   = save_header
            record * count                          (top-level property: name + P + value bytes)
            4 zero bytes                            (tail)
```

Every observed `.scen` is a **single** container record: payload length ≤ 46,515 bytes, below the
131,072-byte chunk size. Multi-record files exist only for `workshop_cache.wspc` (§2.5).

An SGO ("save game object", a RamaSaveObject Blueprint) file is a zlib-chunked container whose
inflated payload is a save header naming the Blueprint class, followed by a flat list of
top-level properties. Properties are either plain scalar/array values (schema known from the
class) or a struct-array whose elements are lists of UE4 `FPropertyTag`-like entries terminated by
`"None"`.

---

## 2. Container framing

### 2.1 Record header (48 bytes)

| offset | size | field | observed value / meaning |
|---|---|---|---|
| 0x00 | u64 | magic | `0x9E2A83C1`; bytes on disk `c1 83 2a 9e 00 00 00 00` |
| 0x08 | u64 | chunk_size | `0x20000` (131072) in every file observed |
| 0x10 | u64 | comp_size | byte length of the zlib stream that follows the 48-byte header |
| 0x18 | u64 | uncomp_size | expected inflated size (== chunk_size except possibly the last record) |
| 0x20 | u64 | comp_size (dup) | always identical to 0x10 |
| 0x28 | u64 | uncomp_size (dup) | always identical to 0x18 |

Then `comp_size` bytes of a standard zlib stream (`78 9c ...`, DEFLATE + Adler-32).

Sample `.scen` first 56 bytes:

```
c1 83 2a 9e 00 00 00 00  00 00 02 00 00 00 00 00   magic, chunk=0x20000
52 0a 00 00 00 00 00 00  61 9f 00 00 00 00 00 00   comp=2642, uncomp=40801
52 0a 00 00 00 00 00 00  61 9f 00 00 00 00 00 00   duplicated comp/uncomp
78 9c ed 57 4b ac 1b 57 ...                        zlib stream
```

### 2.2 Reading

Loop while `pos < len(file)`: read the 6 u64s, verify magic and the duplicated sizes, inflate
`file[pos+48 .. pos+48+comp_size]` with zlib, verify its length == `uncomp_size`, append to
payload, `pos += 48 + comp_size`.

### 2.3 Writing

Split the payload into slices of `chunk_size` bytes (default `0x20000`; preserve the value read
from the file if you round-trip an unusual one), zlib-compress each slice, and emit the 48-byte
header with `(magic, chunk_size, len(comp), len(slice), len(comp), len(slice))` followed by the
stream. Last slice may be shorter than `chunk_size` (or payload length is a multiple). All 43
observed `.scen` files fit in one slice; only `workshop_cache.wspc` exercises multiple slices.

### 2.4 Compressed bytes are not bit-reproducible

Python `zlib.compress(level=6)` on the sample payload yields a valid stream that inflates to the
identical 40,801-byte payload, but the compressed stream is 2,643 bytes vs the original 2,642,
and the bytes differ from offset 6 of the stream (both start `78 9c`). The original was produced
by a different DEFLATE encoder (different match chooser / block splitting; UE's bundled zlib).
Across all 43 `.scen` files, fresh Python 3.14.6 zlib (`1.3.1.zlib-ng`) level 6 produced
a different compressed length in **43/43** files (delta −41..+17 bytes; 0/43 same length), while
inflating back to the identical payload in 43/43. The 48-byte header is byte-identical in 43/43
when the two `comp_size` fields at offsets 0x10 and 0x20 (and the compressed stream) are allowed
to change; every other header byte matches, and a reader/writer should recompute those sizes.
**Payload identity is the guarantee**; exact file-byte identity requires reproducing the original
deflate encoder (or retaining the original compressed stream). Any valid zlib stream is accepted
on read; all observed streams use the zlib wrapper (not raw deflate).

### 2.5 Multi-record evidence

| file | container records | payload bytes |
|---|---|---|
| all 43 `.scen` files (Trainer + workshop content, §7/§10) | 1 each | ≤ 46,515 |
| `Config.cfg` | 1 | 60,917 |
| `workshop_cache.wspc` | 42 = 41 × (comp→131072) + last (5483→73356) | 5,447,308 |
| all other Trainer samples (§10) | 1, uncomp == payload length | ≤ 15,096 |

`workshop_cache.wspc` confirms: every non-last record inflates to exactly `chunk_size`, the
payload is the concatenation, and chunk boundaries are plain multiples of `0x20000`. Every
`.scen` observed has exactly one record whose `uncomp_size` equals the whole payload length.

---

## 3. Payload header (save header)

Parsed byte-by-byte (`hdr_end` = 110 for the scenario sample; 100–122 for other classes because
the strings differ in length). Checked on all 112 container files (71 under `Trainer/` + 41
workshop `.scen`).

| offset (rel.) | size | field | sample value | meaning |
|---|---|---|---|---|
| +0x00 | u32 | `total_minus4` | 40797 | always `payload_len − 4` (all 112 files) |
| +0x04 | u32 | `unk7` | 7 | constant 7 in all 112 files; purpose unknown |
| +0x08 | u32 | `ue4_version` | 522 (0x20A) | constant 522 in **all** 112 files, including the 4.26.1 ones (so not the per-file engine branch) |
| +0x0C | u16 | `major` | 4 | engine major |
| +0x0E | u16 | `minor` | 27 | 26 or 27 |
| +0x10 | u16 | `patch` | 2 | 1 with minor 26, 2 with minor 27 |
| +0x12 | u32 | `changelist` | 0 | 0 in all observed files; see ambiguity note below |
| +0x16 | FString | `branch` | `++UE4+Release-4.27` | 18 chars (+NUL = len 19); `++UE4+Release-4.26` in 4.26-era SGOs |
| +0x16+… | u32 | `zero32` | 0 | always 0 |
| +… | u8 | `one8` | 1 | always 1 |
| +… | FString | `class_path` | `/Game/Aimbeast/SGOs/Scenario.Scenario_C` | 39 chars (+NUL = 40); selects the property schema |
| +… | u64 | `end_marker` | 40793 (0x9f59) | always `payload_len − 8`; equals `P` of the last top-level record |
| +… | u64 | `count` | 81 | number of top-level records (64–81 for `.scen`; 3–246 for other SGOs) |

The 6-byte engine-version prefix at +0x0C..+0x15 is standard UE4 `FEngineVersion` shape:
`u16 Major, u16 Minor, u16 Patch, u32 Changelist`, followed by `FString Branch`. Observed bytes
cannot distinguish `(u16 Patch, u32 Changelist=0)` from `(u32 Patch, u16 zero)` because changelist
is 0 and patch is 1/2; preserve the raw 6 bytes when round-tripping. Immediately after `branch`
are the fixed 5 bytes `00 00 00 00 01` (all 112 files).

Scenario corpus engine split: 13 files are `4.26.1` (`++UE4+Release-4.26`; record counts 64 or
67) and 30 files are `4.27.2` (`++UE4+Release-4.27`; counts 67/70/71/78/81). The 4.26.1 and 4.27.2
files both carry `ue4_version = 522`.

Observed class paths (all under `/Game/Aimbeast/SGOs/`): `Scenario.Scenario_C`,
`Map.Map_C`, `Bot.Bot_C`, `Character.Character_C`, `Weapon.Weapon_C`, `LMP.LMP_C`,
`TDS.TDS_C`, `Theme.Theme_C`, `Config.Config_C`, `Ranked_Cache.Ranked_Cache_C`,
`ArenaGamemode.ArenaGamemode_C`, `Workshop_Cache.Workshop_Cache_C`.

---

## 4. Primitive encodings

### 4.1 FString (UE4)

`i32 len` followed by data:

- `len > 0`: `len` bytes, single-byte (ASCII/Latin-1) characters **including one trailing NUL**.
  E.g. `"PISTOL"` → `07 00 00 00 50 49 53 54 4F 4C 00`.
- `len == 0`: the empty string. **Only 4 bytes `00 00 00 00`; there is no terminator byte.**
  (Critical for a writer: emitting len=1 + `00` breaks sizes by 1 byte per empty string.)
- `len < 0`: UTF-16LE, `(−len) × 2` bytes including a trailing `00 00` code unit.
  Real example: `workshop_cache.wspc` record `Workshop JSON` starts `29 71 d6 ff` = −2,723,543,
  followed by 5,447,086 bytes of UTF-16LE JSON.

All Scenario strings observed are ASCII.

### 4.2 Scalars

| schema type | encoding | bytes |
|---|---|---|
| `Bool` | u8, 0 or 1 | 1 |
| `Int` | i32 | 4 |
| `Float` | f32 (IEEE-754 binary32) | 4 |
| `Str` | FString (§4.1) | 4+len (empty string → 4 bytes, §4.1) |
| `Vector` | 3 × f32 (x, y, z) | 12 |

---

## 5. Top-level records

After the header, exactly `count` records follow:

```
record := FString name
          u64     P
          value   (opaque bytes)
```

- `name` is the Blueprint property name, exact and case-sensitive (may contain `?`, spaces,
  parentheses, `_1` suffixes: `OnlyHeadshot?`, `Enable Spawn Bots Threshold?`,
  `DivideByLifetime(ScorePerKill)`, `MB_TimeRange_1`).
- `P` is an **absolute payload offset**: the value is `payload[value_start .. P+4]`, i.e.
  `value_end = P + 4`. Equivalently the value length is `P + 4 − value_start`.
  `P = value_end − 4` holds for every record of every observed file.
  Because of the `−4`, `P` can be *smaller* than `value_start` for values shorter than 4 bytes:
  e.g. `Cycle Bot Profiles Only with Events?` (`Bool`, 1 byte): start 40768, P 40765, end 40769.
  Do not treat `P` as a size or as a forward pointer from `value_start`.
- A record ends where the next `name` begins; the last record's `value_end == payload_len − 4`.
- `P` of the last record == header `end_marker`.
- After the last record: 4 zero bytes (`00 00 00 00`) = tail.

Sample first record bytes (payload offset 110):

```
0d 00 00 00 "ScenarioType\0"                  FString name (len 13)
90 00 00 00 00 00 00 00                        P = 0x90 = 144
09 00 00 00 "CLICKING\0"                       value (ends at 148 = P+4)
```

### 5.1 Value encoding depends on the property's schema type

| value type | bytes |
|---|---|
| `Bool` | 1 byte |
| `Int` | i32 |
| `Float` | f32 |
| `Str` | FString |
| `Vector` | 3 × f32 |
| `Array<Bool/Int/Float/Str>` | `u32 count` + `count` items in scalar encoding (no tags) |
| `Array<Struct>` | see §6.3 |

Array evidence:

- `Bots` = `01 00 00 00  10 00 00 00 "SPHERE FRENZY L\0"` → count 1, FString len 16 (15 chars+NUL).
- `BotsWeight` = `01 00 00 00  00 00 80 3f` → count 1, float 1.0.
- `BotsGroups` = `01 00 00 00  01 00 00 00` → count 1, int 1.
- Across the 43-file `.scen` corpus, `Bots` is a `u32 count` followed by `count` FStrings
  (bot profile names); counts range 1..188 (total 282 entries), e.g. `['SPHERE FRENZY L']` in the
  sample and 188 entries in `143 LINEAR CLICK.scen`. `BotsWeight` has the same count and `count`
  f32 values (all 282 observed weights are 1.0); `BotsGroups` has the same count and `count` i32
  group ids (values 1..23 observed). **All three counts are equal in every observed file.**
- Same shape on other classes: `rankedinfo.scns` `Saved Scenarios Scores` = count 31 + 31×i32;
  `Saved Scenarios Unix Dates` = count 31 + 31×i64 (64-bit items are class-specific schema, not
  exercised by Scenario); `Saved Scenarios Ids` = count 31 + 31 FStrings. `.tds` has arrays of
  f32 (`A_<Dir>_Times`) and arrays of FString (`A_<Dir>_Actions`) with counts up to 114 in the
  observed sample.

For classes without a schema, a record's value is simply the `P`-delimited opaque byte slice (the
framing itself is class-independent — verified on all 112 container files).

---

## 6. Struct arrays and inner tag lists

### 6.1 Tag list

A struct element is a list of UE4 `FPropertyTag`-like entries, serialized back-to-back and
terminated by the FString `"None"` (`04 00 00 00 4E 6F 6E 65 00`). Every nesting level has its
own `"None"` terminator; there is **no extra** `"None"` after a struct array.

Common tag prefix:

```
FString name             Blueprint variable name, usually "Base_N_<32 hex>" (§6.4)
FString type             "StrProperty" | "IntProperty" | "FloatProperty" | "BoolProperty"
                         | "StructProperty" | "ArrayProperty"
i32     size             byte length of the value region that follows the type's header
i32     array_index      always 0 in observed files
```

Then, per type (the `flag` byte is `00` in every tag observed; it is the `HasPropertyGuid` byte
position, right before the `size`-byte value region; no 16-byte property GUID followed any tag):

| type | type-specific header (after `array_index`) | value bytes (`size` of them) | `size` counts |
|---|---|---|---|
| `StrProperty` | `u8 flag` | FString | the FString encoding: 4+len (empty string → 4) |
| `IntProperty` | `u8 flag` | i32 | 4 |
| `FloatProperty` | `u8 flag` | f32 | 4 |
| `BoolProperty` | `u8 flag` | u8 0/1 (**unverified** – no BoolProperty tag in any observed file) | 1 (assumed) |
| `StructProperty` | `FString struct_name`, 16-byte guid, `u8 flag` | `size` raw bytes (observed in `.map`: `Quat` 16 bytes, `Vector` 12 bytes; not in `.scen`) | body bytes |
| `ArrayProperty` | `FString inner_type`, `u8 flag` | `i32 count`, then `count` tag-lists for `inner_type == "StructProperty"` (§6.2), or scalar items for `inner_type == "StrProperty"` (observed in `.arenagm`); `size = 4 + len(repeated tag) + repeated.size` for struct inner | value region |

Verified size examples: `EventTrigger` `"SESSION TIME"` size 17 = 4 + 13; `WhitelistedBots` `""`
size 4 = 4 + 0 (no NUL byte); `EventChance` size 4; `SessionTime` size 4.

Corpus tag-type census for `.scen` (20 files with `Events`, 200 outer elements, 800 triggered
elements): scalar tag occurrences are StrProperty 3,400, IntProperty 2,880, FloatProperty 600,
ArrayProperty 200, plus 220 `StructProperty` wrapper tags (`Events` value wrapper + one repeated
`StructProperty` tag per `EventsTriggered` value). No `BoolProperty`, `ByteProperty`/enum,
`VectorProperty`, `ObjectProperty` or other tag type occurs. Across all 112 container files the
only nested tag types seen are `StructProperty`, `StrProperty`, `IntProperty`, `FloatProperty`
and `ArrayProperty`.

### 6.2 Nested `ArrayProperty` of structs (e.g. `EventsTriggered`)

```
FString name             "EventsTriggered_28_<hex>"
FString "ArrayProperty"
i32     size             2986  = 4 + 142 + 2840
i32     array_index      0
FString inner_type       "StructProperty"
u8      flag             00
i32     count            4
-- repeated element tag header: --
FString name             same full name as the outer tag
FString "StructProperty"
i32     size             2840  = bytes of the element tag-lists incl. their "None"s
i32     array_index      0
FString struct_name      "Scenario_Event_Triggered_Entry_Struct"
u8[16]  struct_guid      raw guid bytes (printed as hex)
u8      flag             00
-- count tag-lists, each terminated by "None" --
```

So `size == 4 (count) + len(encoded repeated tag) + repeated.size` and
`repeated.size == sum(len(encode_tag_list(el)))`. The outer `size` does **not** include the
`inner_type` FString or the outer `flag` byte.

Annotated hexdump slice (`EventsTriggered_28_…`):

```
34 00 00 00 "EventsTriggered_28_DCCD4E0D455ADCBC8C04BCB937CC5FB6\0"
0e 00 00 00 "ArrayProperty\0"
aa 0b 00 00                  size = 2986
00 00 00 00                  array_index = 0
0f 00 00 00 "StructProperty\0"   inner_type
00                           flag
04 00 00 00                  count = 4
34 00 00 00 "EventsTriggered_28_...\0"
0f 00 00 00 "StructProperty\0"
18 0b 00 00                  repeated.size = 2840
00 00 00 00                  array_index
26 00 00 00 "Scenario_Event_Triggered_Entry_Struct\0"
0a fd 4a 4e 91 3b 0c 4a a4 94 5a 3b d8 a4 3a 8b   16-byte guid
00                           flag
32 00 00 00 "EventTriggered_2_E158608142160A940C2324BFE2D873DA\0"
0c 00 00 00 "StrProperty\0"
12 00 00 00                  size = 18
00 00 00 00                  array_index
00                           flag
0e 00 00 00 "SWITCH WEAPON\0"     FString value (len 14), value region = 18 bytes
...
```

`ArrayProperty` with a scalar `inner_type` inside a tag list is **not** used by `.scen`; it does
occur in other SGOs (`.arenagm` field `DoubleEventsToAvoid_15_8CB19C554049A2254BFE32B1E0EB028F`:
`ArrayProperty`, inner `StrProperty`, value `u32 count` + `count` FStrings). The prototype only
models struct inner arrays in tag lists and raises on scalar inner arrays.

### 6.3 Top-level `Array<Struct>` value (the `Events` record)

The record's *value* bytes are the same idea as §6.2 with the outer tag stripped:

```
u32     count                     10
FString inner_name                "Events"           (same as the record name in the sample)
FString "StructProperty"
i32     inner_size                37710 = bytes of all element tag-lists incl. "None"s
i32     inner_index               0
FString struct_name               "Scenario_Event_Entry_Struct"
u8[16]  struct_guid               b049fbc365b99c499a85d08fe83e1915 (all 20 Events files)
u8      flag                      00
count × tag-list                   each terminated by "None"
```

Check: `len(value) = 91 + inner_size`, where 91 = 4 + len(enc("Events"))=11 +
len(enc("StructProperty"))=19 + 4 + 4 + len(enc("Scenario_Event_Entry_Struct"))=32 + 16 + 1;
and `inner_size == sum(len(encode_tag_list(el)))`. In the sample (`SPHERE FRENZY`, whose
triggered entries have 6 fields) all 10 elements are 3,771 bytes each = 3,762 bytes of tags +
9-byte `"None"` (FString: `04 00 00 00 4E 6F 6E 65 00`), giving `inner_size = 37,710 = 10 ×
3,771`. Elements in the 6 files whose triggered entries also carry the optional Points* fields
(§8) are larger; the same formula applies.

The same top-level `Array<Struct>` shape is seen on other classes (e.g. `rankedinfo.scns` record
`Saved Ranked Playlists Data` starts `02 00 00 00 1c 00 00 00 "Saved Ranked Playlists Data\0"
0f 00 00 00 "StructProperty\0" ...`).

### 6.4 Tag names: Blueprint variable GUID suffixes

Inner property names are not the plain Blueprint names; they are `Base_<n>_<32 hex>`:

```
EventTrigger_2_CFB4E83F4238F45D2B3489900F11D83E
EventChance_6_D5413F814418C6A2B8E5C0A933B5D905
SessionTime_9_63650F44471A9910457DBEB2F0C6E9EC
...
```

The `<n>` and hex suffix are identical across every element of every file that has them: all
200 outer elements and all 800 triggered elements in the 20 Events-bearing files use the exact
names listed in §8 (they identify the Blueprint variable, like the FName/GUID suffix on
compiled BP properties). Treat the full string as an opaque name and preserve it verbatim when
writing. The 16-byte guid in struct tags is a separate value (one per struct array / per
repeated struct tag); for `Events` the outer guid is `b049fbc365b99c499a85d08fe83e1915` and
the repeated nested guid is `0afd4a4e913b0c4aa4945a3bd8a43a8b` in all 20 files.

---

## 7. Scenario schema (64–81 top-level records, in canonical file order)

Types were extracted from the `Scenario.uasset`/`Scenario.uexp` property descriptor stream
(cooked `FProperty` fields: name + type + array dim) and confirmed by byte-exact re-encoding on
all 43 `.scen` files (41 distinct payloads). `?` suffixes and spaces are part of the name. `n`
is how many of the 43 files contain that record; observed values are counts over all 43 files
(duplicates included). Floats are decoded f32 values shown at 7 significant digits (e.g. `0.01`
is really 0.00999999…). "Meaning" is inferred from the name unless stated otherwise.

The order below is the canonical 81-record order from `SPHERE FRENZY - Only 5.scen`. Every
other file is an order-preserving subsequence of it (variant table below the main table).

| # | name | type | n | observed values (count) | inferred meaning |
|---|---|---|---|---|---|
| 1 | `ScenarioType` | Str | 43 | `CLICKING`:24, `TRACKING`:16, `SWITCHING`:3 | scenario mode id |
| 2 | `Difficulty` | Str | 43 | `MEDIUM`:19, `HARD`:10, `EASY`:8, `VERY HARD`:6 | difficulty preset |
| 3 | `CharacterProfile` | Str | 43 | 20 distinct (list below) | character (.char) profile name |
| 4 | `TimeScale` | Float | 43 | 1:41, 1.25:1, 2.5:1 | game speed multiplier |
| 5 | `GravityMultiplier` | Float | 43 | 1:43 | gravity scale |
| 6 | `OnlyHeadshot?` | Bool | 43 | 0:42, 1:1 | only headshots count |
| 7 | `InfiniteTime?` | Bool | 43 | 0:43 | ignore time limit |
| 8 | `TimeLimit` | Float | 43 | 60:34, 30:4, 15:2, 10:1, 150:1, 240:1 | session time limit (s) |
| 9 | `KillLimit?` | Bool | 43 | 0:41, 1:2 | enable kill limit |
| 10 | `KillLimit` | Float | 43 | 50:41, 5:2 | kill limit value |
| 11 | `Map` | Str | 43 | 34 distinct (list below) | map (.map) profile name |
| 12 | `MapScale` | Float | 43 | 1:43 | map scale |
| 13 | `Bots` | Array\<Str\> | 43 | 1–188 entries per file, 282 total | bot (.bot) profile names |
| 14 | `BotsWeight` | Array\<Float\> | 43 | 1–188 entries per file, 282 total, every value 1.0 | spawn weight per bot profile (parallel to `Bots`) |
| 15 | `BotNumber` | Int | 43 | 1:18, 4:8, 3:7, 6:5, 2:3, 5:2 | number of bots |
| 16 | `SpawningSystem` | Str | 43 | `NORMAL`:27, `INSTANT`:16 | bot spawning mode |
| 17 | `CustomSpawnDelay?` | Bool | 43 | 0:33, 1:10 | enable custom spawn delay |
| 18 | `CustomSpawnDelay` | Float | 43 | 0.25:31, 1:5, 0.01:2, 0.03:1, 0.1:1, 0.15:1, 1.4:1, 2:1 | spawn delay |
| 19 | `CustomSpawnDelayMax` | Float | 22 | 0.01:12, 0.25:4, 0.1:2, 1:2, 0.15:1, 1.4:1 | max spawn delay (randomized) |
| 20 | `SkipFirstSpawnDelay?` | Bool | 42 | 0:34, 1:8 | skip delay on first spawn |
| 21 | `Enable Spawn Bots Threshold?` | Bool | 20 | 0:19, 1:1 | enable spawn threshold |
| 22 | `Spawn Bots Threshold` | Float | 20 | 0:20 | spawn threshold |
| 23 | `SpawnInOrderID?` | Bool | 43 | 0:43 | spawn bots in order by id |
| 24 | `SpawnInOrderBots?` | Bool | 43 | 0:31, 1:12 | spawn bots in order |
| 25 | `CycleBotProfiles?` | Bool | 43 | 0:43 | rotate bot profiles |
| 26 | `OnBotCycleFinished` | Str | 43 | `END SESSION`:42, `RESET CYCLE`:1 | action when bot cycle ends |
| 27 | `DisableSpawnOverlapProtection?` | Bool | 43 | 0:35, 1:8 | disable spawn overlap protection |
| 28 | `SpawnOverlapProtectionDurationType` | Str | 20 | `TIME`:15, `BOT LIFETIME`:5 | duration type |
| 29 | `SpawnOverlapProtectionTime` | Float | 43 | 1:30, 2:5, 0.1:4, 0.25:2, 0.15:1, 1.5:1 | overlap protection duration |
| 30 | `SpawnOverlapProtectionShape` | Int | 19 | 0:17, 1:2 | shape enum (0 = ?, 1 = box per box scale) |
| 31 | `SpawnOverlapProtectionRadius` | Float | 43 | 0:30, 200:5, 50:2, 100:2, 250:1, 300:1, 500:1, 600:1 | radius for sphere shape |
| 32 | `SpawnOverlapProtectionBoxScale` | Vector | 19 | (0,0,0):16, (50,1000,350):1, (5000,75,75):1, (10000,250,250):1 | box scale for box shape |
| 33 | `SpawnOverlapProtectionRefreshBeforeSpawning?` | Bool | 19 | 0:18, 1:1 | refresh protection before spawning |
| 34 | `SpawnCollisionHandling` | Str | 43 | `ALWAYS SPAWN, IGNORE COLLISIONS`:22, `TRY TO ADJUST LOCATION,  DON'T SPAWN IF STILL COLLIDING`:11, `DO NOT SPAWN`:5, `TRY TO ADJUST LOCATION,  BUT ALWAYS SPAWN`:5 | collision handling mode (note the two spaces after each comma) |
| 35 | `ScoringSystem` | Str | 43 | `NORMAL`:43 | scoring mode |
| 36 | `ScorePerKill` | Float | 43 | 1:19, 0:17, 10:3, 722:2, 5:1, 50:1 | points per kill |
| 37 | `DivideByLifetime(ScorePerKill)` | Bool | 22 | 0:22 | divide kill score by lifetime |
| 38 | `ScorePerBodyHit` | Float | 43 | 0:25, 1:13, 5:2, 2:1, 4:1, 10:1 | points per body hit |
| 39 | `ScorePerHeadshot` | Float | 43 | 0:39, 1:1, 6:1, 8:1, 10:1 | points per headshot |
| 40 | `PrimaryScoreMultiplier` | Str | 43 | `NONE`:40, `ACCURACY`:3 | primary score multiplier mode |
| 41 | `SecondaryScoreMultiplier` | Str | 43 | `NONE`:40, `ACCURACY`:3 | secondary score multiplier mode |
| 42 | `MB_TimeRange_1` | Float | 43 | 0.2:43 | MB_* timing table entry 1 |
| 43 | `MB_TimeRange_2` | Float | 43 | 0.4:43 | MB_* timing table entry 2 |
| 44 | `MB_TimeRange_3` | Float | 43 | 0.8:43 | MB_* timing table entry 3 |
| 45 | `MB_TimeRange_4` | Float | 43 | 1:43 | MB_* timing table entry 4 |
| 46 | `MB_RangeMultiplier_1` | Float | 43 | 2:43 | MB_* multiplier entry 1 |
| 47 | `MB_RangeMultiplier_2` | Float | 43 | 2:43 | MB_* multiplier entry 2 |
| 48 | `MB_RangeMultiplier_3` | Float | 43 | 0.5:43 | MB_* multiplier entry 3 |
| 49 | `MB_RangeMultiplier_4` | Float | 43 | 0:43 | MB_* multiplier entry 4 |
| 50 | `MB_MinValidTime` | Float | 43 | 0.1:43 | MB_* minimum valid time |
| 51 | `MB_ValidTimeLimit` | Float | 43 | 1:43 | MB_* valid time limit |
| 52 | `MB_BonusPoints` | Float | 43 | 10:43 | MB_* bonus points |
| 53 | `MB_CheckInterval` | Float | 43 | 0.05:43 | MB_* check interval |
| 54 | `CS_BotLeftMov` | Str | 43 | `RIGHT`:43 | CS_* required bot direction (left) |
| 55 | `CS_BotRightMov` | Str | 43 | `LEFT`:43 | CS_* required bot direction (right) |
| 56 | `CS_BotForwardMov` | Str | 43 | `ANY IS VALID`:43 | CS_* direction (forward) |
| 57 | `CS_BotForwardLeftMov` | Str | 43 | `RIGHT`:43 | CS_* direction (forward-left) |
| 58 | `CS_BotForwardRightMov` | Str | 43 | `LEFT`:43 | CS_* direction (forward-right) |
| 59 | `CS_BotBackMov` | Str | 43 | `ANY IS VALID`:43 | CS_* direction (back) |
| 60 | `CS_BotBackLeftMov` | Str | 43 | `RIGHT`:43 | CS_* direction (back-left) |
| 61 | `CS_BotBackRightMov` | Str | 43 | `LEFT`:43 | CS_* direction (back-right) |
| 62 | `CS_BonusPoints` | Float | 43 | 10:43 | CS_* bonus points |
| 63 | `CS_CheckInterval` | Float | 43 | 0.05:43 | CS_* check interval |
| 64 | `DisablePlayerMovement?` | Bool | 43 | 1:42, 0:1 | freeze player |
| 65 | `DisableThirdPerson?` | Bool | 42 | 1:22, 0:20 | disable third-person view |
| 66 | `RandomizeInitialPlayerSpawnPoint` | Bool | 21 | 0:21 | randomize first spawn point |
| 67 | `FixedHFOVRange?` | Bool | 43 | 1:22, 0:21 | use fixed HFOV range |
| 68 | `HFOVRangeMin` | Float | 43 | 90:17, 98:16, 103:10 | min horizontal FOV |
| 69 | `HFOVRangeMax` | Float | 43 | 120:34, 108:5, 103:3, 110:1 | max horizontal FOV |
| 70 | `EnableTimeCap?` | Bool | 43 | 0:43 | enable time cap |
| 71 | `TimeCap` | Float | 43 | 60:42, 1:1 | time cap value |
| 72 | `EndGameOnMiss?` | Bool | 43 | 0:40, 1:3 | end session on miss |
| 73 | `EndGameOnMissCount` | Float | 43 | 1:43 | allowed misses |
| 74 | `BotsGroups` | Array\<Int\> | 43 | 1–188 entries per file, 282 total, values 1–23 | group id per bot profile (parallel to `Bots`) |
| 75 | `OnPlayerDeath` | Str | 42 | `RESPAWN`:42 | action on player death |
| 76 | `DistanceTraveledLimit` | Float | 22 | 0:22 | max travel distance |
| 77 | `Enable Events?` | Bool | 20 | 0:19, 1:1 | enable events system |
| 78 | `Events Amount` | Int | 20 | 1:17, 2:3 | number of event groups (value differs from `Events` count 10 in every file) |
| 79 | `Events` | Array\<Struct\> | 20 | always 10 × `Scenario_Event_Entry_Struct`, 37,801 bytes in SPHERE | event definitions (§8) |
| 80 | `Cycle Bot Profiles Only with Events?` | Bool | 17 (+3 capital `With`) | lowercase `with`: 0:14, 1:3; capital `With` (3 files): 0:3 | only cycle profiles on events (17 files spell `with`, 3 spell `With`; class descriptor is `With`) |
| 81 | `GameVersion` | Float | 43 | 1:21, 1.8:13, 1.5:4, 2.1:2, 1.1:1, 1.3:1, 1.7:1 | appended by the game, not in `Scenario.uasset` |

Record-count variants (all are order-preserving subsequences of the 81-row canonical order):

| records | files | engine | missing relative to 81 |
|---|---|---|---|
| 81 | 19 | 4.27.2 | none (16 lowercase `with`, 3 capital `With`) |
| 78 | 1 (`REACTIVE SHOT.scen`) | 4.27.2 | `SpawnOverlapProtectionShape`, `SpawnOverlapProtectionBoxScale`, `SpawnOverlapProtectionRefreshBeforeSpawning?` |
| 71 | 1 (`INSTA CLICK V2.scen`) | 4.27.2 | `Enable Spawn Bots Threshold?`, `Spawn Bots Threshold`, `SpawnOverlapProtectionDurationType`, `SpawnOverlapProtectionShape`, `SpawnOverlapProtectionBoxScale`, `SpawnOverlapProtectionRefreshBeforeSpawning?`, `Enable Events?`, `Events Amount`, `Events`, `Cycle Bot Profiles Only with Events?` |
| 70 | 1 (`GRIDSHOT 3X3 .scen`) | 4.27.2 | as 71 plus `RandomizeInitialPlayerSpawnPoint` |
| 67 | 20 (12 4.26.1, 8 4.27.2) | mixed | `CustomSpawnDelayMax`, `Enable Spawn Bots Threshold?`, `Spawn Bots Threshold`, `SpawnOverlapProtectionDurationType`, `SpawnOverlapProtectionShape`, `SpawnOverlapProtectionBoxScale`, `SpawnOverlapProtectionRefreshBeforeSpawning?`, `DivideByLifetime(ScorePerKill)`, `RandomizeInitialPlayerSpawnPoint`, `DistanceTraveledLimit`, `Enable Events?`, `Events Amount`, `Events`, `Cycle Bot Profiles Only with Events?` |
| 64 | 1 (`GOOBS GRIDSHOT.scen`) | 4.26.1 | as 67 plus `SkipFirstSpawnDelay?`, `DisableThirdPerson?`, `OnPlayerDeath` |

Newer versions of the game write more records, which these 43 files do not have yet: 2.1 `ScorePenaltyPerWeaponReload`, a Float
behind `ScorePerHeadshot`, and 2.2 seven Floats. `StrafeMovementSpeedThreshold` is behind `ScoringSystem`, and
`MP_MinValidStrafeTime`, `MP_ValidStrafeTimeLimit`, `MP_MaxTimeWithStrafeTimeBelowMinTime`, `MP_InvalidDirectionMaxTime`,
`MP_PointsPenalty` and `MP_PointsPenaltyInterval` are in this order right before `GameVersion`. The 24 installed files of version
2.2 (2026-12-28) all have the values of the class, which docs/aimbeast-decompiled-gaps.md, section 2.7, lists.

Counting the lowercase-`with` and capital-`With` 81-record files separately gives 7 distinct
ordered name lists (schemas) across these 6 record counts.

Engine split: 13 files are 4.26.1 (`++UE4+Release-4.26`; 12 × 67 records, 1 × 64 records) and
30 files are 4.27.2 (`++UE4+Release-4.27`; 19 × 81, 1 × 78, 1 × 71, 1 × 70, 8 × 67). All 81
records of the canonical schema are exercised by at least 17 files, and every record's type is
confirmed by byte-exact round-trip.

Duplicate payloads: of the 43 files, 41 payloads are distinct. Two pairs are byte-identical:
`Trainer/Scenarios/SPHERE FRENZY - Only 5.scen` == `Trainer/Workshop/Temp/SPHERE FRENZY - ONLY 5.scen`
(note filename case difference), and Workshop `2683698351/AIR CONTROL SPHERE.scen` ==
`2795101003/AIR CONTROL SPHERE - RANKED.scen`.

`CharacterProfile` — 20 distinct values: `PISTOL` 8; `RNKD PISTOL(RELOAD)` 6; `RNKD LG` 3;
`SMOOTHLG` 3; `ZeroGravity Pistol r-3` 3; `Gravity LG-2000` 2; `LG CONTROL` 2;
`RNKD PISTOL 5 SHOT` 2; `SMG` 2; `ZeroGravity LG-2000` 2; and ×1: `CISA REACTIVE CLICK`, `LG`,
`LG RTH`, `PRESSURE - 1.25X`, `RNKD SMG`, `RNKD SMG FASTER`, `RNKD SMG TS`,
`ZeroGravity Pistol r-2`, `ZeroGravity Pistol r-5`, `ZeroGravity Pistol-r8`.

`Map` — 34 distinct values: `SPHERE FRENZY MAP` 5; `1W4T RKND MAP` 2; `CONTROLSPHEREMAP` 2;
`Gridshot` 2; `PASU RCT MAP` 2; `pressure v3` 2; and ×1: `1 WALL WIDE HIPFIRE`, `1W1T FAR`,
`1W6TCUBE DEEP`, `1W6TCUBE_FAR1`, `AIR BEGINNER`, `AIR JETPACK`, `AIR KVAKA`, `AIR MAP 360`,
`APEXField`, `Bounce 180`, `CloseStrafes`, `CloseWideMap2`, `CloseWideMap2STAR`,
`FROG CLICK MAP`, `GREEKCIRCLESTTV2`, `GROUND DEMONIC`, `PASU 5TGS MAP`, `PASU TS 180 MAP`,
`PASUTRACK XYZ MAP`, `PRESSURE`, `QUICK SHOT MICRO`, `REACTIVE CLICK`, `RECENTERING 1W1T MAP`,
`RTHV2`, `SIXSHOT`, `VOX TS MAP`, `ZEUSTRACKMAP`, `plaza map`.

Notes:

- The property descriptors in `Scenario.uasset`/`.uexp` (4.27.2 cook) give the type of every
  record except `GameVersion`, which is appended by a newer game build and absent from the
  class. The descriptor list spells record #80 `Cycle Bot Profiles Only With Events?` (capital
  `W`); 17 files record it lowercase `with` (16 of the 19 81-record files plus 78-record
  `REACTIVE SHOT.scen`) and 3 files record capital `With` (`NEVER MISS.scen`,
  `QUICK SHOT MICRO.scen`, `GROUND BENCHMARK.scen`, all 81 records, 4.27.2). A Rust reader
  must treat the schema as a *type hint* keyed by the recorded name in any case (accept both
  spellings) and a writer must preserve the header and names exactly as read. The Unreal Engine ignores the case of
  names [inferred from the engine, not run], and the classes of the game mix `FireRate` and `Firerate` too. One installed
  weapon of version 1.0 (`PISTOL.weap` in Workshop `2804347022`) has `Firerate`.
- `MB_TimeRange` and `MB_RangeMultiplier` are 4-element static arrays in the class (`ArrayDim=4`)
  serialized as four separate top-level Float records `..._1`..`..._4`.
- Enum-like fields are plain `Str` values. Observed values (full counts in the table above):
  `ScenarioType`: `CLICKING`, `TRACKING`, `SWITCHING`; `Difficulty`: `EASY`, `HARD`, `MEDIUM`,
  `VERY HARD`; `SpawningSystem`: `INSTANT`, `NORMAL`; `OnBotCycleFinished`: `END SESSION`,
  `RESET CYCLE`; `SpawnOverlapProtectionDurationType`: `BOT LIFETIME`, `TIME`;
  `SpawnCollisionHandling`: the four strings in row 34; `ScoringSystem`: `NORMAL`;
  `PrimaryScoreMultiplier`/`SecondaryScoreMultiplier`: `ACCURACY`, `NONE`; `CS_Bot*Mov`:
  `RIGHT`, `LEFT`, `ANY IS VALID`; `OnPlayerDeath`: `RESPAWN`. Unseen enum members likely exist.
- `Bots`, `BotsWeight` and `BotsGroups` are parallel arrays: in every file all three have the
  same number of entries (1–188) and sum to 282 entries across the corpus.
- `Events`, `Events Amount` and `Enable Events?` travel together as an optional trailing group:
  present in 20 files, absent in the older/variant files listed above. In all 20 `Events`
  holds exactly 10 entries; `Enable Events?` is 0 in 19 of them and 1 in only one, and
  `Events Amount` is 1 (17 files) or 2 (3 files), never 10.
- Cross-file references are by bare name, not filename: `Map` e.g. `SPHERE FRENZY MAP` →
  `Maps/SPHERE FRENZY MAP.map`, `Bots` e.g. `SPHERE FRENZY L` → `Bots/SPHERE FRENZY L.bot`,
  `CharacterProfile` e.g. `PISTOL` → `Characters/PISTOL.char`, `Weapon` in events e.g. `PISTOL`
  → `Weapons/PISTOL.weap`. Not every referenced name has a matching file in the installed
  corpus (workshop scenarios reference content beyond the local `Trainer` folders).

---

## 8. `Events` struct (present in 20 files)

`Events` is present in 20 of the 43 files (19 distinct payloads; the two SPHERE copies match).
Its top-level value uses the header of §6.3 with `struct_name = Scenario_Event_Entry_Struct`,
guid `b049fbc365b99c499a85d08fe83e1915`, `count = 10` in every one of those files (37,801
bytes in SPHERE). Totals over the corpus: 200 outer elements, each with 9 tags in fixed order,
all `array_index 0`, `flag 0`; each outer element holds one `EventsTriggered` array of 4
triggered entries, so 800 triggered entries in total.

Outer element fields (frequencies over the 200 outer elements):

| tag `Base_n_guid` | tag type | observed values | inferred meaning |
|---|---|---|---|
| `EventTrigger_2_CFB4E83F4238F45D2B3489900F11D83E` | StrProperty | `SESSION TIME`:192, `ON KILL`:4, `ON START`:2, `TIMER`:1, `BOT COUNT`:1 | trigger condition |
| `EventChance_6_D5413F814418C6A2B8E5C0A933B5D905` | FloatProperty | 1.0:199, 0.5:1 | trigger probability |
| `SessionTime_9_63650F44471A9910457DBEB2F0C6E9EC` | IntProperty | 45:198, 41:1, 21:1 | session time trigger value |
| `BotsCount_13_C4C93FB74F86B199C312DC97927D3D92` | IntProperty | 4:199, 0:1 | bot count trigger value |
| `KillsRequired_11_8929689E40AAF4B1A41FD1A6E1C4A308` | IntProperty | 10:200 | kills trigger value |
| `IntervalMin_16_F9D52CB244F7CD412848D48E8DB3ED2B` | FloatProperty | 1.0:199, 0.32:1 (f32 0.31999999…) | min interval between triggers |
| `IntervalMax_20_D112CD894975136046733BA0F4B10351` | FloatProperty | 2.0:199, 0.32:1 (f32 0.31999999…) | max interval |
| `EventTriggeredAmount_24_AD6DB7C3443A13C437D025A18C3F1CC6` | IntProperty | 1:200 | how many triggered events to pick |
| `EventsTriggered_28_DCCD4E0D455ADCBC8C04BCB937CC5FB6` | ArrayProperty | count 4 in all 200 | effects to apply |

`EventsTriggered` elements use `Scenario_Event_Triggered_Entry_Struct` with nested guid
`0afd4a4e913b0c4aa4945a3bd8a43a8b`. In SPHERE the repeated-tag size is 2,840 (4 × 710) and
the outer tag size is 2,986; files with the optional Points* fields below have larger entries.
Each triggered entry has 6 required tags followed by 2 optional tags, all in this fixed order:

| # | tag `Base_n_guid` | tag type | presence | observed values (800 entries) | inferred meaning |
|---|---|---|---|---|---|
| 1 | `EventTriggered_2_E158608142160A940C2324BFE2D873DA` | StrProperty | required | `CYCLE BOTS`:208, `DESTROY BOTS`:202, `SWITCH WEAPON`:200, `UPDATE BOT AMOUNT`:190 | effect type |
| 2 | `Weapon_15_C84D1CBA485836E376547FAA9E178A33` | StrProperty | required | `1000 RPM    15 DAMAGE`:160, `LG-2000`:160, `1500rpm`:160, `PISTOL`:80, `180 degree recoil pistol`:80, `CISA REACTIVE CLICK`:40, `AR (NORECOIL)`:40, `LG`:40, `cooler taf`:40 | weapon selection for SWITCH WEAPON |
| 3 | `WhitelistedBots_6_0D4FA528419ED4436308E5B259A2B8AA` | StrProperty | required | empty FString `''` (4 bytes `00000000`):800 | bot whitelist (empty; see ambiguity below) |
| 4 | `BotsCycleBehaviour_8_A494D1D94662C684544425BF0E5AE12C` | StrProperty | required | `FORWARD`:796, `RANDOM`:2, `BACK`:1, `INDEX`:1 | cycle direction |
| 5 | `BotsCycleIndex_11_E762AF9C486139A40FBD46AA39B6EC30` | IntProperty | required | 1:799, 6:1 | cycle index |
| 6 | `NewBotAmount_14_1E5E277848AB8BEE31BA8B8DA65BD415` | IntProperty | required | 5:800 | bot amount override |
| 7 | `PointsBonusAmount_18_9719C81E489B64447E27C7BA9DB759DC` | IntProperty | optional (240) | 15:240 | bonus points |
| 8 | `PointsPenaltyAmount_20_78E8E19C4BDEA86C6E7EA48D5F63C8F3` | IntProperty | optional (240) | 15:240 | penalty points |

Presence pattern: the 6 required tags appear in every triggered entry (800 entries, 6 fields
each: 4,800 tags). The optional pair is all-or-nothing: present together in all 240 triggered
entries of 6 files (the two SPHERE copies plus `143 DEEP WALL 1 TARGET.scen`,
`143 LINEAR CLICK.scen`, `143 DOUBLE SPEED.scen`, `RTH HARD 15S.scen`; 40 entries per file,
8 fields per entry, 480 optional tags total) and absent in the remaining 560 entries of 14
files. A reader should accept both 6-tag and 8-tag triggered elements; a writer should keep
whichever set the source had.

Tag type census for `.scen` tags (tag-list entries, excluding top-level record headers): 3,400
`StrProperty`, 2,880 `IntProperty`, 600 `FloatProperty`, 200 `ArrayProperty`; plus 220
`StructProperty` headers (20 top-level `Events` array headers + 200 repeated nested headers).
No `BoolProperty`, `ByteProperty`, `EnumProperty`, `VectorProperty` or `ObjectProperty` occurs
in any `.scen` tag list; across all 112 container files on disk the only nested tag types seen
are Struct, Str, Int, Float and Array.

Ambiguity: `WhitelistedBots` is tagged `StrProperty` and its value is 4 zero bytes, which reads
as an empty FString (`i32 length = 0`). The same bytes could also be an empty array count, so
the encoding of a non-empty whitelist is unverified; the prototype treats it as an empty
FString and round-trips all 800 occurrences byte-identically. Likewise `EventTriggeredAmount`
is 1 while `EventsTriggered` always holds 4 entries, and `Enable Events?` is 0 in 19 of the 20
files that carry `Events` — field values and structural presence are independent.

---

## 9. How scenarios are loaded and saved

From decompiled Blueprints (`D:/Projects/aimbeast-reverse-engineer/notes/decompiled/`):

- `Aimbeast_Functions_Lib` → `Load Scenario Data From Folder`:
  `RamaFileIO_GetFiles(Folder, out Files, false, ".scen")` → name = `Files[0]` with `.scen`
  stripped → `RamaSave_LoadStaticDataFromFile(Folder + "/" + file, out FileIOSuccess)` →
  `Cast<Scenario_C>` of the returned object. `Load Scenario Data From Custom` is the same for a
  custom path. The same two calls with a different `Cast<>` are seen for `Map_C`,
  `Character_C`, `Config_C` and `TDS_C`; the file extension selects the class folder
  (`.scen`, `.map`, `.bot`, `.char`, `.weap`, `.cfg`, `.lmp`, `.scns`, `.arenagm`, `.wspc`).
- Saving: `RamaSave_SaveOnlyStaticToFile(Path, out FileIOSuccess, Object)` (call sites in
  `AB_C_Trainer`, `Aimbeast_Functions_Lib`, `End_Session`, `Main_GI`, `Pause_Menu` — e.g.
  `Update Config Training Data Settings` loads/saves `GetProjectDirectory() + "Trainer/Config.cfg"`
  via `RamaSave_LoadStaticDataFromFile` / `RamaSave_SaveOnlyStaticToFile`).
- `Scenario` is a `RamaSaveObject` subclass; `RamaSave_LoadStaticDataFromFile` /
  `RamaSave_SaveOnlyStaticToFile` are the (RamaSave plugin) entry points that produce/consume
  exactly this container + header + tagged-property format. Only "static" properties are saved
  (hence the class descriptor CDO has just 4 non-default tagged props while the saved file has
  all 81).
- Paths: the actual install directory is
  `<Steam>/steamapps/common/Aimbeast/Aimbeast/Trainer/` (doubled `Aimbeast`; the path without
  the second `Aimbeast` does not exist). Built-in/custom scenarios live in
  `Trainer/Scenarios/<name>.scen` (folder per class), staged workshop uploads in
  `Trainer/Workshop/Temp/`, and subscribed Workshop scenarios in
  `<Steam>/steamapps/workshop/content/1100990/<item id>/<name>.scen` (41 `.scen` files in
  item folders). The Trainer `SPHERE FRENZY - Only 5.scen` and the `Workshop/Temp` copy are
  byte-identical.

---

## 10. Other SGO file types (high level)

The `Trainer/` directory contains 71 container files (plus the 41 Workshop `.scen` files
counted in §7). All share §2–§5 framing and parse through the prototype's container/payload
walk: `count` records follow the header and end 4 bytes before EOF, followed by the 4-byte
zero tail. Only `Scenario` has value schemas in the prototype; every other class is reported
as raw `(name, P, value)` records.

| class_path | ext | files in `Trainer/` | UE build | top-level records |
|---|---|---|---|---|
| `Scenario.Scenario_C` | `.scen` | 2 (43 incl. Workshop; §7) | 4.27.2 ×2 | 81 each (overall 64–81) |
| `Map.Map_C` | `.map` | 3 | 4.26.1 | 13 ×1, 14 ×2 |
| `Bot.Bot_C` | `.bot` | 3 | 4.26.1 | 183 ×2, 171 ×1 |
| `Character.Character_C` | `.char` | 3 | 4.26.1 | 29 |
| `Weapon.Weapon_C` | `.weap` | 3 | 4.26.1 | 49 ×2, 45 ×1 |
| `LMP.LMP_C` | `.lmp` | 11 | 4.26.1 | 28 ×2, 30 ×9 |
| `TDS.TDS_C` | `.tds` | 9 | 4.26.1 | 27 |
| `Theme.Theme_C` | `.theme` | 33 | 4.26.1 | 11 |
| `Ranked_Cache.Ranked_Cache_C` | `.scns` | 1 | 4.27.2 | 5 |
| `Config.Config_C` | `.cfg` | 1 | 4.27.2 | 246 |
| `Workshop_Cache.Workshop_Cache_C` | `.wspc` | 1 | 4.27.2 | 3 (42 chunks) |
| `ArenaGamemode.ArenaGamemode_C` | `.arenagm` | 1 | 4.27.2 | 50 |

- Two engine generations: `4.26.1 / ++UE4+Release-4.26` (Map, Bot, Character, Weapon, LMP,
  TDS, Theme, older Scenarios) and `4.27.2 / ++UE4+Release-4.27` (newer Scenarios, Config,
  Ranked_Cache, Workshop_Cache, ArenaGamemode). `ue4_version` is 522 in all 112 parsed files.
- Record lists are readable as plain names and express the class's data:
  - Map (13): `Objects`, `ObjectsTransform`, `InvisibleWalls`, `InvisibleWallsTransform`,
    `AISpawnPoints`, `AISpawnPointsTransform`, `AISpawnPointsGroups`, `PSpawnPoints`,
    `PSpawnPointsTransform`, `JumpPads`, `Teleporters`, `LastEdited`, `GameVersion`
    (SPHERE FRENZY MAP adds `Containers` → 14). Nested `StructProperty` tags occur inside
    map tag lists (Quat/Vector fields; the prototype keeps their bodies raw).
  - Bot (183): type/components (`BotType`, `Health`, `UseCharMovSettings?`, movement speeds,
    capsule/sphere/box/human dimensions, `MovementProfile01..10` + weights, shooting accuracy,
    `Weapon`, regen/multi-jump/blink/leap parameter blocks, `EnableEvents?`, `EventTrigger_1..5`,
    `EventTriggered_1..5`, `EventInterval_*`, `EventChance_*`, `EventIsRandomized_*?`,
    `EventPowerMin/Max_*`, ... `GameVersion`; `IDLE.bot` is the 171-record variant).
  - Character (29): `Health`, `MovSpeed`, stance speeds, `JumpVelocity`, leap block,
    `Invincible?`, `Weapon`, ... `GameVersion`.
  - Weapon (49): `WeaponType`, `FireRate`, `BodyDamage`, `HeadDamage`, recoil/spread blocks,
    `WeaponCategory`, ... `GameVersion` (45-record variant).
  - LMP (28/30), TDS (27) and Theme (11): walked as raw records; no value schema extracted.
  - `rankedinfo.scns` (5): `Saved Ranked Playlists Data` (top-level `Array<Struct>` per §6.3,
    count 2), `Saved Scenarios Ids` (31 FStrings), `Saved Scenarios Scores` (31 ints),
    `Saved Scenarios Unix Dates` (31 int64), `GameVersion` (2.1 f32).
  - `Arena Gamemodes/.arenagm` (50, 7,256 B): exact names are `Total Rounds`,
    `Max Round Duration`, `Health`, `Movement Speed`, `Crouched Movement Speed`,
    `Acceleration`, `Deceleration`, `Circle Jumping Speed Multiplier`,
    `Circle Jumping Deceleration`, `Ground Friction`, `Gravity Scale`, `Jump Z Velocity`,
    `Air Control`, `Max Walkable Floor Angle`, `Max Step Height`, `Disable Blink?`,
    `Max Charges`, `Cooldown`, `Force Duration`, `Force Strength`, `Vertical Offset`,
    `Disable Movement Boost?`, `Movement Boost Duration`, `Movement Boost Speed Multiplier`,
    `Movement Boost Acceleration Multiplier`, `Weapon Category`, `Firerate (RPM)`, `Damage`,
    `Headshot Multiplier`, `Headshot Only?`, `Lifesteal Multiplier`, `Infinite Ammo?`,
    `Ammo Count`, `Reload Time`, `Delay Between Rounds`, `Crouch Duration`,
    `Scale Multiplier`, `Lava Damage`, `Lava Damage Interval`, `Lava Damage Entry?`,
    `Lava Height From Ground`, `Lean Amount`, `Lean Interpolation Speed`, `Enable Events?`,
    `Events Chance`, `Events Chance Round Increase`, `Double Event Chance`, `Events List`,
    `Reload On Hit?`, `GameVersion`. (The earlier list in this doc with `Enable Events`,
    `Events`, `Double Events`, `Reload` was wrong.) The file also contains 13 scalar-inner
    `ArrayProperty` tags `DoubleEventsToAvoid_15_8CB19C554049A2254BFE32B1E0EB028F` (inner type
    `StrProperty`), the only scalar-inner array tags seen anywhere on disk.
  - `Config.cfg` (246, 60,917 B): settings (`SensitivityX`, `FOV`, `MaxFPS`, ..., `GameVersion`).
  - `workshop_cache.wspc` (3, payload 5,447,308 B in 42 chunks): `Last Updated Unix` (8 bytes
    ≈ int64), `Workshop JSON` (negative-length UTF-16LE FString, `{"items": [...]}`),
    `GameVersion`. This is the only multi-chunk file and the only UTF-16 string observed; it
    is also the evidence that a payload may span more than one container record (§2.5).
- Built-in scenarios are **not** in the game paks. The extracted pak data
  (`pakchunk0/110/111/113`) contains only class Blueprints and structs under
  `Aimbeast/Content/Aimbeast/SGOs/` (`Scenario`, `P_Scenario`, `Map`, `Bot`, `Character`,
  `Weapon`, `LMP`, `Config`, `ArenaGamemode`, `Ranked_Cache`, `Workshop_Cache`, `Routine`,
  `RoutineProgress`, `Theme`, `TDS`, `C_Favs`, `Prefab`, `Cache`, and `Structs/*` including
  `Ranked_Playlist_Cache`, `Ranked_Scenario`, `Arena_Event_Struct`, ...), with no
  `.scen`/`.map`/`.bot`/... data files. Scenario data on disk lives in the Trainer folder
  (1 scenario in `Scenarios/` plus its duplicate in `Workshop/Temp/`) and in the 41 files
  under `<Steam>/steamapps/workshop/content/1100990/` — 43 files, 41 distinct payloads (§7).

---

## 11. What remains unknown / unverified

1. **Header constants**: what `unk7 = 7`, `total_minus4` (redundant length), `end_marker`
   (== last P == payload−8), the duplicated container sizes, and `ue4_version = 522` mean; they
   may be validation checks of the RamaSave serializer.
2. **`P = value_end − 4`**: the −4 offset is empirical; why the serializer writes it is unknown.
   A reader should trust `P` only after validating `value_start ≤ P+4 ≤ payload_len` and that
   the record walk ends exactly 4 bytes before EOF.
3. **Negotiable/deflate encoding**: original compressed bytes cannot be reproduced without the
   exact deflate encoder; payload-level identity is the realistic guarantee.
4. **Schema coverage is corpus-bound**: the 43 files cover 6 record counts (64/67/70/71/78/81)
   (7 ordered name lists once both #80 spellings are counted), 13 files on 4.26.1 and 30 on
   4.27.2, and 43 `GameVersion` values in
   {1, 1.1, 1.3, 1.5, 1.7, 1.8, 2.1}. Whether other/newer game builds add, remove or reorder
   records, which record sets belong to which engine/save age (67 occurs on both engines), and
   the class's CDO default values (not extracted) are unknown. Unseen enum strings almost
   certainly exist (e.g. only one file has `SWITCHING`, `SWITCH WEAPON` etc.).
5. **Struct GUID / tag-name suffixes**: the `Base_n_<hex>` suffixes and both `Events` struct
   guids are identical across all 20 Events-bearing files (and the raw-name files otherwise
   share the same framing). Whether they change in other builds or for other struct arrays is
   unknown. Safe writer strategy: patch values in a parsed model that keeps all original names,
   guids and header strings, then recompute sizes and `P`s (template-based editing).
6. **Inner tag types partially exercised**: `BoolProperty` inside a tag list (modelled as
   `flag + u8`, never observed in any file); plain `StructProperty` in a tag list (seen in
   `.map` tag lists, body kept opaque/raw); scalar-inner `ArrayProperty` in a tag list (seen in
   `.arenagm`, not modelled by the prototype's tag parser); `BoolProperty` nested inside those
   bodies; `VectorProperty`/`ObjectProperty`/`ByteProperty`/`EnumProperty` tags (never observed
   anywhere).
7. **Non-Scenario schemas**: property types for Map/Bot/Character/Weapon/LMP/TDS/Theme/Config/
   scns/arenagm/wspc classes were not extracted from their `.uasset` descriptors; only
   Scenario has full value typing. Shared framing and the payload record walk are verified on
   all 71 Trainer files + 41 Workshop `.scen` files. Nested tag bodies outside Scenario are
   kept opaque.
8. **Semantics**: meanings in the tables above are inferred from property names; e.g. what
   `MB_*` / `CS_*` stand for, what `SpawnOverlapProtectionShape = 0/1` means, how `BotsGroups`
   ids are assigned, and what `GameVersion` is compared against are not confirmed from
   Blueprint logic.
9. **Name-case quirk**: record #80 is `Cycle Bot Profiles Only with Events?` in 17 files and
   `Cycle Bot Profiles Only With Events?` in 3 files; the 4.27.2 class descriptor uses `With`.
   How UE/RamaSave resolves the lowercase variant is unknown; a reader must accept both and a
   writer must not silently normalize the spelling.
10. **Engine-era differences**: 4.26.1 files have 64 or 67 records, 4.27.2 files have 67–81;
    the payload header format and `P` logic are identical in both (verified by round-trip),
    but no non-Scenario value schema exists to compare older/newer semantics beyond names.
11. **The 4-byte zero tail** is presumably an end sentinel; always 0 in every parsed payload.
12. **Chunking**: all 43 `.scen` payloads are single records (≤46,515 B); only
    `workshop_cache.wspc` is multi-chunk (42 chunks of 0x20000). `chunk_size` other than
    0x20000 was never observed. A writer should still honor `chunk_size` from the source header
    and split payloads at that boundary.
13. **Events ambiguities**: `WhitelistedBots` holds 4 zero bytes (empty FString vs empty array;
    non-empty encoding unverified); optional `PointsBonusAmount`/`PointsPenaltyAmount` appear
    all-or-nothing as trailing fields in 6 files; `EventTriggeredAmount` is always 1 while every
    `EventsTriggered` array has 4 entries; `Enable Events?` is 0 in 19 of the 20 files carrying
    `Events`; `Events Amount` is 1 or 2 while `Events` always has 10 entries. Fields unused by
    an effect type (e.g. `Weapon` on `CYCLE BOTS`) are still present; whether other tools omit
    or reorder them is unknown.
14. **`Events` tag count variation**: only 6-tag and 8-tag triggered entries were observed; how
    a version with different optional fields would be laid out is unknown, so a reader should
    drive nested decoding from tag names/sizes as the prototype does.
15. **Duplicate payloads**: two byte-identical file pairs exist; which copy (if any) the game
    loads first, and whether file names are identifiers at all, is outside the format.

---

## 12. Writer invariants (checklist for the Rust implementation)

Model: `ContainerRecord { chunk_size, comp, uncomp }`, `SaveHeader`, `Record { name, p, value }`.
`SaveHeader` layout to reproduce exactly (§3): `total_minus4 u32, unk7 u32, ue4_version u32,
major u16, minor u16, patch u16, changelist u32, branch FString, zero32 u32, one8 u8,
class_path FString, end_marker u64, count u64`.

Writing a parsed/modified scenario:

1. Keep `SaveHeader` fields (`unk7`, `ue4_version`, `major/minor/patch`, `changelist`,
   `branch`, `zero32`, `one8`, `class_path`) and every record `name`, order, tag string and
   struct guid verbatim. Preserve the source's record subset and spelling: valid scenarios
   have 64–81 records in canonical order (§7); record #80 may be `...with...` or
   `...With...`. Do not add back optional records that were absent in the source, and do not
   assume record indices (look up by name; `Events` is optional).
2. Re-encode each record value from the typed model:
   - scalars per §4; `Array<scalar>` per §5.1; `Array<Struct>` per §6.3 (header fields and
     `count`, then one tag list per element).
   - tag lists per §6.1: finish each list with `enc_fstring("None")`; per type emit `flag = 0`
     for scalars/arrays; ordinary tag order is preserved. For `Events` outer elements emit the
     9 tags in order; for triggered elements emit the 6 required tags and, if the source had
     them, the 2 trailing Points* tags.
   - recompute: each tag's `size` (value-region length after `flag`; for a struct-array
     repeated tag, the byte length of all encoded element tag lists), `ArrayProperty.size =
     4 + len(rep_tag) + rep.size`, `rep.size = sum(len(encoded element tag list))`,
     `Array<Struct>.inner_size = sum(len(element tag list))`, and the enclosing header
     `inner_size = sum(element tag list)` for top-level struct arrays. Empty `FString` encodes
     as `i32 0` (4 zero bytes), which also covers the empty `WhitelistedBots` value.
3. Concatenate records; set `P = value_end − 4` (absolute payload offset) for every record;
   set `end_marker = P_last`, `count = records.len()`, `total_minus4 = payload_len − 4`
   (recompute the header after lengths are known); append the 4 zero bytes tail.
4. Container: split payload into `chunk_size` slices (0x20000 observed; a payload smaller than
   the chunk size is one record); per slice zlib-compress; header
   `(0x9E2A83C1, chunk_size, comp.len(), slice.len(), comp.len(), slice.len())`. Fresh zlib
   changes only `comp_size` at file offsets `0x10` and `0x20` (and the deflate stream), so
   header differs at those bytes, while all other header bytes stay identical (43/43 files).
   To reproduce a file byte-for-byte, keep the original compressed stream; payload-level
   round-trip is the encoder-independent guarantee.
5. Round-trip checks on read: duplicated sizes equal; inflate length == `uncomp_size`;
   `total_minus4 == payload_len − 4`; `end_marker == payload_len − 8`; last record
   `P == end_marker`; tail == `00000000`; first record starts right after header;
   `value_start ≤ P + 4 ≤ payload_len`; each record/value consumes exactly its bytes.
   On write, self-check `decode_payload(encode_payload(x)) == x` for the typed value model and
   compare re-encoded payload bytes with the source when no edits were made.

Reproducible verification in `scripts/decod_scen.py`:

```
python scripts/decod_scen.py FILE [--json [OUT]] [--no-dump] [--structs] [--roundtrip]
python scripts/decod_scen.py --check-corpus PATH [PATH ...] [--verbose]
```

Single-file mode decodes and re-encodes the payload (default; `--roundtrip` is accepted and
explicit), reports identity, and exits 0 only if the payload is byte-identical. `--json`
without a value prints JSON to stdout and suppresses human output; `--json OUT` writes OUT.
Untyped classes are dumped as raw records and skip value re-encoding (exit 0).

Corpus mode (all 43 `.scen` = 2 in `Trainer` + 41 in Workshop content) prints totals and any
failures; with the corpus on disk:

```
python scripts/decod_scen.py --check-corpus \
  "C:/Program Files (x86)/Steam/steamapps/common/Aimbeast/Aimbeast/Trainer" \
  "C:/Program Files (x86)/Steam/steamapps/workshop/content/1100990"
```

Result: 43/43 decoded OK, 43/43 payload re-encode byte-identical, 43/43 container round-trip
(fresh zlib inflates to the payload), 0/43 header byte-identical, 43/43 header byte-identical
except `comp_size` fields `0x10`/`0x20`, 0/43 file byte-identical, fresh-zlib compressed
stream delta −41..+17 bytes (0/43 same length), failures 0. Single-file run on
`Trainer/Scenarios/SPHERE FRENZY - Only 5.scen` reports payload IDENTICAL (40,801 bytes, 81
records); first file-byte difference is at `0x10`.
