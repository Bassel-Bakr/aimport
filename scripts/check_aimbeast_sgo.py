#!/usr/bin/env python3
"""Validate Aimbeast SGO files (`.bot`, `.char`, `.weap`, `.map`) against the documented format.

Scans the installed game Trainer directory and Steam Workshop content (or PATHs given on the
command line), then for every file of the four types:

  1. decodes the 48-byte-headed zlib container and checks its framing,
  2. parses the save-system payload header and every top-level property record,
  3. validates record names, canonical order, known record-count variants, scalar types,
     enum literals, top-level ``Array<Class>`` / ``Array<Int>`` / ``Array<Struct>`` values,
     struct-array headers (inner name, type, inner_size, struct name, struct GUID, flag),
     element tag lists and nested Transform tag lists,
  4. re-encodes the payload from the typed model and checks it is byte-identical, and
  5. rebuilds the multi-chunk container with fresh zlib and checks it inflates to the same
     payload (compressed bytes are not expected to match the game's deflate output).

Default roots (used when no PATH is given), under the local Steam install:
  * ``common/Aimbeast/Aimbeast/Trainer``       game `.bot/.char/.weap/.map` samples + Temp copies
  * ``workshop/content/1100990``               workshop items (all four extensions)

Usage:
    python check_aimbeast_sgo.py [PATH ...] [--verbose] [--json OUT]

PATH may be a file or a directory (searched recursively). Passing any PATH replaces the defaults.
Exit code 0 when every discovered target file passes; 1 on a failure or missing explicit PATH.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import struct
import sys
import zlib
from collections import Counter
from dataclasses import dataclass, field
from typing import Any, Dict, List, Optional, Sequence, Tuple

MAGIC = 0x9E2A83C1
DEFAULT_CHUNK = 0x20000
STEAM_APPS = r"C:\Program Files (x86)\Steam\steamapps"
GAME_DIR = os.path.join(STEAM_APPS, "common", "Aimbeast", "Aimbeast", "Trainer")
WORKSHOP_DIR = os.path.join(STEAM_APPS, "workshop", "content", "1100990")
DEFAULT_PATHS = [GAME_DIR, WORKSHOP_DIR]
EXTENSIONS = (".bot", ".char", ".weap", ".map")
CLASS_PATH_BY_EXT = {
    ".bot": "/Game/Aimbeast/SGOs/Bot.Bot_C",
    ".char": "/Game/Aimbeast/SGOs/Character.Character_C",
    ".weap": "/Game/Aimbeast/SGOs/Weapon.Weapon_C",
    ".map": "/Game/Aimbeast/SGOs/Map.Map_C",
}
EXPECTED_HDR_END = {".bot": 100, ".char": 112, ".weap": 106, ".map": 100}
ENGINES = {
    (4, 26, 1, "++UE4+Release-4.26"),
    (4, 27, 2, "++UE4+Release-4.27"),
}
KNOWN_RECORD_COUNTS = {
    ".bot": {171, 180, 182, 183, 186, 203, 244, 266, 271, 276, 280},
    ".char": {29},
    ".weap": {45, 49, 58, 59},
    ".map": {13, 14},
}


class SgoError(Exception):
    """Raised when a file violates the documented SGO container/payload schema."""


def f32(raw: bytes) -> float:
    """Decode one little-endian IEEE-754 f32 from four bytes."""
    return struct.unpack("<f", raw)[0]


def enc_fstring(s: str) -> bytes:
    """Encode a UE4 FString (ASCII/Latin-1 length-prefixed, or UTF-16LE when non-Latin-1)."""
    if s == "":
        return b"\x00\x00\x00\x00"
    try:
        b = s.encode("latin1") + b"\x00"
        return struct.pack("<i", len(b)) + b
    except UnicodeEncodeError:
        units = s.encode("utf-16le")
        return struct.pack("<i", -(len(units) // 2 + 1)) + units + b"\x00\x00"


def ext_of(path: str) -> Optional[str]:
    """Return the lowercase target extension for path, or None when it is not one of the four types."""
    ext = os.path.splitext(path)[1].lower()
    return ext if ext in EXTENSIONS else None


class Reader:
    """Bounds-checked little-endian cursor over a bytes buffer."""

    def __init__(self, data: bytes, pos: int = 0):
        """Store the buffer and initial read offset."""
        self.d = data
        self.p = pos

    def take(self, n: int) -> bytes:
        """Read exactly n bytes, raising SgoError when the range exceeds the buffer."""
        if n < 0 or self.p + n > len(self.d):
            raise SgoError(f"read {n} bytes at {self.p:#x} past end {len(self.d):#x}")
        v = self.d[self.p:self.p + n]
        self.p += n
        return v

    def u8(self) -> int:
        """Read one unsigned byte."""
        return self.take(1)[0]

    def u16(self) -> int:
        """Read one unsigned 16-bit little-endian integer."""
        return struct.unpack("<H", self.take(2))[0]

    def u32(self) -> int:
        """Read one unsigned 32-bit little-endian integer."""
        return struct.unpack("<I", self.take(4))[0]

    def i32(self) -> int:
        """Read one signed 32-bit little-endian integer."""
        return struct.unpack("<i", self.take(4))[0]

    def u64(self) -> int:
        """Read one unsigned 64-bit little-endian integer."""
        return struct.unpack("<Q", self.take(8))[0]

    def f32(self) -> float:
        """Read one little-endian f32."""
        return struct.unpack("<f", self.take(4))[0]

    def fstring(self) -> str:
        """Read a UE4 FString (i32 length including NUL; 0 = empty; negative = UTF-16LE)."""
        n = self.i32()
        if n == 0:
            return ""
        if n < 0:
            raw = self.take((-n) * 2)
            return raw.decode("utf-16le").rstrip("\x00")
        raw = self.take(n)
        if not raw or raw[-1] != 0:
            raise SgoError(f"FString at {self.p - len(raw):#x} lacks NUL terminator")
        return raw[:-1].decode("latin1")

    def remaining(self) -> int:
        """Return the number of unread bytes left in the buffer."""
        return len(self.d) - self.p


@dataclass
class Chunk:
    """One 48-byte-headed zlib record of an SGO container."""

    chunk_size: int
    """Declared chunk size from the record header (0x20000 in every installed file)."""
    comp_size: int
    """Byte length of the compressed zlib stream."""
    uncomp_size: int
    """Declared inflated byte length of this chunk."""
    comp: bytes
    """Compressed zlib stream bytes."""
    raw: bytes
    """Inflated bytes (concatenated to form the payload)."""


def decode_container(data: bytes) -> Tuple[List[Chunk], bytes]:
    """Split an SGO container into its 48-byte-headed zlib records and return (chunks, payload)."""
    chunks: List[Chunk] = []
    payload = bytearray()
    pos = 0
    while pos < len(data):
        if len(data) - pos < 48:
            raise SgoError(f"truncated container header at {pos:#x}")
        magic, chunk_size, cs, us, cs2, us2 = struct.unpack_from("<6Q", data, pos)
        if magic != MAGIC:
            raise SgoError(f"bad container magic {magic:#x} at {pos:#x}")
        if cs != cs2 or us != us2:
            raise SgoError(f"duplicated container sizes differ at {pos:#x}: {cs},{us} vs {cs2},{us2}")
        if chunk_size == 0:
            raise SgoError(f"zero chunk size at {pos:#x}")
        comp = data[pos + 48:pos + 48 + cs]
        if len(comp) != cs:
            raise SgoError(f"truncated compressed stream at {pos:#x}")
        try:
            raw = zlib.decompress(comp)
        except zlib.error as exc:
            raise SgoError(f"zlib error at {pos:#x}: {exc}") from exc
        if len(raw) != us:
            raise SgoError(f"inflated size {len(raw)} != header uncomp_size {us} at {pos:#x}")
        if chunks and chunk_size != chunks[0].chunk_size:
            raise SgoError(f"inconsistent chunk_size at {pos:#x}: {chunk_size} vs {chunks[0].chunk_size}")
        chunks.append(Chunk(chunk_size, cs, us, comp, raw))
        payload += raw
        pos += 48 + cs
    if not chunks:
        raise SgoError("empty container (no records)")
    for chunk in chunks[:-1]:
        if len(chunk.raw) != chunk.chunk_size:
            raise SgoError(f"non-last chunk inflates to {len(chunk.raw)}, expected chunk_size {chunk.chunk_size}")
    if len(chunks[-1].raw) > chunks[-1].chunk_size:
        raise SgoError("last chunk exceeds chunk_size")
    return chunks, bytes(payload)


def encode_container(payload: bytes, chunk_size: int = DEFAULT_CHUNK, level: int = 6) -> bytes:
    """Encode payload as concatenated 48-byte-headed zlib chunks using Python's zlib."""
    out = bytearray()
    for off in range(0, max(len(payload), 1), chunk_size):
        chunk = payload[off:off + chunk_size]
        comp = zlib.compress(chunk, level)
        out += struct.pack("<6Q", MAGIC, chunk_size, len(comp), len(chunk), len(comp), len(chunk))
        out += comp
    return bytes(out)


@dataclass
class SaveHeader:
    """Decoded SGO save-system payload header (fixed fields, engine branch, class path, count)."""

    total_minus4: int
    """Always payload_len - 4."""
    unk7: int
    """Constant 7 in every observed file."""
    ue4_version: int
    """Constant 522 in every observed file."""
    major: int
    """UE4 engine major version."""
    minor: int
    """UE4 engine minor version."""
    patch: int
    """UE4 engine patch version."""
    changelist: int
    """Constant 0 in every observed file."""
    branch: str
    """Engine branch string (++UE4+Release-4.26 or ++UE4+Release-4.27)."""
    zero32: int
    """Constant 0."""
    one8: int
    """Constant 1."""
    class_path: str
    """Blueprint asset path, one fixed value per file extension."""
    end_marker: int
    """Always payload_len - 8 and equal to the last record's P field."""
    count: int
    """Number of top-level property records."""


def parse_header(r: Reader) -> SaveHeader:
    """Parse the save-system payload header from r."""
    return SaveHeader(
        total_minus4=r.u32(), unk7=r.u32(), ue4_version=r.u32(),
        major=r.u16(), minor=r.u16(), patch=r.u16(), changelist=r.u32(),
        branch=r.fstring(), zero32=r.u32(), one8=r.u8(),
        class_path=r.fstring(), end_marker=r.u64(), count=r.u64(),
    )


