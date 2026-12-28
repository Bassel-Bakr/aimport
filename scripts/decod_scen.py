#!/usr/bin/env python3
"""
Aimbeast SGO file codec -- prototype decoder + encoder for .scen and friends.

Covers the container format, the save-system payload header and the UE4
tagged-property style records used by Aimbeast's SGO assets (.scen, .map,
.bot, .char, .weap, .scns, .cfg, .wspc, .arenagm).

Usage:
    python decod_scen.py FILE [--json [OUT]] [--no-dump] [--structs] [--roundtrip]
    python decod_scen.py --check-corpus PATH [PATH ...] [--verbose]

`--json` without a value writes JSON to stdout; `--json OUT` writes OUT.
`--check-corpus` recursively scans every `.scen` under each PATH (file or
directory), decodes and re-encodes it, and prints aggregate round-trip totals.

Exit code 0 when the decoded payload re-encodes byte-identically.
"""
import argparse
import json
import os
import struct
import sys
import zlib
from dataclasses import dataclass, field
from typing import Any, List, Optional, Tuple

MAGIC = 0x9E2A83C1
DEFAULT_CHUNK = 0x20000  # 131072

# ---------------------------------------------------------------------------
# primitives
# ---------------------------------------------------------------------------

def f32(x: bytes) -> float:
    """Decode one little-endian IEEE-754 f32 from 4 bytes."""
    return struct.unpack("<f", x)[0]


def enc_fstring(s: str) -> bytes:
    """Encode a UE4 ASCII FString (i32 length incl. NUL; empty string is a single 0 length)."""
    if s == "":
        return b"\x00\x00\x00\x00"  # empty FString: length 0, no terminator byte
    b = s.encode("latin1") + b"\x00"
    return struct.pack("<i", len(b)) + b


class Reader:
    """Bounds-checked little-endian cursor over a bytes buffer."""

    def __init__(self, data: bytes, pos: int = 0):
        """Store the buffer and initial read offset."""
        self.d = data
        self.p = pos

    def take(self, n: int) -> bytes:
        """Read exactly n bytes, raising ValueError if the range exceeds the buffer."""
        if n < 0 or self.p + n > len(self.d):
            raise ValueError(f"read {n} bytes at {self.p:#x} past end {len(self.d):#x}")
        v = self.d[self.p:self.p + n]
        self.p += n
        return v

    def i32(self) -> int:
        """Read a signed 32-bit little-endian integer."""
        return struct.unpack("<i", self.take(4))[0]

    def u32(self) -> int:
        """Read an unsigned 32-bit little-endian integer."""
        return struct.unpack("<I", self.take(4))[0]

    def u64(self) -> int:
        """Read an unsigned 64-bit little-endian integer."""
        return struct.unpack("<Q", self.take(8))[0]

    def u16(self) -> int:
        """Read an unsigned 16-bit little-endian integer."""
        return struct.unpack("<H", self.take(2))[0]

    def u8(self) -> int:
        """Read one unsigned byte."""
        return self.take(1)[0]

    def fstring(self) -> str:
        """Read a UE4 FString: i32 length; 0 = empty, <0 = UTF-16LE, >0 = Latin-1 + NUL."""
        n = self.i32()
        if n == 0:
            return ""
        if n < 0:  # UTF-16
            raw = self.take((-n) * 2)
            return raw.decode("utf-16le").rstrip("\x00")
        raw = self.take(n)
        return raw[:-1].decode("latin1")

    def f32(self) -> float:
        """Read a little-endian f32."""
        return struct.unpack("<f", self.take(4))[0]


# ---------------------------------------------------------------------------
# container: 48-byte record header + zlib stream, concatenated
# ---------------------------------------------------------------------------

@dataclass
class ContainerRecord:
    """One decoded container record: 48-byte header fields plus compressed and inflated bytes."""
    magic: int
    chunk_size: int
    comp_size: int
    uncomp_size: int
    comp_size2: int
    uncomp_size2: int
    comp: bytes
    raw: bytes


def decode_container(data: bytes) -> Tuple[List[ContainerRecord], bytes]:
    """Split data into concatenated 48-byte-headed zlib records and return (records, joined payload)."""
    recs: List[ContainerRecord] = []
    payload = bytearray()
    pos = 0
    while pos < len(data):
        if len(data) - pos < 48:
            raise ValueError(f"truncated record header at {pos:#x}")
        magic, chunk, cs, us, cs2, us2 = struct.unpack_from("<6Q", data, pos)
        if magic != MAGIC:
            raise ValueError(f"bad magic {magic:#x} at {pos:#x}")
        if cs != cs2 or us != us2:
            raise ValueError(f"duplicated sizes differ at {pos:#x}: {cs},{us} vs {cs2},{us2}")
        if chunk == 0:
            raise ValueError(f"chunk size 0 at {pos:#x}")
        comp = data[pos + 48:pos + 48 + cs]
        if len(comp) != cs:
            raise ValueError(f"truncated compressed payload at {pos:#x}")
        raw = zlib.decompress(comp)
        if len(raw) != us:
            raise ValueError(f"uncompressed size mismatch at {pos:#x}: zlib={len(raw)} hdr={us}")
        recs.append(ContainerRecord(magic, chunk, cs, us, cs2, us2, comp, raw))
        payload += raw
        pos += 48 + cs
    return recs, bytes(payload)


def encode_container(payload: bytes, chunk_size: int = DEFAULT_CHUNK,
                     level: int = 6) -> bytes:
    """Re-emit the container.  NOTE: compressed bytes depend on the zlib
    implementation; Python's zlib produces a valid stream that decompresses
    to `payload` byte-identically, but not the exact same deflate bytes as
    the original file (see roundtrip report)."""
    out = bytearray()
    for off in range(0, max(len(payload), 1), chunk_size):
        chunk = payload[off:off + chunk_size]
        comp = zlib.compress(chunk, level)
        out += struct.pack("<6Q", MAGIC, chunk_size, len(comp), len(chunk),
                           len(comp), len(chunk))
        out += comp
    return bytes(out)


# ---------------------------------------------------------------------------
# payload header
# ---------------------------------------------------------------------------

@dataclass
class SaveHeader:
    """Decoded save-system payload header (fixed fields, engine version, class path, end marker, count)."""
    total_minus4: int      # payload_len - 4
    unk7: int              # always 7 in observed files
    ue4_version: int       # 522 in all observed files
    major: int
    minor: int
    patch: int
    changelist: int        # 0 in all observed files
    branch: str            # "++UE4+Release-4.27" / "++UE4+Release-4.26"
    zero32: int            # always 0
    one8: int              # always 1
    class_path: str        # e.g. /Game/Aimbeast/SGOs/Scenario.Scenario_C
    end_marker: int        # payload_len - 8  (== P of last record)
    count: int             # number of top-level records


def parse_header(r: Reader) -> SaveHeader:
    """Parse the save-system header fields from r into a SaveHeader."""
    h = SaveHeader(
        total_minus4=r.u32(), unk7=r.u32(), ue4_version=r.u32(),
        major=r.u16(), minor=r.u16(), patch=r.u16(), changelist=r.u32(),
        branch=r.fstring(), zero32=r.u32(), one8=r.u8(),
        class_path=r.fstring(), end_marker=r.u64(), count=r.u64())
    return h


def encode_header(h: SaveHeader) -> bytes:
    """Serialize a SaveHeader exactly as parsed (branch FString plus fixed fields)."""
    return (struct.pack("<IIIHHHI", h.total_minus4, h.unk7, h.ue4_version,
                        h.major, h.minor, h.patch, h.changelist)
            + enc_fstring(h.branch)
            + struct.pack("<IB", h.zero32, h.one8)
            + enc_fstring(h.class_path)
            + struct.pack("<QQ", h.end_marker, h.count))


# ---------------------------------------------------------------------------
# typed values
# ---------------------------------------------------------------------------

@dataclass
class Val:
    """Decoded typed value: scalar, scalar array, or top-level struct array with element tag lists."""
    kind: str
    v: Any
    raw: bytes = b""
    # struct-array extended header (top-level Arrays of structs)
    inner_name: Optional[str] = None
    inner_size: Optional[int] = None
    inner_index: Optional[int] = None
    struct_name: Optional[str] = None
    struct_guid: Optional[bytes] = None
    struct_flag: Optional[int] = None
    elems: List[List["Tag"]] = field(default_factory=list)


@dataclass
class Tag:
    """One tagged property or struct-array header with type extras, optional value, and raw bytes."""
    name: str
    type: str
    size: int
    array_index: int
    flag: int = 0
    # StructProperty extras
    struct_name: Optional[str] = None
    struct_guid: Optional[bytes] = None
    struct_flag: Optional[int] = None
    # ArrayProperty extras
    inner_type: Optional[str] = None
    inner_flag: Optional[int] = None
    count: Optional[int] = None
    rep: Optional["Tag"] = None          # repeated struct tag
    elems: List[List["Tag"]] = field(default_factory=list)
    # scalar value
    value: Any = None
    raw_body: Optional[bytes] = None


def parse_scalar(ty: str, r: Reader) -> Any:
    """Decode a schema scalar type (Str, Int, Float, Bool, Vector) from r."""
    if ty == "Str":
        return r.fstring()
    if ty == "Int":
        return r.i32()
    if ty == "Float":
        return r.f32()
    if ty == "Bool":
        return r.u8()
    if ty == "Vector":
        return (r.f32(), r.f32(), r.f32())
    raise ValueError(f"unknown scalar type {ty}")