def encode_header(h: SaveHeader) -> bytes:
    """Serialize a SaveHeader in the exact on-disk layout."""
    return (
        struct.pack("<IIIHHHI", h.total_minus4, h.unk7, h.ue4_version,
                    h.major, h.minor, h.patch, h.changelist)
        + enc_fstring(h.branch)
        + struct.pack("<IB", h.zero32, h.one8)
        + enc_fstring(h.class_path)
        + struct.pack("<QQ", h.end_marker, h.count)
    )


@dataclass
class StructArray:
    """Top-level Array<Struct> value: array header plus one tag list per struct element."""

    count: int
    """Number of struct elements (repeated by the header and len(elements))."""
    inner_name: str
    """Header name; always equal to the enclosing top-level record name."""
    type_name: str
    """Header type; always StructProperty."""
    inner_size: int
    """Byte length of all element tag lists concatenated (including each None terminator)."""
    inner_index: int
    """Array index field; always 0."""
    struct_name: str
    """Struct asset name (Transform, Vector2D, Jump_Pad_Struct, ...)."""
    guid: bytes
    """16-byte struct/property GUID from the array header (fixed per struct type)."""
    flag: int
    """Header trailing byte; always 0."""
    elements: List[List["Tag"]]
    """Element tag lists; each list is terminated by an implicit None FString."""


@dataclass
class Tag:
    """One FPropertyTag-like entry inside a struct element tag list."""

    name: str
    """Serialized property name, including Blueprint GUID suffix for user-defined struct fields."""
    type: str
    """FProperty type such as StructProperty, BoolProperty, FloatProperty, ArrayProperty."""
    size: int
    """Byte length of the value region following the type-specific header."""
    array_index: int
    """Array index; always 0 in observed files."""
    has_guid: int = 0
    """HasPropertyGuid byte (second byte for BoolProperty tags); always 0 in observed files."""
    value: Any = None
    """Scalar value (float, int, bool byte, str/enum FString, or byte) for scalar tags."""
    struct_name: Optional[str] = None
    """Inner struct name for StructProperty tags (Quat, Vector, Transform, ...)."""
    guid: bytes = b""
    """16-byte property GUID for StructProperty tags; all zero in observed files."""
    struct_flag: int = 0
    """Trailing byte after StructProperty GUID; always 0 in observed files."""
    raw_body: bytes = b""
    """Raw value-region bytes (also retained when a Transform body is parsed into sub_tags)."""
    sub_tags: Optional[List["Tag"]] = None
    """Nested tag list parsed from a Transform StructProperty body."""
    inner_type: Optional[str] = None
    """Element property type for ArrayProperty tags."""
    count: Optional[int] = None
    """Element count for ArrayProperty tags (first u32 of the value region)."""
    items: List[Any] = field(default_factory=list)
    """Decoded scalar items for ArrayProperty with a scalar inner type."""
    rep: Optional["Tag"] = None
    """Repeated StructProperty header for ArrayProperty with a struct inner type."""
    elems: List[List["Tag"]] = field(default_factory=list)
    """Nested element tag lists for ArrayProperty with a struct inner type."""


def parse_tag_scalar(ty: str, r: Reader) -> Any:
    """Parse one scalar element of an ArrayProperty value region."""
    if ty == "IntProperty":
        return r.i32()
    if ty == "FloatProperty":
        return r.f32()
    if ty == "StrProperty":
        return r.fstring()
    if ty == "BoolProperty":
        v = r.u8()
        if v not in (0, 1):
            raise SgoError(f"BoolProperty array element {v} is not 0/1")
        return v
    if ty == "ByteProperty":
        return r.u8()
    raise SgoError(f"unsupported ArrayProperty inner type {ty!r}")


def encode_tag_scalar(ty: str, v: Any) -> bytes:
    """Encode one scalar element of an ArrayProperty value region."""
    if ty == "IntProperty":
        return struct.pack("<i", v)
    if ty == "FloatProperty":
        return struct.pack("<f", v)
    if ty == "StrProperty":
        return enc_fstring(v)
    if ty == "BoolProperty":
        return bytes([v])
    if ty == "ByteProperty":
        return bytes([v])
    raise SgoError(f"unsupported ArrayProperty inner type {ty!r}")


def parse_struct_tag_header(r: Reader) -> Tag:
    """Parse the repeated StructProperty header used inside a struct-inner ArrayProperty."""
    t = Tag(name=r.fstring(), type=r.fstring(), size=r.i32(), array_index=r.i32())
    if t.type != "StructProperty":
        raise SgoError(f"expected StructProperty array header, got {t.type!r}")
    t.struct_name = r.fstring()
    t.guid = r.take(16)
    t.struct_flag = r.u8()
    return t


def encode_struct_tag_header(t: Tag) -> bytes:
    """Encode the repeated StructProperty header of a struct-inner ArrayProperty."""
    if t.struct_name is None or len(t.guid) != 16:
        raise SgoError(f"invalid struct tag header for {t.name!r}")
    return (
        enc_fstring(t.name) + enc_fstring(t.type)
        + struct.pack("<ii", t.size, t.array_index)
        + enc_fstring(t.struct_name) + t.guid + bytes([t.struct_flag])
    )


def parse_tag_list(r: Reader) -> List[Tag]:
    """Parse tag entries until an FString 'None' terminator is consumed."""
    tags: List[Tag] = []
    while True:
        name = r.fstring()
        if name == "None":
            return tags
        t = Tag(name=name, type=r.fstring(), size=r.i32(), array_index=r.i32())
        if t.size < 0:
            raise SgoError(f"negative tag size {t.size} for {name!r}")
        if t.type == "StructProperty":
            t.struct_name = r.fstring()
            t.guid = r.take(16)
            t.struct_flag = r.u8()
            t.raw_body = r.take(t.size)
            if t.struct_name == "Transform":
                sr = Reader(t.raw_body)
                t.sub_tags = parse_tag_list(sr)
                if sr.p != len(t.raw_body):
                    raise SgoError(f"Transform tag {name!r} has {sr.remaining()} trailing bytes")
            tags.append(t)
            continue
        if t.type == "ArrayProperty":
            t.inner_type = r.fstring()
            t.has_guid = r.u8()
            body = r.take(t.size)
            t.raw_body = body
            br = Reader(body)
            t.count = br.u32()
            if t.count > len(body):
                raise SgoError(f"ArrayProperty {name!r} count {t.count} exceeds body {len(body)}")
            if t.inner_type == "StructProperty":
                t.rep = parse_struct_tag_header(br)
                t.elems = [parse_tag_list(br) for _ in range(t.count)]
            elif t.inner_type in ("IntProperty", "FloatProperty", "StrProperty", "BoolProperty", "ByteProperty"):
                t.items = [parse_tag_scalar(t.inner_type, br) for _ in range(t.count)]
            else:
                raise SgoError(f"unsupported ArrayProperty inner type {t.inner_type!r} in {name!r}")
            if br.p != len(body):
                raise SgoError(f"ArrayProperty {name!r} body has {br.remaining()} trailing bytes")
            tags.append(t)
            continue
        if t.type == "BoolProperty":
            t.value = r.u8()
            if t.value not in (0, 1):
                raise SgoError(f"BoolProperty {name!r} value {t.value} is not 0/1")
            t.has_guid = r.u8()
            t.raw_body = b""
            tags.append(t)
            continue
        t.has_guid = r.u8()
        if t.type == "StrProperty":
            t.value = r.fstring()
            t.raw_body = enc_fstring(t.value)
        elif t.type == "IntProperty":
            t.value = r.i32()
            t.raw_body = struct.pack("<i", t.value)
        elif t.type == "FloatProperty":
            t.value = r.f32()
            t.raw_body = struct.pack("<f", t.value)
        elif t.type == "ByteProperty":
            t.value = r.fstring()
            t.raw_body = enc_fstring(t.value)
        else:
            raise SgoError(f"unknown tag type {t.type!r} for {name!r}")
        if len(t.raw_body) != t.size:
            raise SgoError(f"tag {name!r} size {t.size} != value bytes {len(t.raw_body)}")
        tags.append(t)


def encode_tag(t: Tag) -> bytes:
    """Encode one tag (header + type-specific extras + value region)."""
    if t.type == "StructProperty":
        if t.struct_name is None or len(t.guid) != 16:
            raise SgoError(f"invalid StructProperty {t.name!r}")
        if t.sub_tags is not None:
            body = encode_tag_list(t.sub_tags)
            if t.raw_body and body != t.raw_body:
                raise SgoError(f"Transform body re-encode differs for {t.name!r}")
        else:
            body = t.raw_body
        if len(body) != t.size:
            raise SgoError(f"StructProperty {t.name!r} size {t.size} != body {len(body)}")
        return (
            enc_fstring(t.name) + enc_fstring(t.type)
            + struct.pack("<ii", len(body), t.array_index)
            + enc_fstring(t.struct_name) + t.guid + bytes([t.struct_flag]) + body
        )
    if t.type == "ArrayProperty":
        if t.inner_type is None:
            raise SgoError(f"ArrayProperty {t.name!r} lacks inner_type")
        if t.inner_type == "StructProperty":
            if t.rep is None or t.count is None or len(t.elems) != t.count:
                raise SgoError(f"ArrayProperty {t.name!r} struct elements invalid")
            body = struct.pack("<I", t.count) + encode_struct_tag_header(t.rep) + b"".join(encode_tag_list(e) for e in t.elems)
        else:
            if t.count is None or len(t.items) != t.count:
                raise SgoError(f"ArrayProperty {t.name!r} scalar items invalid")
            body = struct.pack("<I", t.count) + b"".join(encode_tag_scalar(t.inner_type, v) for v in t.items)
        if len(body) != t.size:
            raise SgoError(f"ArrayProperty {t.name!r} size {t.size} != body {len(body)}")
        return (
            enc_fstring(t.name) + enc_fstring(t.type)
            + struct.pack("<ii", len(body), t.array_index)
            + enc_fstring(t.inner_type) + bytes([t.has_guid]) + body
        )
    if t.type == "BoolProperty":
        if t.value not in (0, 1) or t.has_guid != 0:
            raise SgoError(f"BoolProperty {t.name!r} invalid value/flag {t.value}/{t.has_guid}")
        return (
            enc_fstring(t.name) + enc_fstring(t.type)
            + struct.pack("<ii", 0, t.array_index)
            + bytes([t.value, t.has_guid])
        )
    if t.type == "StrProperty":
        body = enc_fstring(t.value)
    elif t.type == "IntProperty":
        body = struct.pack("<i", t.value)
    elif t.type == "FloatProperty":
        body = struct.pack("<f", t.value)
    elif t.type == "ByteProperty":
        body = enc_fstring(t.value)
    else:
        raise SgoError(f"unknown tag type {t.type!r} for {t.name!r}")
    if len(body) != t.size:
        raise SgoError(f"tag {t.name!r} size {t.size} != value bytes {len(body)}")
    return (
        enc_fstring(t.name) + enc_fstring(t.type)
        + struct.pack("<ii", len(body), t.array_index)
        + bytes([t.has_guid]) + body
    )