def encode_scalar(ty: str, v: Any) -> bytes:
    """Encode a schema scalar type (Str, Int, Float, Bool, Vector) back to bytes."""
    if ty == "Str":
        return enc_fstring(v)
    if ty == "Int":
        return struct.pack("<i", v)
    if ty == "Float":
        return struct.pack("<f", v)
    if ty == "Bool":
        return struct.pack("<B", v)
    if ty == "Vector":
        return struct.pack("<3f", *v)
    raise ValueError(f"unknown scalar type {ty}")


def parse_tag_list(r: Reader) -> List[Tag]:
    """A FPropertyTag-like list terminated by FString 'None'."""
    tags: List[Tag] = []
    while True:
        start = r.p
        name = r.fstring()
        if name == "None":
            return tags
        t = Tag(name=name, type="", size=0, array_index=0)
        t.type = r.fstring()
        t.size = r.i32()
        t.array_index = r.i32()
        if t.type == "StructProperty":
            t.struct_name = r.fstring()
            t.struct_guid = r.take(16)
            t.struct_flag = r.u8()
            t.raw_body = r.take(t.size)  # nested plain struct body: kept verbatim
        elif t.type == "ArrayProperty":
            t.inner_type = r.fstring()
            t.flag = r.u8()
            t.count = r.i32()
            if t.inner_type == "StructProperty":
                t.rep = parse_struct_tag_header(r)
                for _ in range(t.count):
                    t.elems.append(parse_tag_list(r))
            else:
                # scalar inner array: unknown exact shape, keep raw size bytes
                raise ValueError(f"scalar ArrayProperty inner={t.inner_type!r} not modelled at {r.p:#x}")
        elif t.type == "StrProperty":
            t.flag = r.u8()
            t.value = r.fstring()
        elif t.type == "IntProperty":
            t.flag = r.u8()
            t.value = r.i32()
        elif t.type == "FloatProperty":
            t.flag = r.u8()
            t.value = r.f32()
        elif t.type == "BoolProperty":
            t.flag = r.u8()
            t.value = r.u8()
        else:
            raise ValueError(f"unknown inner tag type {t.type!r} at {r.p:#x}")
        tags.append(t)


def parse_struct_tag_header(r: Reader) -> Tag:
    """Parse the repeated StructProperty header (name, type, size, index, struct name, guid, flag)."""
    t = Tag(name=r.fstring(), type=r.fstring(), size=r.i32(), array_index=r.i32())
    if t.type != "StructProperty":
        raise ValueError(f"expected StructProperty, got {t.type!r} at {r.p:#x}")
    t.struct_name = r.fstring()
    t.struct_guid = r.take(16)
    t.struct_flag = r.u8()
    return t


def encode_tag(t: Tag) -> bytes:
    """Encode one tag header plus payload (or scalar ArrayProperty, which raises)."""
    out = bytearray()
    out += enc_fstring(t.name) + enc_fstring(t.type)
    out += struct.pack("<ii", t.size, t.array_index)
    if t.type == "StructProperty":
        out += enc_fstring(t.struct_name) + t.struct_guid + bytes([t.struct_flag])
        if t.raw_body is not None:
            out += t.raw_body
        return bytes(out)
    if t.type == "ArrayProperty":
        out += enc_fstring(t.inner_type) + bytes([t.flag])
        out += struct.pack("<i", t.count)
        if t.inner_type == "StructProperty":
            out += encode_tag(t.rep)
            for el in t.elems:
                out += encode_tag_list(el)
        else:
            raise ValueError("scalar ArrayProperty inside tag list: raw body not modelled")
    elif t.type == "StrProperty":
        out += bytes([t.flag]) + enc_fstring(t.value)
    elif t.type == "IntProperty":
        out += bytes([t.flag]) + struct.pack("<i", t.value)
    elif t.type == "FloatProperty":
        out += bytes([t.flag]) + struct.pack("<f", t.value)
    elif t.type == "BoolProperty":
        out += bytes([t.flag]) + struct.pack("<B", t.value)
    elif False:
        pass
    elif t.type == "IntProperty":
        out += struct.pack("<i", t.value)
    elif t.type == "FloatProperty":
        out += struct.pack("<f", t.value)
    elif t.type == "BoolProperty":
        out += struct.pack("<B", t.value)
    else:
        raise ValueError(f"unknown tag type {t.type!r}")
    return bytes(out)


def encode_tag_list(tags: List[Tag]) -> bytes:
    """Encode tags followed by the terminating 'None' FString."""
    return b"".join(encode_tag(t) for t in tags) + enc_fstring("None")


# ---------------------------------------------------------------------------
# Scenario schema (extracted from Scenario.uasset property descriptors)
# ---------------------------------------------------------------------------