def encode_tag_list(tags: List[Tag]) -> bytes:
    """Encode tags followed by the terminating FString 'None'."""
    return b"".join(encode_tag(t) for t in tags) + enc_fstring("None")


def parse_struct_array(raw: bytes, record_name: str) -> StructArray:
    """Parse a top-level Array<Struct> value region (header + count tag lists)."""
    r = Reader(raw)
    count = r.u32()
    if count > len(raw):
        raise SgoError(f"{record_name}: struct array count {count} exceeds value bytes {len(raw)}")
    inner_name = r.fstring()
    type_name = r.fstring()
    inner_size = r.i32()
    inner_index = r.i32()
    struct_name = r.fstring()
    guid = r.take(16)
    flag = r.u8()
    body_start = r.p
    elements = [parse_tag_list(r) for _ in range(count)]
    body_len = r.p - body_start
    if r.p != len(raw):
        raise SgoError(f"{record_name}: {len(raw) - r.p} trailing bytes after struct array")
    if inner_size != body_len:
        raise SgoError(f"{record_name}: inner_size {inner_size} != element bytes {body_len}")
    if inner_size < 0:
        raise SgoError(f"{record_name}: negative inner_size {inner_size}")
    return StructArray(count, inner_name, type_name, inner_size, inner_index, struct_name, guid, flag, elements)


def encode_struct_array(sa: StructArray) -> bytes:
    """Encode a StructArray value region, recomputing inner_size from element tag lists."""
    if len(sa.elements) != sa.count:
        raise SgoError(f"struct array {sa.inner_name!r} count {sa.count} != {len(sa.elements)} elements")
    body = b"".join(encode_tag_list(e) for e in sa.elements)
    if len(body) != sa.inner_size:
        raise SgoError(f"struct array {sa.inner_name!r} inner_size {sa.inner_size} != encoded {len(body)}")
    if len(sa.guid) != 16:
        raise SgoError(f"struct array {sa.inner_name!r} guid length {len(sa.guid)}")
    return (
        struct.pack("<I", sa.count)
        + enc_fstring(sa.inner_name) + enc_fstring(sa.type_name)
        + struct.pack("<ii", len(body), sa.inner_index)
        + enc_fstring(sa.struct_name) + sa.guid + bytes([sa.flag])
        + body
    )


def parse_value(ty: str, raw: bytes, record_name: str) -> Any:
    """Parse one top-level record value according to its schema type code."""
    if ty.startswith("AS:"):
        return parse_struct_array(raw, record_name)
    r = Reader(raw)
    if ty == "F":
        v = r.f32()
    elif ty == "I":
        v = r.i32()
    elif ty == "B":
        v = r.u8()
        if v not in (0, 1):
            raise SgoError(f"{record_name}: Bool value {v} is not 0/1")
    elif ty == "S":
        v = r.fstring()
    elif ty == "E":
        v = r.fstring()
    elif ty == "AC":
        n = r.u32()
        if n > len(raw):
            raise SgoError(f"{record_name}: class array count {n} exceeds value bytes {len(raw)}")
        v = [r.fstring() for _ in range(n)]
    elif ty == "AI":
        n = r.u32()
        if n > len(raw):
            raise SgoError(f"{record_name}: int array count {n} exceeds value bytes {len(raw)}")
        v = [r.i32() for _ in range(n)]
    else:
        raise SgoError(f"{record_name}: unknown schema type code {ty!r}")
    if r.p != len(raw):
        raise SgoError(f"{record_name}: {len(raw) - r.p} trailing bytes after value")
    return v


def encode_value(ty: str, val: Any) -> bytes:
    """Encode one decoded top-level value back to bytes."""
    if ty == "F":
        return struct.pack("<f", val)
    if ty == "I":
        return struct.pack("<i", val)
    if ty == "B":
        if val not in (0, 1):
            raise SgoError(f"Bool value {val} is not 0/1")
        return bytes([val])
    if ty == "S":
        return enc_fstring(val)
    if ty == "E":
        return enc_fstring(val)
    if ty == "AC":
        return struct.pack("<I", len(val)) + b"".join(enc_fstring(x) for x in val)
    if ty == "AI":
        return struct.pack("<I", len(val)) + b"".join(struct.pack("<i", x) for x in val)
    if ty.startswith("AS:"):
        if not isinstance(val, StructArray):
            raise SgoError("struct array value expected")
        return encode_struct_array(val)
    raise SgoError(f"unknown schema type code {ty!r}")


# ---------------------------------------------------------------------------
# Schema extracted from SGOs/*.uasset LoadedProperties plus GameVersion
# (inherited from RamaSaveObject and appended to every file, not in Bot.uasset).
# Type codes: F=FloatProperty, I=IntProperty, B=BoolProperty, S=StrProperty,
# E=ByteProperty enum serialized as FString, AC=Array<Class>, AI=Array<Int>,
# AS:<Struct> = top-level Array<Struct>.
# ---------------------------------------------------------------------------