SCENARIO_SCHEMA = {
    "ScenarioType": "Str", "Difficulty": "Str", "CharacterProfile": "Str",
    "TimeScale": "Float", "GravityMultiplier": "Float",
    "OnlyHeadshot?": "Bool", "InfiniteTime?": "Bool", "TimeLimit": "Float",
    "KillLimit?": "Bool", "KillLimit": "Float",
    "Map": "Str", "MapScale": "Float",
    "Bots": "Array<Str>", "BotsWeight": "Array<Float>",
    "BotNumber": "Int", "SpawningSystem": "Str",
    "CustomSpawnDelay?": "Bool", "CustomSpawnDelay": "Float",
    "CustomSpawnDelayMax": "Float", "SkipFirstSpawnDelay?": "Bool",
    "Enable Spawn Bots Threshold?": "Bool", "Spawn Bots Threshold": "Float",
    "SpawnInOrderID?": "Bool", "SpawnInOrderBots?": "Bool",
    "CycleBotProfiles?": "Bool", "OnBotCycleFinished": "Str",
    "DisableSpawnOverlapProtection?": "Bool",
    "SpawnOverlapProtectionDurationType": "Str",
    "SpawnOverlapProtectionTime": "Float",
    "SpawnOverlapProtectionShape": "Int",
    "SpawnOverlapProtectionRadius": "Float",
    "SpawnOverlapProtectionBoxScale": "Vector",
    "SpawnOverlapProtectionRefreshBeforeSpawning?": "Bool",
    "SpawnCollisionHandling": "Str", "ScoringSystem": "Str",
    "ScorePerKill": "Float", "DivideByLifetime(ScorePerKill)": "Bool",
    "ScorePerBodyHit": "Float", "ScorePerHeadshot": "Float",
    "PrimaryScoreMultiplier": "Str", "SecondaryScoreMultiplier": "Str",
    "MB_TimeRange_1": "Float", "MB_TimeRange_2": "Float",
    "MB_TimeRange_3": "Float", "MB_TimeRange_4": "Float",
    "MB_RangeMultiplier_1": "Float", "MB_RangeMultiplier_2": "Float",
    "MB_RangeMultiplier_3": "Float", "MB_RangeMultiplier_4": "Float",
    "MB_MinValidTime": "Float", "MB_ValidTimeLimit": "Float",
    "MB_BonusPoints": "Float", "MB_CheckInterval": "Float",
    "CS_BotLeftMov": "Str", "CS_BotRightMov": "Str", "CS_BotForwardMov": "Str",
    "CS_BotForwardLeftMov": "Str", "CS_BotForwardRightMov": "Str",
    "CS_BotBackMov": "Str", "CS_BotBackLeftMov": "Str",
    "CS_BotBackRightMov": "Str", "CS_BonusPoints": "Float",
    "CS_CheckInterval": "Float",
    "StrafeMovementSpeedThreshold": "Float",
    "MP_MinValidStrafeTime": "Float", "MP_ValidStrafeTimeLimit": "Float",
    "MP_MaxTimeWithStrafeTimeBelowMinTime": "Float",
    "MP_InvalidDirectionMaxTime": "Float", "MP_PointsPenalty": "Float",
    "MP_PointsPenaltyInterval": "Float",
    "DisablePlayerMovement?": "Bool", "DisableThirdPerson?": "Bool",
    "RandomizeInitialPlayerSpawnPoint": "Bool", "FixedHFOVRange?": "Bool",
    "HFOVRangeMin": "Float", "HFOVRangeMax": "Float",
    "EnableTimeCap?": "Bool", "TimeCap": "Float",
    "EndGameOnMiss?": "Bool", "EndGameOnMissCount": "Float",
    "BotsGroups": "Array<Int>", "OnPlayerDeath": "Str",
    "DistanceTraveledLimit": "Float",
    "Enable Events?": "Bool", "Events Amount": "Int",
    "Events": "Array<Struct>",
    # note: .scen spells it "with" (lowercase); Scenario.uasset has "With"
    "Cycle Bot Profiles Only with Events?": "Bool",
    "Cycle Bot Profiles Only With Events?": "Bool",
    # not in Scenario.uasset (appended by a newer game build)
    "GameVersion": "Float",
}


def parse_value(ty: str, raw: bytes) -> Val:
    """Decode a top-level record value for schema type ty and require all raw bytes to be consumed."""
    r = Reader(raw)
    if ty in ("Bool", "Int", "Float", "Str", "Vector"):
        v = Val(ty, parse_scalar(ty, r), raw)
    elif ty.startswith("Array<"):
        inner = ty[6:-1]
        if inner == "Struct":
            v = Val(ty, None, raw)
            count = r.u32()
            v.inner_name = r.fstring()
            expect = r.fstring()
            if expect != "StructProperty":
                raise ValueError(f"expected StructProperty, got {expect!r}")
            v.inner_size = r.i32()
            v.inner_index = r.i32()
            v.struct_name = r.fstring()
            v.struct_guid = r.take(16)
            v.struct_flag = r.u8()
            v.v = count
            for _ in range(count):
                v.elems.append(parse_tag_list(r))
        else:
            count = r.u32()
            items = [parse_scalar(inner, r) for _ in range(count)]
            v = Val(ty, items, raw)
    else:
        raise ValueError(f"unknown type {ty}")
    if r.p != len(raw):
        raise ValueError(f"{ty}: parsed {r.p} of {len(raw)} bytes")
    return v