SCHEMA_BOT_PAIRS = [
    ('BotType', 'S'),
    ('RandomHeightFromGround?', 'B'),
    ('HeightFromGroundMin', 'F'),
    ('HeightFromGroundMax', 'F'),
    ('Invincible?', 'B'),
    ('Health', 'F'),
    ('LifeTime?', 'B'),
    ('LifeTime', 'F'),
    ('JumpVelocity', 'F'),
    ('MinJumpCeilingClearance', 'F'),
    ('UseCharMovSettings?', 'B'),
    ('MovementSpeed', 'F'),
    ('MovementAcceleration', 'F'),
    ('GroundFriction', 'F'),
    ('BrakingFriction', 'F'),
    ('BrakingDeceleration', 'F'),
    ('MaxWalkableFloorAngle', 'F'),
    ('MaxStepHeight', 'F'),
    ('AirControl', 'F'),
    ('GravityScale', 'F'),
    ('KeepSpawnHeightFromGround?', 'B'),
    ('LimitTerminalVelocity?', 'B'),
    ('TerminalVelocity', 'F'),
    ('TerminalVelocityDrag', 'F'),
    ('SpawnInAir?', 'B'),
    ('EnableBotCollisions?', 'B'),
    ('CapsuleRandomDimensions?', 'B'),
    ('CapsuleRadiusMin', 'F'),
    ('CapsuleRadiusMax', 'F'),
    ('CapsuleHeightMin', 'F'),
    ('CapsuleHeightMax', 'F'),
    ('CapsuleHeadRadiusMin', 'F'),
    ('CapsuleHeadRadiusMax', 'F'),
    ('CapsuleHeadVerticalOffset', 'F'),
    ('CapsuleHideHead?', 'B'),
    ('SphereRandomRadius?', 'B'),
    ('SphereRadiusMin', 'F'),
    ('SphereRadiusMax', 'F'),
    ('BoxRandomDimensions?', 'B'),
    ('BoxHeightMin', 'F'),
    ('BoxHeightMax', 'F'),
    ('BoxLengthMin', 'F'),
    ('BoxLengthMax', 'F'),
    ('BoxWidthMin', 'F'),
    ('BoxWidthMax', 'F'),
    ('HumanRandomDimensions?', 'B'),
    ('HumanBodyScaleMin', 'F'),
    ('HumanBodyScaleMax', 'F'),
    ('EnableBotMovement?', 'B'),
    ('MovementProfilesCount', 'F'),
    ('MovementProfilesType', 'S'),
    ('MovementProfile01', 'S'),
    ('MovementProfile02', 'S'),
    ('MovementProfile03', 'S'),
    ('MovementProfile04', 'S'),
    ('MovementProfile05', 'S'),
    ('MovementProfile06', 'S'),
    ('MovementProfile07', 'S'),
    ('MovementProfile08', 'S'),
    ('MovementProfile09', 'S'),
    ('MovementProfile10', 'S'),
    ('MovementProfileWeight01', 'F'),
    ('MovementProfileWeight02', 'F'),
    ('MovementProfileWeight03', 'F'),
    ('MovementProfileWeight04', 'F'),
    ('MovementProfileWeight05', 'F'),
    ('MovementProfileWeight06', 'F'),
    ('MovementProfileWeight07', 'F'),
    ('MovementProfileWeight08', 'F'),
    ('MovementProfileWeight09', 'F'),
    ('MovementProfileWeight10', 'F'),
    ('MovementProfile01OverrideSwapTime', 'B'),
    ('MovementProfile01SwapTimeMin', 'F'),
    ('MovementProfile01SwapTimeMax', 'F'),
    ('MovementProfile02OverrideSwapTime', 'B'),
    ('MovementProfile02SwapTimeMin', 'F'),
    ('MovementProfile02SwapTimeMax', 'F'),
    ('MovementProfile03OverrideSwapTime', 'B'),
    ('MovementProfile03SwapTimeMin', 'F'),
    ('MovementProfile03SwapTimeMax', 'F'),
    ('MovementProfile04OverrideSwapTime', 'B'),
    ('MovementProfile04SwapTimeMin', 'F'),
    ('MovementProfile04SwapTimeMax', 'F'),
    ('MovementProfile05OverrideSwapTime', 'B'),
    ('MovementProfile05SwapTimeMin', 'F'),
    ('MovementProfile05SwapTimeMax', 'F'),
    ('MovementProfile06OverrideSwapTime', 'B'),
    ('MovementProfile06SwapTimeMin', 'F'),
    ('MovementProfile06SwapTimeMax', 'F'),
    ('MovementProfile07OverrideSwapTime', 'B'),
    ('MovementProfile07SwapTimeMin', 'F'),
    ('MovementProfile07SwapTimeMax', 'F'),
    ('MovementProfile08OverrideSwapTime', 'B'),
    ('MovementProfile08SwapTimeMin', 'F'),
    ('MovementProfile08SwapTimeMax', 'F'),
    ('MovementProfile09OverrideSwapTime', 'B'),
    ('MovementProfile09SwapTimeMin', 'F'),
    ('MovementProfile09SwapTimeMax', 'F'),
    ('MovementProfile10OverrideSwapTime', 'B'),
    ('MovementProfile10SwapTimeMin', 'F'),
    ('MovementProfile10SwapTimeMax', 'F'),
    ('SwapMovementProfiles?', 'B'),
    ('CycleMovementProfiles?', 'B'),
    ('SwapProfileTimeMin', 'F'),
    ('SwapProfileTimeMax', 'F'),
    ('FinishDodgeBeforeSwap?', 'B'),
    ('ChooseOppositeDirectionOnSwapLR?', 'B'),
    ('ChooseOppositeDirectionOnSwapFB?', 'B'),
    ('KeepDistanceFromPlayer?', 'B'),
    ('DistanceFromPlayerMin', 'F'),
    ('DistanceFromPlayerMax', 'F'),
    ('LockRotationOnSpawn?', 'B'),
    ('RandomizeProfileOnSpawn?', 'B'),
    ('CanShoot?', 'B'),
    ('Weapon', 'S'),
    ('AverageAccuracy', 'F'),
    ('AverageCritRate', 'F'),
    ('PredictPlayerLocation?', 'B'),
    ('ShootingAngleOffset', 'F'),
    ('EnableHealthRegen?', 'B'),
    ('HealthRegenAmount', 'F'),
    ('HealthRegenInterval', 'F'),
    ('EnableMultipleJump?', 'B'),
    ('MultipleJumpNumberMin', 'F'),
    ('MultipleJumpNumberMax', 'F'),
    ('MultipleJumpInterval', 'F'),
    ('MultipleJumpChance', 'F'),
    ('EnableBlink?', 'B'),
    ('EnableBlinkWallDetection?', 'B'),
    ('OverrideActiveBlink?', 'B'),
    ('Override Movement Dir To Blink Dir?', 'B'),
    ('BlinkTowardsMovDir?', 'B'),
    ('BlinkRandomizeInterval', 'B'),
    ('BlinkInterval', 'F'),
    ('BlinkIntervalMax', 'F'),
    ('BlinkChance', 'F'),
    ('BlinkLeftWeight', 'F'),
    ('BlinkLeftForwardWeight', 'F'),
    ('BlinkLeftBackWeight', 'F'),
    ('BlinkRightWeight', 'F'),
    ('BlinkRightForwardWeight', 'F'),
    ('BlinkRightBackWeight', 'F'),
    ('BlinkForwardWeight', 'F'),
    ('BlinkBackWeight', 'F'),
    ('BlinkDistanceMin', 'F'),
    ('BlinkDistanceMax', 'F'),
    ('BlinkOnHit?', 'B'),
    ('EnableLeap?', 'B'),
    ('EnableLeapWallDetection?', 'B'),
    ('LeapRandomizeInterval', 'B'),
    ('LeapInterval', 'F'),
    ('LeapIntervalMax', 'F'),
    ('LeapChance', 'F'),
    ('LeapTowardsMovDir?', 'B'),
    ('LeapLeftWeight', 'F'),
    ('LeapLeftForwardWeight', 'F'),
    ('LeapLeftBackWeight', 'F'),
    ('LeapRightWeight', 'F'),
    ('LeapRightForwardWeight', 'F'),
    ('LeapRightBackWeight', 'F'),
    ('LeapForwardWeight', 'F'),
    ('LeapBackWeight', 'F'),
    ('LeapDistanceMin', 'F'),
    ('LeapDistanceMax', 'F'),
    ('Leap Z Boost Min', 'F'),
    ('Leap Z Boost Max', 'F'),
    ('LeapOnHit?', 'B'),
    ('EnableEvents?', 'B'),
    ('EventsCount', 'F'),
    ('EventTrigger_1', 'S'),
    ('EventTrigger_2', 'S'),
    ('EventTrigger_3', 'S'),
    ('EventTrigger_4', 'S'),
    ('EventTrigger_5', 'S'),
    ('EventTriggered_1', 'S'),
    ('EventTriggered_2', 'S'),
    ('EventTriggered_3', 'S'),
    ('EventTriggered_4', 'S'),
    ('EventTriggered_5', 'S'),
    ('EventInterval_1', 'F'),
    ('EventInterval_2', 'F'),
    ('EventInterval_3', 'F'),
    ('EventInterval_4', 'F'),
    ('EventInterval_5', 'F'),
    ('EventIntervalMax_1', 'F'),
    ('EventIntervalMax_2', 'F'),
    ('EventIntervalMax_3', 'F'),
    ('EventIntervalMax_4', 'F'),
    ('EventIntervalMax_5', 'F'),
    ('EventRandomizeInterval_1?', 'B'),
    ('EventRandomizeInterval_2?', 'B'),
    ('EventRandomizeInterval_3?', 'B'),
    ('EventRandomizeInterval_4?', 'B'),
    ('EventRandomizeInterval_5?', 'B'),
    ('EventChance_1', 'F'),
    ('EventChance_2', 'F'),
    ('EventChance_3', 'F'),
    ('EventChance_4', 'F'),
    ('EventChance_5', 'F'),
    ('EventIsRandomized_1?', 'B'),
    ('EventIsRandomized_2?', 'B'),
    ('EventIsRandomized_3?', 'B'),
    ('EventIsRandomized_4?', 'B'),
    ('EventIsRandomized_5?', 'B'),
    ('EventPowerMin_1', 'F'),
    ('EventPowerMin_2', 'F'),
    ('EventPowerMin_3', 'F'),
    ('EventPowerMin_4', 'F'),
    ('EventPowerMin_5', 'F'),
    ('EventPowerMax_1', 'F'),
    ('EventPowerMax_2', 'F'),
    ('EventPowerMax_3', 'F'),
    ('EventPowerMax_4', 'F'),
    ('EventPowerMax_5', 'F'),
    ('ForceFullMovement?', 'B'),
    ('MinimumDistanceThreshold', 'F'),
    ('FlyMovementSpeed', 'F'),
    ('FlyInterpType', 'S'),
    ('OverrideCrouchHeightM?', 'B'),
    ('OverrideCrouchSpeedM?', 'B'),
    ('OverrideCrouchHeight', 'F'),
    ('OverrideCrouchSpeed', 'F'),
    ('BlinkAngleMin', 'F'),
    ('BlinkAngleMax', 'F'),
    ('BlinkDuration', 'F'),
    ('ForwardAngleMultiplier', 'F'),
    ('BackAngleMultiplier', 'F'),
    ('ForceMaxAirAcceleration?', 'B'),
    ('DisableWallDetection?', 'B'),
    ('EnableSizeShifting?', 'B'),
    ('SizeShiftingType', 'S'),
    ('InitialSizeMultiplier', 'F'),
    ('MidSizeMultiplier', 'F'),
    ('EndSizeMultiplier', 'F'),
    ('InitialSizeDuration', 'F'),
    ('MidSizeDuration', 'F'),
    ('EndSizeDuration', 'F'),
    ('SizeShiftEndTrigger', 'S'),
    ('SizeShiftEndDamage', 'F'),
    ('FlyEaseBlendExp', 'F'),
    ('FlyIndipendedSpeed?', 'B'),
    ('BlinkDurationMax', 'F'),
    ('BlinkForwardAngleMultiplier', 'F'),
    ('BlinkBackAngleMultiplier', 'F'),
    ('BlinkInterpolationType', 'S'),
    ('FlyIgnoreWallDetection', 'B'),
    ('FlyAvoidRepeatingDodgeDirections', 'B'),
    ('FlyForcedUD?', 'B'),
    ('FlyUpMinTime', 'F'),
    ('FlyUpMaxTime', 'F'),
    ('FlyDownMinTime', 'F'),
    ('FlyDownMaxTime', 'F'),
    ('FlyUpWeight', 'F'),
    ('FlyDownWeight', 'F'),
    ('FlyUpSpeedRandomize?', 'B'),
    ('FlyUpSpeedRandomizeBehaviour', 'S'),
    ('FlyUpSpeed', 'F'),
    ('FlyUpMaxSpeed', 'F'),
    ('FlyDownSpeedRandomize?', 'B'),
    ('FlyDownSpeedRandomizeBehaviour', 'S'),
    ('FlyDownSpeed', 'F'),
    ('FlyDownMaxSpeed', 'F'),
    ('FlyUpAcceleration', 'F'),
    ('FlyDownAcceleration', 'F'),
    ('FlyUpDeceleration', 'F'),
    ('FlyDownDeceleration', 'F'),
    ('FlyPauseSwap', 'B'),
    ('FlyPauseTimeMin', 'F'),
    ('FlyPauseTimeMax', 'F'),
    ('FlyNormalizeMovementSpeed', 'B'),
    ('Fly System', 'S'),
    ('WallDetectionForwardRange', 'F'),
    ('WallDetectionBackRange', 'F'),
    ('WallDetectionRightRange', 'F'),
    ('WallDetectionLeftRange', 'F'),
    ('WallDetectionUpRange', 'F'),
    ('WallDetectionDownRange', 'F'),
    ('SizeMultiplierAt0Health', 'F'),
    ('SizeInterpolationSpeed(HB)', 'F'),
    ('UseFlatBaseForFloorsChecks?', 'B'),
    ('BlockWallDetectionFromOtherBots?', 'B'),
    ('KillScoreMultiplier', 'F'),
    ('BodyHitScoreMultiplier', 'F'),
    ('HeadshotScoreMultiplier', 'F'),
    ('EnableMovement/FlyDodgeCooldown', 'B'),
    ('Movement/FlyDodgeCooldownMin', 'F'),
    ('Movement/FlyDodgeCooldownMax', 'F'),
    ('TimeScale', 'F'),
    ('JetpackRandomizeActivationInterval', 'B'),
    ('JetpackActivationIntervalMin', 'F'),
    ('JetpackActivationIntervalMax', 'F'),
    ('JetpackActivationChance', 'F'),
    ('JetpackRandomizeForce', 'B'),
    ('JetpackForceMin', 'F'),
    ('JetpackForceMax', 'F'),
    ('JetpackTimeToFullForce', 'F'),
    ('JetpackForceDurationMin', 'F'),
    ('JetpackForceDurationMax', 'F'),
    ('JetpackDeactivationChance', 'F'),
    ('JetpackMinCeilingClearance', 'F'),
    ('JetpackFallingBrakingSpeedSpin', 'F'),
    ('JetpackForceActivateWhenGrounded', 'B'),
    ('JetpackMaxSpeed', 'F'),
    ('JetpackMinFloorClearance', 'F'),
    ('FlySpeedScaledAccelerationDeceleration', 'B'),
    ('EnableJoinDirectionsBelowCooldown', 'B'),
    ('JetpackJumpBeforeActivation', 'B'),
    ('JetpackActivationDelayAfterJumpMin', 'F'),
    ('JetpackActivationDelayAfterJumpMax', 'F'),
    ('JetpackAllowJumpInAir', 'B'),
    ('JetpackOverrideAirControl', 'B'),
    ('JetpackAirControl', 'F'),
    ('Wall Detection Horizontal Force Swap Threshold', 'F'),
    ('Forward Wall Detection Range', 'F'),
    ('Back Wall Detection Range', 'F'),
    ('Right Wall Detection Range', 'F'),
    ('Left Wall Detection Range', 'F'),
    ('Up Wall Detection Range', 'F'),
    ('Down Wall Detection Range', 'F'),
    ('BlinkSpeedMin', 'F'),
    ('BlinkSpeedMax', 'F'),
    ('BlinkDurationType', 'S'),
    ('Force Human Ground Animations', 'B'),
]

SCHEMA_CHARACTER_PAIRS = [
    ('Health', 'F'), ('MovSpeed', 'F'), ('ADSMovSpeed', 'F'), ('CrouchMovSpeed', 'F'),
    ('ADSCrouchMovSpeed', 'F'), ('MovAcceleration', 'F'), ('JumpVelocity', 'F'), ('AirControl', 'F'),
    ('GroundFriction', 'F'), ('BrakingFriction', 'F'), ('BrakingDeceleration', 'F'),
    ('GravityScale', 'F'), ('MaxWalkableAngle', 'F'), ('MaxStepHeight', 'F'), ('LeapChargeTime', 'F'),
    ('LeapBonusLR', 'F'), ('LeapBonusFB', 'F'), ('LeapDistanceMin', 'F'), ('LeapDistanceMax', 'F'),
    ('Leap Z Force Min', 'F'), ('Leap Z Force Max', 'F'), ('Invincible?', 'B'),
    ('DisableThirdPerson?', 'B'), ('EnablePossession?', 'B'), ('EnableLeap?', 'B'),
    ('PossessionMovProfile', 'S'), ('LeapMode', 'S'), ('Weapon', 'S'),
]

SCHEMA_WEAPON_PAIRS = [
    ('WeaponType', 'S'), ('WeaponCategory', 'S'), ('FireRate', 'F'), ('BulletsPerShot', 'F'),
    ('BurstBulletsCount', 'F'), ('BurstInterval', 'F'), ('InfiniteAmmo?', 'B'), ('AmmoCount', 'F'),
    ('ReloadTime', 'F'), ('ReloadTimeMax', 'F'), ('RefillAmmoOnKill?', 'B'),
    ('RefillAmmoOnKillAmount', 'I'), ('RefillAmmoOnHit?', 'B'), ('RefillAmmoOnHitAmount', 'I'),
    ('BodyDamage', 'F'), ('HeadDamage', 'F'), ('ProjectileVelocity', 'F'),
    ('ProjectileGravityScale', 'F'), ('ProjectileBulletType', 'S'),
    ('ProjectileBulletRenderScale', 'F'), ('ProjectileShowTrails?', 'B'),
    ('ProjectileSplashRange', 'F'), ('ProjectileScaleKnockbackForce?', 'B'),
    ('EnableRecoil?', 'B'), ('RecoilType', 'S'), ('MinRecoilVerticalStrength', 'F'),
    ('MaxRecoilVerticalStrength', 'F'), ('MinRecoilHorizontalStrength', 'F'),
    ('MaxRecoilHorizontalStrength', 'F'), ('RandomRecoilTendency', 'F'), ('RecoilSpeed', 'F'),
    ('RecoilScale', 'F'), ('RecoilScaleADS', 'F'), ('RecoilScaleCrouch', 'F'),
    ('RecoilScaleADSCrouch', 'F'), ('RecoilLoopRangeStart', 'I'), ('RecoilLoopRangeEnd', 'I'),
    ('RecoilInterpolationType', 'E'), ('RecoilInterpolationEaseExp', 'F'),
    ('RecoilInterpolationSteps', 'I'), ('ResetRecoil?', 'B'), ('RecoilResetSpeed', 'F'),
    ('Spread', 'F'), ('SpreadMoving', 'F'), ('SpreadADS', 'F'), ('SpreadCrouch', 'F'),
    ('SpreadADSCrouch', 'F'), ('CustomADSCrosshair?', 'B'), ('CustomADSCrosshair', 'S'),
    ('AimPunchBody', 'F'), ('AimPunchHead', 'F'), ('SlowEnemyOnHit?', 'B'),
    ('SlowEnemyOnHitAmount', 'F'), ('SlowEnemyOnHitDuration', 'F'), ('GroundKnockback', 'F'),
    ('AirKnockback', 'F'), ('RecoilResetDelay', 'F'), ('RecoilPattern', 'AS:Vector2D'),
    ('RecoilResetInterpolation', 'E'), ('RecoilResetInterpolationEaseExp', 'F'),
    ('RecoilResetInterpolationSteps', 'I'),
]

SCHEMA_MAP_PAIRS = [
    ('Objects', 'AC'), ('ObjectsTransform', 'AS:Transform'), ('InvisibleWalls', 'AC'),
    ('InvisibleWallsTransform', 'AS:Transform'), ('AISpawnPoints', 'AC'),
    ('AISpawnPointsTransform', 'AS:Transform'), ('AISpawnPointsGroups', 'AI'),
    ('PSpawnPoints', 'AC'), ('PSpawnPointsTransform', 'AS:Transform'),
    ('JumpPads', 'AS:Jump_Pad_Struct'), ('Teleporters', 'AS:Teleporter_Struct'),
    ('Containers', 'AS:Container_Struct'), ('Image Planes', 'AS:Image_Block_Settings'),
    ('LastEdited', 'S'),
]

WEAPON_LEGACY_PAIRS = [
    ('RandomRecoilVerticalStrength', 'F'),
    ('RandomRecoilHorizontalStrength', 'F'),
]

SCHEMA_PAIRS_BY_EXT = {
    ".bot": SCHEMA_BOT_PAIRS,
    ".char": SCHEMA_CHARACTER_PAIRS,
    ".weap": SCHEMA_WEAPON_PAIRS,
    ".map": SCHEMA_MAP_PAIRS,
}

SCHEMA_BY_EXT = {
    ext: dict(pairs + [("GameVersion", "F")] + (WEAPON_LEGACY_PAIRS if ext == ".weap" else []))
    for ext, pairs in SCHEMA_PAIRS_BY_EXT.items()
}


def weapon_canonical_names(legacy_reset_order: bool = False) -> List[str]:
    """Return weapon canonical record order, optionally with ResetRecoil? after RecoilPattern (49-record variant)."""
    names: List[str] = []
    for name, _ty in SCHEMA_WEAPON_PAIRS:
        names.append(name)
        if name == "RecoilType":
            names.extend(n for n, _ in WEAPON_LEGACY_PAIRS)
    names.append("GameVersion")
    if legacy_reset_order:
        names.remove("ResetRecoil?")
        names.insert(names.index("RecoilPattern") + 1, "ResetRecoil?")
    return names


CANONICAL_NAMES = {
    ".bot": [n for n, _ in SCHEMA_BOT_PAIRS] + ["GameVersion"],
    ".char": [n for n, _ in SCHEMA_CHARACTER_PAIRS] + ["GameVersion"],
    ".weap": weapon_canonical_names(False),
    ".map": [n for n, _ in SCHEMA_MAP_PAIRS] + ["GameVersion"],
}
WEAPON_CANONICAL_49 = weapon_canonical_names(True)

MAP_REQUIRED_NAMES = [
    "Objects", "ObjectsTransform", "InvisibleWalls", "InvisibleWallsTransform",
    "AISpawnPoints", "AISpawnPointsTransform", "AISpawnPointsGroups",
    "PSpawnPoints", "PSpawnPointsTransform", "JumpPads", "Teleporters",
    "LastEdited", "GameVersion",
]

# ---------------------------------------------------------------------------
# Struct schemas: field specs are (name, FProperty type, extra).
# StructProperty extra = (struct_name, raw/body byte size)
# ArrayProperty extra = (inner_type, inner_struct_name_or_None)
# ---------------------------------------------------------------------------

TRANSFORM_FIELDS: List[Tuple[str, str, Any]] = [
    ("Rotation", "StructProperty", ("Quat", 16)),
    ("Translation", "StructProperty", ("Vector", 12)),
    ("Scale3D", "StructProperty", ("Vector", 12)),
]

JUMP_PAD_FIELDS: List[Tuple[str, str, Any]] = [
    ("Transform_2_838FEC674885AD481EF67B97882E9264", "StructProperty", ("Transform", 253)),
    ("ShowinGame?_5_1E1F38194B7E264B843CEBAFC53C12F6", "BoolProperty", None),
    ("MinHeight_8_57EF6FCC471720C46A6AD5966C553CBC", "FloatProperty", None),
    ("MaxHeight_10_DF79E01744D1CB3544A8F0BC0B3E8BBE", "FloatProperty", None),
    ("MinAngleX_12_BA7EC7DE41A39D764FF647AA168E6D5C", "FloatProperty", None),
    ("MaxAngleX_14_F2F176A848A5E25766001BAF23DA8AE2", "FloatProperty", None),
    ("MinAngleY_16_8F58FBDB44FE869629132EB2E6967E0D", "FloatProperty", None),
    ("MaxAngleY_18_3042FA36495CD7864E821ABCD0654EE1", "FloatProperty", None),
    ("DirectionX_20_AAC3136F4D232D1CC991B1A44535EE29", "FloatProperty", None),
    ("DirectionY_22_4C26269C45CC53876BF5EC8E162F9C5A", "FloatProperty", None),
    ("DirectionZ_24_CA3C664B4563D457F6C840B718BBD81C", "FloatProperty", None),
]