def encode_value(ty: str, v: Val) -> bytes:
    """Encode a typed top-level record value for schema type ty."""
    if ty in ("Bool", "Int", "Float", "Str", "Vector"):
        return encode_scalar(ty, v.v)
    if ty.startswith("Array<"):
        inner = ty[6:-1]
        if inner == "Struct":
            out = bytearray()
            out += struct.pack("<I", v.v)
            out += enc_fstring(v.inner_name) + enc_fstring("StructProperty")
            out += struct.pack("<ii", v.inner_size, v.inner_index)
            out += enc_fstring(v.struct_name) + v.struct_guid + bytes([v.struct_flag])
            for el in v.elems:
                out += encode_tag_list(el)
            return bytes(out)
        return struct.pack("<I", len(v.v)) + b"".join(encode_scalar(inner, x) for x in v.v)
    raise ValueError(ty)


# ---------------------------------------------------------------------------
# top-level records
# ---------------------------------------------------------------------------

@dataclass
class Record:
    """Top-level payload record: name, P offset (value_end-4), schema type, start offset, value or raw bytes."""
    name: str
    p: int                 # absolute payload offset == value_end - 4
    ty: str                # schema type or "Raw"
    start: int
    val: Optional[Val] = None
    raw: bytes = b""


def parse_payload(payload: bytes, schema: Optional[dict]):
    """Parse payload header and record chain, validating lengths, P bounds, end marker, and zero tail."""
    r = Reader(payload)
    hdr = parse_header(r)
    hdr_end = r.p
    if hdr.total_minus4 != len(payload) - 4:
        raise ValueError(f"total_minus4={hdr.total_minus4} != payload_len-4 ({len(payload) - 4})")
    if hdr.end_marker != len(payload) - 8:
        raise ValueError(f"end_marker={hdr.end_marker:#x} != payload_len-8 ({len(payload) - 8:#x})")
    records: List[Record] = []
    for _ in range(hdr.count):
        name = r.fstring()
        P = r.u64()
        val_start = r.p
        val_end = P + 4
        if val_end < val_start or val_end > len(payload):
            raise ValueError(f"record {name!r}: bad P={P} (start {val_start:#x}, payload {len(payload):#x})")
        raw = payload[val_start:val_end]
        ty = schema.get(name, "Raw") if schema else "Raw"
        rec = Record(name=name, p=P, ty=ty, start=val_start, raw=raw)
        if ty != "Raw":
            rec.val = parse_value(ty, raw)
        records.append(rec)
        r.p = val_end
    if records and records[-1].p != hdr.end_marker:
        raise ValueError(f"last P={records[-1].p:#x} != end_marker={hdr.end_marker:#x}")
    tail = payload[r.p:]
    if tail != b"\x00\x00\x00\x00":
        raise ValueError(f"unexpected payload tail {tail.hex()} (expected 00000000)")
    return hdr, hdr_end, records, tail


def encode_payload(hdr: SaveHeader, hdr_end: int, records: List[Record],
                   tail: bytes) -> bytes:
    """Re-encode the payload.  P is recomputed as value_end - 4."""
    hb = encode_header(hdr)
    if len(hb) != hdr_end:
        raise ValueError(f"header re-encode length {len(hb)} != {hdr_end}")
    body = bytearray()
    for rec in records:
        val = encode_value(rec.ty, rec.val) if rec.val is not None else rec.raw
        body += enc_fstring(rec.name)
        value_end = len(hb) + len(body) + 8 + len(val)
        body += struct.pack("<Q", value_end - 4)
        body += val
    payload_len = len(hb) + len(body) + len(tail)
    new_hdr = SaveHeader(
        total_minus4=payload_len - 4,
        unk7=hdr.unk7,
        ue4_version=hdr.ue4_version,
        major=hdr.major,
        minor=hdr.minor,
        patch=hdr.patch,
        changelist=hdr.changelist,
        branch=hdr.branch,
        zero32=hdr.zero32,
        one8=hdr.one8,
        class_path=hdr.class_path,
        end_marker=payload_len - 8,
        count=len(records),
    )
    hb2 = encode_header(new_hdr)
    if len(hb2) != hdr_end:
        raise ValueError(f"recomputed header length {len(hb2)} != {hdr_end}")
    return hb2 + bytes(body) + tail


# ---------------------------------------------------------------------------
# dumping
# ---------------------------------------------------------------------------

def fmt_val(ty: str, v: Val):
    """Format a typed value for human-readable dump output."""
    if ty == "Float":
        return f"{v.v!r}"
    if ty == "Vector":
        return f"({v.v[0]:g}, {v.v[1]:g}, {v.v[2]:g})"
    if ty.startswith("Array<") and v.v is not None and not isinstance(v.v, int):
        if ty == "Array<Float>":
            return "[" + ", ".join(f"{x:g}" for x in v.v) + "]"
        return repr(v.v)
    if ty == "Array<Struct>":
        return f"<struct array {v.v} x {v.struct_name} size={v.inner_size}>"
    return repr(v.v)