TELEPORTER_FIELDS: List[Tuple[str, str, Any]] = [
    ("Transform_41_EA3AD2F14D8AFBF66B3664B69AAE6BF8", "StructProperty", ("Transform", 253)),
    ("ShowInGame_22_AC115820445E2329647E11A272F8D8CF", "BoolProperty", None),
    ("ResetVelocity_24_A44393394D41DB6073DB688997FDDA24", "BoolProperty", None),
    ("RandomizeOutIds_26_75E7E1704AEA0063732C8988B6AE57BD", "BoolProperty", None),
    ("ResetRotation_43_C1E7CBCF4796FF810993B9A871B5A30B", "BoolProperty", None),
    ("ID_29_35E044484BDD8813063BB0BE3A80E944", "IntProperty", None),
    ("OutIDs_35_FFF1EA614422E69651C6E59F1ACBE2E2", "ArrayProperty", ("IntProperty", None)),
    ("OutWeights_38_0E51E19D4488CABBDEEC5D9D4E254B56", "ArrayProperty", ("FloatProperty", None)),
]

CONTAINER_FIELDS: List[Tuple[str, str, Any]] = [
    ("Transform_69_444A06D948B559B80983CC9AD160E5F1", "StructProperty", ("Transform", 253)),
    ("BlockIndex_26_57EF6FCC471720C46A6AD5966C553CBC", "IntProperty", None),
    ("ShowinGame?_5_1E1F38194B7E264B843CEBAFC53C12F6", "BoolProperty", None),
    ("EventTrigger_29_98F134434A1548476B466D8BB4C7C35D", "StrProperty", None),
    ("EventChance_32_3004C0394137F7059F6ADDBC312CC787", "FloatProperty", None),
    ("EventTimer_34_74E4823847AFDFD283B001B99DC87FD7", "FloatProperty", None),
    ("EventTriggered_38_86050C644D5367B0163105982B9ABABD", "StrProperty", None),
    ("TransformsAmount_41_EEC40C574BBF725FC34838A1342B2E2F", "IntProperty", None),
    ("Locations_84_DD51EB474C3F82414D3F6780FB8B71C3", "ArrayProperty", ("StructProperty", "Vector")),
    ("Rotations_86_526E963E4B905EA05E347DAA37A46ECC", "ArrayProperty", ("StructProperty", "Rotator")),
    ("Scales_83_8E8FD2844124E81E70BCD5B61D6E3105", "ArrayProperty", ("StructProperty", "Vector")),
    ("OnTransformsEndCycle_50_1FA9C190438343A6AA9CCEBEBAD85BD1", "StrProperty", None),
    ("RandomizeTransformsCycle?_54_2649443E48ADA992D797559904614F13", "BoolProperty", None),
    ("TransformsInterpolationSpeed_57_3CED9C314C8FC93F204545ABF10169B2", "FloatProperty", None),
    ("DisableCollisionsOnHide?_60_B4E5AF8F4E0D001F09908E9B2DE96847", "BoolProperty", None),
    ("HideWeight_65_DA1A4DAC44F3CC49A146239EA5BC19AD", "FloatProperty", None),
    ("UnhideWeight_66_2B19F8E7435F4540EA05C2A9C283D17C", "FloatProperty", None),
    ("KillsRequired_72_6B2C1EAD4607682E8D4BD78113A49AF4", "IntProperty", None),
    ("SessionTimeRequired_74_61B4739B4B648C279DA09D9449DD610E", "IntProperty", None),
    ("EaseFunction_90_2D5510F048452ADD5BD7138EA3C37C57", "ByteProperty", None),
    ("EaseBlendExp_94_8FDEC6814784543D4603F8A11192C66D", "FloatProperty", None),
    ("EaseSteps_96_C158E6104FB6C78492C9B881DFD32830", "IntProperty", None),
    ("InitialStartDelay_99_EE63FFE0437DDAB12A6A6B8A65B67F51", "FloatProperty", None),
    ("SessionTimeLessMore_102_8B854F9D41D1A2C009F731823D09C863", "StrProperty", None),
]

IMAGE_BLOCK_FIELDS: List[Tuple[str, str, Any]] = [
    ("Transform_6_0A7E11564FA1A33CB5CFB49A8907B44A", "StructProperty", ("Transform", 253)),
    ("ImageBytes_3_E7D9017F466B78A7BCA2A5818AB4F757", "ArrayProperty", ("ByteProperty", None)),
]

STRUCT_FIELD_SCHEMAS: Dict[str, List[Tuple[str, str, Any]]] = {
    "Transform": TRANSFORM_FIELDS,
    "Jump_Pad_Struct": JUMP_PAD_FIELDS,
    "Teleporter_Struct": TELEPORTER_FIELDS,
    "Container_Struct": CONTAINER_FIELDS,
    "Image_Block_Settings": IMAGE_BLOCK_FIELDS,
}

ZERO_GUID = b"\x00" * 16

TOP_STRUCT_SPECS: Dict[str, Tuple[str, Optional[bytes], Optional[str]]] = {
    "ObjectsTransform": ("Transform", ZERO_GUID, "Transform"),
    "InvisibleWallsTransform": ("Transform", ZERO_GUID, "Transform"),
    "AISpawnPointsTransform": ("Transform", ZERO_GUID, "Transform"),
    "PSpawnPointsTransform": ("Transform", ZERO_GUID, "Transform"),
    "JumpPads": ("Jump_Pad_Struct", bytes.fromhex("747a385db8223944b99ea73e718b7d38"), "Jump_Pad_Struct"),
    "Teleporters": ("Teleporter_Struct", bytes.fromhex("fb23f4de89e36348a2d46962a5f84e33"), "Teleporter_Struct"),
    "Containers": ("Container_Struct", bytes.fromhex("f59a4723077d7e4e94609eb5a21c2d4a"), "Container_Struct"),
    "Image Planes": ("Image_Block_Settings", None, "Image_Block_Settings"),
    "RecoilPattern": ("Vector2D", ZERO_GUID, None),
}


@dataclass
class Record:
    """One top-level property record: name, P offset, schema type code, decoded value and raw value bytes."""

    name: str
    """Top-level property name."""
    p: int
    """Absolute payload offset stored in the record's u64 P field (always value_end - 4)."""
    ty: str
    """Schema type code for this record."""
    value: Any
    """Decoded typed value."""
    raw: bytes
    """Original value bytes (from value_start to P+4)."""


@dataclass
class ParsedFile:
    """Validated decode of one SGO file, including container chunks and payload."""

    ext: str
    """File extension identifying the class schema (.bot/.char/.weap/.map)."""
    chunks: List[Chunk]
    """Decoded container chunks."""
    payload: bytes
    """Concatenated inflated payload."""
    hdr: SaveHeader
    """Decoded save-system payload header."""
    hdr_end: int
    """Payload offset where the header ends and the first record starts."""
    records: List[Record]
    """Decoded top-level records in file order."""
    tail: bytes
    """Trailing 4-byte zero tail."""
    fresh_container_identical: bool
    """True when Python zlib happened to reproduce the original file bytes exactly."""


def parse_payload(payload: bytes, ext: str) -> Tuple[SaveHeader, int, List[Record], bytes]:
    """Parse the save header and record chain from payload according to ext's schema."""
    r = Reader(payload)
    hdr = parse_header(r)
    hdr_end = r.p
    if hdr.total_minus4 != len(payload) - 4:
        raise SgoError(f"total_minus4 {hdr.total_minus4} != payload_len-4 {len(payload) - 4}")
    if hdr.end_marker != len(payload) - 8:
        raise SgoError(f"end_marker {hdr.end_marker:#x} != payload_len-8 {len(payload) - 8:#x}")
    if hdr.count > len(payload):
        raise SgoError(f"record count {hdr.count} exceeds payload bytes {len(payload)}")
    schema = SCHEMA_BY_EXT[ext]
    records: List[Record] = []
    for _ in range(hdr.count):
        name = r.fstring()
        p = r.u64()
        val_start = r.p
        val_end = p + 4
        if val_end < val_start or val_end > len(payload):
            raise SgoError(f"record {name!r}: bad P={p} at value start {val_start:#x}")
        raw = payload[val_start:val_end]
        ty = schema.get(name)
        if ty is None:
            raise SgoError(f"unknown record name {name!r}")
        value = parse_value(ty, raw, name)
        records.append(Record(name, p, ty, value, raw))
        r.p = val_end
    if records and records[-1].p != hdr.end_marker:
        raise SgoError(f"last record P {records[-1].p:#x} != end_marker {hdr.end_marker:#x}")
    tail = payload[r.p:]
    if tail != b"\x00\x00\x00\x00":
        raise SgoError(f"unexpected payload tail {tail.hex()} (expected 00000000)")
    return hdr, hdr_end, records, tail


def encode_payload(parsed: ParsedFile) -> bytes:
    """Re-encode the payload from the typed model, recomputing P, end_marker, total_minus4 and count."""
    hdr = parsed.hdr
    hb = encode_header(hdr)
    if len(hb) != parsed.hdr_end:
        raise SgoError(f"re-encoded header length {len(hb)} != {parsed.hdr_end}")
    body = bytearray()
    for rec in parsed.records:
        val = encode_value(rec.ty, rec.value)
        name_bytes = enc_fstring(rec.name)
        value_end = parsed.hdr_end + len(body) + len(name_bytes) + 8 + len(val)
        body += name_bytes
        body += struct.pack("<Q", value_end - 4)
        body += val
    payload_len = len(hb) + len(body) + len(parsed.tail)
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
        count=len(parsed.records),
    )
    hb2 = encode_header(new_hdr)
    if len(hb2) != parsed.hdr_end:
        raise SgoError(f"recomputed header length {len(hb2)} != {parsed.hdr_end}")
    return hb2 + bytes(body) + parsed.tail


def validate_header(hdr: SaveHeader, hdr_end: int, ext: str, payload_len: int) -> None:
    """Check fixed save-header fields, engine, class path and header length for ext."""
    if hdr.unk7 != 7:
        raise SgoError(f"unk7={hdr.unk7}, expected 7")
    if hdr.ue4_version != 522:
        raise SgoError(f"ue4_version={hdr.ue4_version}, expected 522")
    if hdr.changelist != 0:
        raise SgoError(f"changelist={hdr.changelist}, expected 0")
    if hdr.zero32 != 0:
        raise SgoError(f"zero32={hdr.zero32}, expected 0")
    if hdr.one8 != 1:
        raise SgoError(f"one8={hdr.one8}, expected 1")
    engine = (hdr.major, hdr.minor, hdr.patch, hdr.branch)
    if engine not in ENGINES:
        raise SgoError(f"unexpected engine tuple {engine!r}")
    if hdr.class_path != CLASS_PATH_BY_EXT[ext]:
        raise SgoError(f"class_path {hdr.class_path!r} != expected {CLASS_PATH_BY_EXT[ext]!r}")
    if hdr_end != EXPECTED_HDR_END[ext]:
        raise SgoError(f"header end {hdr_end} != expected {EXPECTED_HDR_END[ext]}")
    if hdr.total_minus4 != payload_len - 4 or hdr.end_marker != payload_len - 8:
        raise SgoError("header length markers do not match payload length")


def is_increasing_subsequence(names: Sequence[str], canonical: Sequence[str]) -> bool:
    """Return True when names appear in canonical order with no duplicates or unknown names."""
    pos = {name: i for i, name in enumerate(canonical)}
    indices: List[int] = []
    for name in names:
        if name not in pos:
            return False
        indices.append(pos[name])
    return all(a < b for a, b in zip(indices, indices[1:]))


def validate_record_schema(ext: str, records: List[Record]) -> Dict[str, Record]:
    """Check record names, order, known count variants and GameVersion placement."""
    names = [r.name for r in records]
    if len(set(names)) != len(names):
        raise SgoError("duplicate top-level record names")
    if "GameVersion" not in names:
        raise SgoError("missing GameVersion record")
    if names[-1] != "GameVersion":
        raise SgoError("GameVersion is not the last record")
    count = len(records)
    if count not in KNOWN_RECORD_COUNTS[ext]:
        raise SgoError(f"unexpected record count {count} for {ext} (known variants {sorted(KNOWN_RECORD_COUNTS[ext])})")
    if ext == ".char":
        if names != CANONICAL_NAMES[ext]:
            raise SgoError("character record order differs from the 29-record schema")
    elif ext == ".map":
        missing = [n for n in MAP_REQUIRED_NAMES if n not in names]
        if missing:
            raise SgoError(f"missing required map records: {missing}")
        if not is_increasing_subsequence(names, CANONICAL_NAMES[ext]):
            raise SgoError("map records are not in canonical schema order")
    elif ext == ".bot":
        if not is_increasing_subsequence(names, CANONICAL_NAMES[ext]):
            raise SgoError("bot records are not in canonical schema order")
        for required in ("BotType", "Health", "MovementSpeed"):
            if required not in names:
                raise SgoError(f"missing core bot record {required!r}")
    elif ext == ".weap":
        legacy = {n for n, _ in WEAPON_LEGACY_PAIRS}
        present_legacy = legacy.intersection(names)
        if count == 45:
            if present_legacy != legacy:
                raise SgoError("45-record weapon file must contain both legacy RandomRecoil*Strength records")
        elif present_legacy:
            raise SgoError("legacy RandomRecoil*Strength record present outside the 45-record variant")
        ordered = is_increasing_subsequence(names, CANONICAL_NAMES[ext])
        if count == 49 and not ordered:
            ordered = is_increasing_subsequence(names, WEAPON_CANONICAL_49)
        if not ordered:
            raise SgoError("weapon records are not in canonical schema order")
    by_name: Dict[str, Record] = {}
    for rec in records:
        by_name[rec.name] = rec
    return by_name


def validate_field_tag(spec: Tuple[str, str, Any], tag: Tag, context: str) -> None:
    """Validate one parsed tag against an expected (name, type, extra) struct field spec."""
    name, ty, extra = spec
    if tag.name != name or tag.type != ty:
        raise SgoError(f"{context}: expected {name!r} {ty}, got {tag.name!r} {tag.type!r}")
    if tag.array_index != 0:
        raise SgoError(f"{context}: array_index {tag.array_index} != 0")
    if ty == "StructProperty":
        struct_name, expected_size = extra
        if tag.struct_name != struct_name:
            raise SgoError(f"{context}: struct {tag.struct_name!r} != {struct_name!r}")
        if tag.guid != ZERO_GUID or tag.struct_flag != 0:
            raise SgoError(f"{context}: non-zero StructProperty guid or flag")
        if tag.size != expected_size or len(tag.raw_body) != expected_size:
            raise SgoError(f"{context}: size {tag.size} != expected {expected_size}")
        if struct_name == "Transform":
            if tag.sub_tags is None:
                raise SgoError(f"{context}: Transform tag lacks nested tag list")
            validate_field_list(TRANSFORM_FIELDS, tag.sub_tags, context)
        elif tag.sub_tags is not None:
            raise SgoError(f"{context}: raw struct {struct_name!r} was parsed as nested tags")
        return
    if ty == "BoolProperty":
        if tag.size != 0 or tag.value not in (0, 1) or tag.has_guid != 0:
            raise SgoError(f"{context}: invalid BoolProperty tag (size={tag.size}, val={tag.value}, flag={tag.has_guid})")
        return
    if ty in ("IntProperty", "FloatProperty"):
        if tag.size != 4 or tag.has_guid != 0:
            raise SgoError(f"{context}: invalid {ty} tag (size={tag.size}, flag={tag.has_guid})")
        return
    if ty == "StrProperty":
        if tag.has_guid != 0 or tag.size != len(enc_fstring(tag.value)):
            raise SgoError(f"{context}: invalid StrProperty tag (size={tag.size}, flag={tag.has_guid})")
        return
    if ty == "ByteProperty":
        if tag.has_guid != 0 or tag.size != len(enc_fstring(tag.value)):
            raise SgoError(f"{context}: invalid ByteProperty tag (size={tag.size}, flag={tag.has_guid})")
        return
    if ty == "ArrayProperty":
        inner_type, inner_struct = extra
        if tag.inner_type != inner_type or tag.has_guid != 0:
            raise SgoError(f"{context}: ArrayProperty inner {tag.inner_type!r} != {inner_type!r} or non-zero flag")
        if inner_type == "StructProperty":
            if tag.rep is None or tag.rep.type != "StructProperty":
                raise SgoError(f"{context}: missing repeated StructProperty array header")
            if inner_struct is not None and tag.rep.struct_name != inner_struct:
                raise SgoError(f"{context}: array inner struct {tag.rep.struct_name!r} != {inner_struct!r}")
        return
    raise SgoError(f"{context}: unsupported struct field type {ty!r}")


def validate_field_list(fields: Sequence[Tuple[str, str, Any]], tags: Sequence[Tag], context: str) -> None:
    """Validate an element tag list against an expected ordered list of struct fields."""
    if len(tags) != len(fields):
        raise SgoError(f"{context}: {len(tags)} tags, expected {len(fields)}")
    for spec, tag in zip(fields, tags):
        validate_field_tag(spec, tag, f"{context}.{spec[0]}")


def validate_struct_array(record_name: str, sa: StructArray, context: str) -> None:
    """Validate a top-level Array<Struct> header and all element tag lists."""
    if record_name not in TOP_STRUCT_SPECS:
        raise SgoError(f"{context}: no struct-array schema for {record_name!r}")
    struct_name, expected_guid, fields_key = TOP_STRUCT_SPECS[record_name]
    if sa.inner_name != record_name:
        raise SgoError(f"{context}: inner_name {sa.inner_name!r} != record name")
    if sa.type_name != "StructProperty":
        raise SgoError(f"{context}: type_name {sa.type_name!r} != StructProperty")
    if sa.inner_index != 0 or sa.flag != 0:
        raise SgoError(f"{context}: inner_index={sa.inner_index} flag={sa.flag} (expected 0/0)")
    if sa.struct_name != struct_name:
        raise SgoError(f"{context}: struct_name {sa.struct_name!r} != {struct_name!r}")
    if expected_guid is not None and sa.guid != expected_guid:
        raise SgoError(f"{context}: struct GUID {sa.guid.hex()} != expected {expected_guid.hex()}")
    if sa.count != len(sa.elements):
        raise SgoError(f"{context}: count {sa.count} != {len(sa.elements)} elements")
    if record_name == "RecoilPattern":
        if sa.count != 0:
            raise SgoError(f"{context}: non-empty RecoilPattern (count={sa.count}) is not exercised by any installed file; schema unresolved")
        return
    if fields_key is None:
        raise SgoError(f"{context}: missing field schema for {struct_name}")
    fields = STRUCT_FIELD_SCHEMAS[fields_key]
    for i, elem in enumerate(sa.elements):
        validate_field_list(fields, elem, f"{context}[{i}]")


def validate_enum_record(record: Record, context: str) -> None:
    """Validate a ByteProperty enum record serialized as an FString literal."""
    if not isinstance(record.value, str):
        raise SgoError(f"{context}: enum value is not a string")
    if record.value != "None" and not record.value.startswith("EEasingFunc::"):
        raise SgoError(f"{context}: unexpected enum literal {record.value!r}")


def validate_map_consistency(by_name: Dict[str, Record], context: str) -> None:
    """Check cross-record array lengths and fixed class-path choices in a map file."""
    pairs = [
        ("Objects", "ObjectsTransform"),
        ("InvisibleWalls", "InvisibleWallsTransform"),
        ("AISpawnPoints", "AISpawnPointsTransform"),
        ("PSpawnPoints", "PSpawnPointsTransform"),
    ]
    for cls_name, tr_name in pairs:
        cls_list = by_name[cls_name].value
        tr_sa = by_name[tr_name].value
        if len(cls_list) != tr_sa.count:
            raise SgoError(f"{context}: {cls_name} length {len(cls_list)} != {tr_name} count {tr_sa.count}")
    groups = by_name["AISpawnPointsGroups"].value
    if len(groups) != len(by_name["AISpawnPoints"].value):
        raise SgoError(f"{context}: AISpawnPointsGroups length {len(groups)} != AISpawnPoints length")
    if len(by_name["PSpawnPoints"].value) != 1:
        raise SgoError(f"{context}: PSpawnPoints length {len(by_name['PSpawnPoints'].value)} != 1")
    if not by_name["LastEdited"].value:
        raise SgoError(f"{context}: LastEdited is empty")
    for cls_name in ("Objects", "InvisibleWalls", "AISpawnPoints", "PSpawnPoints"):
        for value in by_name[cls_name].value:
            if not value.startswith("/Game/"):
                raise SgoError(f"{context}: {cls_name} entry {value!r} is not a /Game/ class path")