def fmt_tag(t: Tag, indent: int):
    """Format one tag (recursively for struct-array elements) as dump lines at indent."""
    pad = "  " * indent
    if t.type == "ArrayProperty":
        s = f"{pad}{t.name} [ArrayProperty] size={t.size} inner={t.inner_type} count={t.count}"
        if t.rep is not None:
            s += f" struct={t.rep.struct_name} guid={t.rep.struct_guid.hex()}"
        out = [s]
        for i, el in enumerate(t.elems):
            out.append(f"{pad}  [{i}]")
            for sub in el:
                out.extend(fmt_tag(sub, indent + 2))
        return out
    if t.type == "StructProperty":
        return [f"{pad}{t.name} [StructProperty] size={t.size} struct={t.struct_name} guid={t.struct_guid.hex()} (raw)"]
    return [f"{pad}{t.name} [{t.type}] size={t.size} = {t.value!r}"]


def dump(hdr: SaveHeader, hdr_end: int, records: List[Record], tail: bytes,
         show_structs: bool = False):
    """Print the human-readable header and record dump."""
    print(f"header: ue4={hdr.ue4_version} ({hdr.major}.{hdr.minor}.{hdr.patch}) "
          f"branch={hdr.branch!r} class={hdr.class_path!r} count={hdr.count} "
          f"end_marker={hdr.end_marker:#x} total_minus4={hdr.total_minus4} unk7={hdr.unk7}")
    for rec in records:
        if rec.ty == "Raw":
            head = rec.raw[:24].hex()
            print(f"  {rec.name} [raw {len(rec.raw)}B] {head}{'...' if len(rec.raw) > 24 else ''}")
        elif rec.ty == "Array<Struct>" and show_structs:
            v = rec.val
            print(f"  {rec.name} [Array<Struct {v.struct_name}> count={v.v} inner_size={v.inner_size} guid={v.struct_guid.hex()}]")
            for i, el in enumerate(v.elems):
                print(f"    [{i}]")
                for t in el:
                    for line in fmt_tag(t, 3):
                        print(line)
        else:
            print(f"  {rec.name} [{rec.ty}] = {fmt_val(rec.ty, rec.val)}")
    if tail:
        print(f"tail: {tail.hex()}")


# ---------------------------------------------------------------------------
# JSON dump
# ---------------------------------------------------------------------------

def tag_to_json(t: Tag):
    """Convert a Tag (recursively for struct-array elements) to a JSON-serialisable dict."""
    d = {"name": t.name, "type": t.type, "size": t.size}
    if t.type == "ArrayProperty":
        d.update(inner_type=t.inner_type, count=t.count)
        if t.rep is not None:
            d["struct_name"] = t.rep.struct_name
        d["elements"] = [[tag_to_json(s) for s in el] for el in t.elems]
    elif t.type == "StructProperty":
        d.update(struct_name=t.struct_name, guid=t.struct_guid.hex())
    else:
        d["value"] = t.value
    return d


def records_to_json(hdr: SaveHeader, records: List[Record]):
    """Build the JSON document for a parsed file: class path, UE4 version, and properties."""
    out = {"class_path": hdr.class_path, "ue4_version": hdr.ue4_version,
           "properties": {}}
    for rec in records:
        if rec.ty == "Raw":
            out["properties"][rec.name] = {"type": "Raw", "size": len(rec.raw)}
        elif rec.ty == "Array<Struct>":
            v = rec.val
            out["properties"][rec.name] = {
                "type": rec.ty, "struct_name": v.struct_name,
                "elements": [[tag_to_json(s) for s in el] for el in v.elems]}
        elif rec.ty == "Vector":
            out["properties"][rec.name] = {"type": rec.ty, "value": list(rec.val.v)}
        else:
            out["properties"][rec.name] = {"type": rec.ty, "value": rec.val.v}
    return out


# ---------------------------------------------------------------------------
# main
# ---------------------------------------------------------------------------

def detect_schema(class_path: str) -> Optional[dict]:
    """Return the property schema dict for a class path, or None for untyped classes."""
    if class_path.endswith("Scenario.Scenario_C"):
        return SCENARIO_SCHEMA
    return None


COMP_SIZE_OFFSETS = frozenset(range(0x10, 0x18)) | frozenset(range(0x20, 0x28))


def header_noncomp_equal(a: bytes, b: bytes) -> bool:
    """Compare the 48-byte container headers ignoring the two comp_size u64 fields."""
    if len(a) < 48 or len(b) < 48:
        return False
    return all(a[i] == b[i] for i in range(48) if i not in COMP_SIZE_OFFSETS)