def validate_record_values(ext: str, records: List[Record]) -> None:
    """Validate per-record semantic constraints (enums, struct arrays, map consistency)."""
    by_name: Dict[str, Record] = {}
    for rec in records:
        by_name[rec.name] = rec
        context = f"{ext}:{rec.name}"
        if rec.ty == "E":
            validate_enum_record(rec, context)
        if rec.ty.startswith("AS:"):
            validate_struct_array(rec.name, rec.value, context)
    if ext == ".map":
        validate_map_consistency(by_name, ext)


def compare_payloads(original: bytes, rebuilt: bytes) -> None:
    """Raise SgoError with the first differing offset when payloads are not byte-identical."""
    if original == rebuilt:
        return
    limit = min(len(original), len(rebuilt))
    for i in range(limit):
        if original[i] != rebuilt[i]:
            raise SgoError(f"payload re-encode differs at {i:#x}: {original[i]:02x} vs {rebuilt[i]:02x}")
    raise SgoError(f"payload re-encode length {len(rebuilt)} != original {len(original)}")


def check_container_rebuild(chunks: List[Chunk], payload: bytes) -> bool:
    """Rebuild the container with fresh zlib, verify it decodes to payload, and return compressed equality."""
    rebuilt = encode_container(payload, DEFAULT_CHUNK)
    rebuilt_chunks, rebuilt_payload = decode_container(rebuilt)
    if rebuilt_payload != payload:
        raise SgoError("fresh-zlib container rebuild does not inflate to the original payload")
    if len(rebuilt_chunks) != len(chunks):
        raise SgoError(f"fresh-zlib container has {len(rebuilt_chunks)} chunks, original {len(chunks)}")
    for i, (old, new) in enumerate(zip(chunks, rebuilt_chunks)):
        if old.chunk_size != new.chunk_size or old.uncomp_size != new.uncomp_size or old.raw != new.raw:
            raise SgoError(f"fresh-zlib container chunk {i} framing differs from original")
    return all(old.comp == new.comp for old, new in zip(chunks, rebuilt_chunks))


def parse_file(data: bytes, ext: str) -> ParsedFile:
    """Decode, validate and round-trip one SGO file's bytes; raise SgoError on any violation."""
    chunks, payload = decode_container(data)
    for i, chunk in enumerate(chunks):
        if chunk.chunk_size != DEFAULT_CHUNK:
            raise SgoError(f"chunk {i} chunk_size {chunk.chunk_size} != 0x{DEFAULT_CHUNK:x}")
    hdr, hdr_end, records, tail = parse_payload(payload, ext)
    validate_header(hdr, hdr_end, ext, len(payload))
    validate_record_schema(ext, records)
    validate_record_values(ext, records)
    parsed = ParsedFile(ext, chunks, payload, hdr, hdr_end, records, tail, False)
    rebuilt_payload = encode_payload(parsed)
    compare_payloads(payload, rebuilt_payload)
    parsed.fresh_container_identical = check_container_rebuild(chunks, payload)
    return parsed


def origin(path: str) -> str:
    """Classify a path as game ('game'), workshop ('ws') or other ('other')."""
    p = os.path.normcase(os.path.abspath(path))
    game = os.path.normcase(os.path.abspath(GAME_DIR))
    ws = os.path.normcase(os.path.abspath(WORKSHOP_DIR))
    if p.startswith(game + os.sep):
        return "game"
    if p.startswith(ws + os.sep):
        return "ws"
    return "other"


def collect_files(paths: Sequence[str]) -> Tuple[List[str], List[str]]:
    """Recursively collect target-extension files under paths; return (sorted unique files, missing paths)."""
    files: List[str] = []
    missing: List[str] = []
    for p in paths:
        if os.path.isfile(p):
            if ext_of(p):
                files.append(os.path.abspath(p))
        elif os.path.isdir(p):
            for dp, dns, fns in os.walk(p):
                dns.sort()
                for fn in sorted(fns):
                    if ext_of(fn):
                        files.append(os.path.abspath(os.path.join(dp, fn)))
        else:
            missing.append(p)
    seen = set()
    uniq: List[str] = []
    for f in sorted(files):
        key = os.path.normcase(f)
        if key not in seen:
            seen.add(key)
            uniq.append(f)
    return uniq, missing


def engine_label(hdr: SaveHeader) -> str:
    """Return a compact engine label such as '4.27.2' for reporting."""
    return f"{hdr.major}.{hdr.minor}.{hdr.patch}"


def summarize(paths: Sequence[str], verbose: bool = False) -> Tuple[Dict[str, Any], int]:
    """Validate all target files under paths and return (report dictionary, failure count)."""
    files, missing = collect_files(paths)
    report: Dict[str, Any] = {
        "missing": missing,
        "files": len(files),
        "types": {},
        "failures": [],
    }
    for ext in EXTENSIONS:
        report["types"][ext] = {
            "total": 0,
            "game": 0,
            "ws": 0,
            "other": 0,
            "unique_payloads": set(),
            "unique_files": set(),
            "engines": Counter(),
            "record_counts": Counter(),
            "chunk_counts": Counter(),
            "max_payload": 0,
            "max_payload_path": "",
            "fresh_identical": 0,
            "passed": 0,
            "failed": 0,
        }
    for path in files:
        ext = ext_of(path)
        if ext is None:
            continue
        stats = report["types"][ext]
        stats["total"] += 1
        stats["game" if origin(path) == "game" else "ws" if origin(path) == "ws" else "other"] += 1
        try:
            with open(path, "rb") as fh:
                data = fh.read()
            stats["unique_files"].add(hashlib.sha256(data).hexdigest())
            parsed = parse_file(data, ext)
            stats["unique_payloads"].add(hashlib.sha256(parsed.payload).hexdigest())
            stats["engines"][engine_label(parsed.hdr)] += 1
            stats["record_counts"][len(parsed.records)] += 1
            stats["chunk_counts"][len(parsed.chunks)] += 1
            if len(parsed.payload) > stats["max_payload"]:
                stats["max_payload"] = len(parsed.payload)
                stats["max_payload_path"] = path
            if parsed.fresh_container_identical:
                stats["fresh_identical"] += 1
            stats["passed"] += 1
            if verbose:
                print(f"PASS {path}")
        except Exception as exc:
            stats["failed"] += 1
            report["failures"].append({"path": path, "ext": ext, "error": str(exc)})
            if verbose:
                print(f"FAIL {path}: {exc}")
    for stats in report["types"].values():
        stats["unique_payloads"] = len(stats["unique_payloads"])
        stats["unique_files"] = len(stats["unique_files"])
    return report, len(report["failures"])


def print_report(report: Dict[str, Any]) -> None:
    """Print the human-readable validation summary for a report returned by summarize()."""
    total = report["files"]
    print(f"Aimbeast SGO validator: {total} target files")
    if report["missing"]:
        print("MISSING PATHS: " + ", ".join(report["missing"]))
    grand_pass = 0
    for ext in EXTENSIONS:
        s = report["types"][ext]
        grand_pass += s["passed"]
        engines = ", ".join(f"{k}={v}" for k, v in sorted(s["engines"].items()))
        counts = ", ".join(f"{k}={v}" for k, v in sorted(s["record_counts"].items()))
        chunks = ", ".join(f"{k}={v}" for k, v in sorted(s["chunk_counts"].items()))
        print(f"{ext:5s} files={s['total']} (game={s['game']}, ws={s['ws']}, other={s['other']}) "
              f"unique_files={s['unique_files']} unique_payloads={s['unique_payloads']}")
        print(f"      engines: {engines or '-'}")
        print(f"      record counts: {counts or '-'}")
        print(f"      chunks: {chunks or '-'}; max payload {s['max_payload']} bytes")
        print(f"      PASS {s['passed']}/{s['total']} structural+roundtrip; "
              f"fresh-zlib compressed bytes identical {s['fresh_identical']}/{s['passed']}")
    print(f"TOTAL: {grand_pass}/{total} files pass structural validation, payload round-trip and container rebuild")
    if report["failures"]:
        print(f"FAILURES: {len(report['failures'])}")
        for fail in report["failures"]:
            print(f"  FAIL {fail['path']} [{fail['ext']}]: {fail['error']}")
    else:
        print("FAILURES: 0")


def json_ready(report: Dict[str, Any]) -> Dict[str, Any]:
    """Convert a summarize() report into JSON-serializable objects."""
    out = {
        "files": report["files"],
        "missing": report["missing"],
        "failures": report["failures"],
        "types": {},
    }
    for ext, s in report["types"].items():
        out["types"][ext] = {
            "total": s["total"],
            "game": s["game"],
            "ws": s["ws"],
            "other": s["other"],
            "unique_files": s["unique_files"],
            "unique_payloads": s["unique_payloads"],
            "engines": dict(s["engines"]),
            "record_counts": {str(k): v for k, v in s["record_counts"].items()},
            "chunk_counts": {str(k): v for k, v in s["chunk_counts"].items()},
            "max_payload": s["max_payload"],
            "fresh_identical": s["fresh_identical"],
            "passed": s["passed"],
        }
    return out


def main(argv: Optional[Sequence[str]] = None) -> int:
    """CLI entry point: parse arguments, run validation and return process exit code."""
    parser = argparse.ArgumentParser(description="Validate Aimbeast .bot/.char/.weap/.map SGO files.")
    parser.add_argument("paths", nargs="*", help="files or directories to scan (default: installed game + workshop)")
    parser.add_argument("--verbose", action="store_true", help="print PASS/FAIL for every file")
    parser.add_argument("--json", metavar="OUT", help="write JSON summary to OUT (or - for stdout)")
    args = parser.parse_args(argv)
    paths = args.paths if args.paths else list(DEFAULT_PATHS)
    report, failures = summarize(paths, verbose=args.verbose)
    if args.json:
        text = json.dumps(json_ready(report), indent=2, sort_keys=True)
        if args.json == "-":
            print(text)
        else:
            with open(args.json, "w", encoding="utf-8") as fh:
                fh.write(text + "\n")
    print_report(report)
    if report["missing"] or failures:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