def load_file(path: str):
    """Read and decode a container file and, when known, parse its payload with the schema."""
    data = open(path, "rb").read()
    recs, payload = decode_container(data)
    hdr, hdr_end, records, tail = parse_payload(payload, None)
    schema = detect_schema(hdr.class_path)
    if schema is not None:
        hdr, hdr_end, records, tail = parse_payload(payload, schema)
    return data, recs, payload, hdr, hdr_end, records, tail, schema


def check_corpus(paths, verbose: bool = False) -> int:
    """Recursively round-trip every .scen under paths; print totals; return 0 when all checks pass."""
    files = []
    for arg in paths:
        if os.path.isdir(arg):
            for dp, _dn, fn in os.walk(arg):
                for f in fn:
                    if f.lower().endswith(".scen"):
                        files.append(os.path.abspath(os.path.join(dp, f)))
        elif os.path.isfile(arg):
            files.append(os.path.abspath(arg))
        else:
            print(f"check-corpus: no such path: {arg}")
            return 1
    files = sorted(set(files))
    n = len(files)
    print(f"corpus: {n} .scen file(s) from {len(paths)} path(s)")
    if n == 0:
        print("failures: no .scen files found")
        return 1

    decoded = payload_ok = container_ok = header_nc = header_exact = file_eq = 0
    deltas = []
    failures = []
    for p in files:
        try:
            data, recs, payload, hdr, hdr_end, records, tail, schema = load_file(p)
            if schema is None:
                raise ValueError(f"unsupported class_path {hdr.class_path!r}")
            decoded += 1
            payload2 = encode_payload(hdr, hdr_end, records, tail)
            p_ok = payload2 == payload
            if p_ok:
                payload_ok += 1
            chunk = recs[0].chunk_size if recs else DEFAULT_CHUNK
            re_file = encode_container(payload2, chunk)
            recs2, payload3 = decode_container(re_file)
            c_ok = payload3 == payload and len(recs2) == len(recs)
            if c_ok:
                container_ok += 1
            h_exact = re_file[:48] == data[:48]
            if h_exact:
                header_exact += 1
            h_nc = header_noncomp_equal(data, re_file)
            if h_nc:
                header_nc += 1
            f_eq = re_file == data
            if f_eq:
                file_eq += 1
            if len(recs) == 1:
                delta = (len(re_file) - 48) - (len(data) - 48)
                deltas.append(delta)
            else:
                delta = None
            if verbose or not (p_ok and c_ok and h_nc):
                d = f"{delta:+d}" if delta is not None else "n/a"
                print(f"  {p}: payload={p_ok} container={c_ok} header_noncomp={h_nc} "
                      f"header_exact={h_exact} comp_delta={d}")
            if not p_ok:
                k = next((i for i in range(min(len(payload), len(payload2)))
                          if payload[i] != payload2[i]), min(len(payload), len(payload2)))
                failures.append((p, f"payload diverges at {k:#x} "
                                    f"(orig {len(payload)}B, new {len(payload2)}B)"))
            if not c_ok:
                failures.append((p, "container round-trip inflate mismatch"))
            if not h_nc:
                offs = [i for i in range(min(48, len(data), len(re_file)))
                        if data[i] != re_file[i]]
                failures.append((p, "non-compressed header fields differ at "
                                    + ",".join(hex(x) for x in offs)))
        except Exception as e:  # noqa: BLE001
            failures.append((p, f"{type(e).__name__}: {e}"))

    print(f"decoded OK: {decoded}/{n}")
    print(f"payload re-encode byte-identical: {payload_ok}/{n}")
    print(f"container round-trip (fresh zlib inflates to payload): {container_ok}/{n}")
    print(f"header byte-identical (fresh zlib): {header_exact}/{n}")
    print(f"header byte-identical except comp_size fields 0x10/0x20: {header_nc}/{n}")
    print(f"file byte-identical: {file_eq}/{n}")
    if deltas:
        same = sum(1 for d in deltas if d == 0)
        print(f"fresh-zlib compressed stream delta: min={min(deltas):+d}, "
              f"max={max(deltas):+d}, same-length={same}/{len(deltas)}")
    if header_nc == n and header_exact < n:
        print("note: fresh zlib changes only the derived comp_size fields (0x10, 0x20); "
              "retaining the original compressed stream would keep the 48-byte header identical")
    if failures:
        print(f"failures: {len(failures)}")
        for p, why in failures:
            print(f"  FAIL {p}: {why}")
    else:
        print("failures: 0")
    ok = (not failures and decoded == n and payload_ok == n
          and container_ok == n and header_nc == n)
    return 0 if ok else 1


def main(argv=None) -> int:
    """CLI entry point: single-file decode/JSON/round-trip or --check-corpus mode."""
    ap = argparse.ArgumentParser(description=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("file", nargs="?", help="SGO file to decode")
    ap.add_argument("--no-dump", action="store_true")
    ap.add_argument("--structs", action="store_true", help="expand struct-array contents")
    ap.add_argument("--json", nargs="?", const="-", default=None, metavar="OUT",
                    help="emit JSON dump (stdout when no OUT is given)")
    ap.add_argument("--roundtrip", action="store_true",
                    help="verify decode -> encode round-trip (also done by default for typed files)")
    ap.add_argument("--check-corpus", nargs="+", metavar="PATH",
                    help="recursively check every .scen under PATH(s) and print totals")
    ap.add_argument("--verbose", action="store_true",
                    help="with --check-corpus, print one status line per file")
    args = ap.parse_args(argv)

    if args.check_corpus:
        if args.file is not None:
            ap.error("FILE cannot be combined with --check-corpus")
        return check_corpus(args.check_corpus, verbose=args.verbose)
    if args.file is None:
        ap.error("FILE is required (or use --check-corpus PATH [PATH ...])")

    quiet = args.json == "-"
    data = open(args.file, "rb").read()
    recs, payload = decode_container(data)
    if not quiet:
        print(f"container: {len(data)} bytes, {len(recs)} record(s), payload {len(payload)} bytes")
        for i, rec in enumerate(recs):
            print(f"  rec[{i}] chunk={rec.chunk_size:#x} comp={rec.comp_size} uncomp={rec.uncomp_size}")
    hdr, hdr_end, records, tail = parse_payload(payload, None)
    schema = detect_schema(hdr.class_path)
    if schema is not None:
        hdr, hdr_end, records, tail = parse_payload(payload, schema)
    if not quiet and not args.no_dump:
        dump(hdr, hdr_end, records, tail, show_structs=args.structs)
    if args.json:
        doc_json = records_to_json(hdr, records)
        if quiet:
            json.dump(doc_json, sys.stdout, indent=2)
            sys.stdout.write("\n")
        else:
            with open(args.json, "w", encoding="utf-8") as f:
                json.dump(doc_json, f, indent=2)
            print(f"wrote {args.json}")

    # ---- round-trip verification ----
    def emit(msg: str):
        """Print msg to stdout unless quiet mode (JSON to stdout) is active."""
        if not quiet:
            print(msg)

    status = 0
    if schema is None:
        emit("round-trip: skipped value re-encoding (no schema for this class); raw records cannot be "
             "re-emitted without their lengths")
        return 0
    try:
        payload2 = encode_payload(hdr, hdr_end, records, tail)
    except Exception as e:  # noqa: BLE001
        emit(f"round-trip FAILED (encode error): {e}")
        if quiet:
            print(f"round-trip FAILED (encode error): {e}", file=sys.stderr)
        return 1
    if payload2 == payload:
        emit(f"round-trip payload: IDENTICAL ({len(payload)} bytes, {len(records)} records)")
    else:
        status = 1
        n = min(len(payload), len(payload2))
        first = next((i for i in range(n) if payload[i] != payload2[i]), n)
        emit(f"round-trip payload: DIVERGES at {first:#x} (orig {len(payload)}B, new {len(payload2)}B)")
        emit(f"  orig: {payload[first:first+32].hex()}")
        emit(f"  new : {payload2[first:first+32].hex()}")
    # per-record value check
    for rec in records:
        if rec.val is None:
            continue
        enc = encode_value(rec.ty, rec.val)
        if enc != rec.raw:
            k = next((i for i in range(min(len(enc), len(rec.raw))) if enc[i] != rec.raw[i]),
                     min(len(enc), len(rec.raw)))
            emit(f"  record {rec.name!r}: value diverges at +{k} "
                 f"(orig {len(rec.raw)}B, new {len(enc)}B)")
            status = 1
    # container check
    chunk = recs[0].chunk_size if recs else DEFAULT_CHUNK
    re_file = encode_container(payload2, chunk)
    recs2, payload3 = decode_container(re_file)
    emit(f"round-trip container: decompress(encode(payload)) == payload: {payload3 == payload}; "
         f"file bytes identical: {re_file == data}")
    if re_file != data:
        # locate where the file differs: expect only compressed stream / its derived size header
        n = min(len(data), len(re_file))
        first = next((i for i in range(n) if data[i] != re_file[i]), n)
        hdr_offs = [i for i in range(min(48, len(data), len(re_file)))
                    if data[i] != re_file[i]]
        emit(f"  first file-byte difference at {first:#x} "
             f"({'inside compressed stream of record 0' if first >= 48 else 'header'}); "
             f"orig compressed {recs[0].comp_size}B vs zlib-level6 "
             f"{len(recs2[0].comp) if recs2 else '?'}B "
             f"(different deflate encoder; both inflate to the same payload)")
        if hdr_offs:
            emit("  differing header offsets: " + ", ".join(hex(x) for x in hdr_offs))
    if quiet and status:
        print("round-trip payload differs", file=sys.stderr)
    return status


if __name__ == "__main__":
    sys.exit(main())
