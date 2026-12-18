#!/usr/bin/env python3
"""Decode Aimbeast movement SGO files (`.lmp` = LMP_C, `.tds` = TDS_C) and report corpus stats.

Format notes (confirmed over installed + workshop corpus):
  * Container: concatenated 48-byte records ``<6Q`` magic=0x9E2A83C1, chunk_size=0x20000,
    comp_size, uncomp_size, comp_size, uncomp_size, followed by a zlib stream. Inflated
    chunks concatenate into the payload.
  * Payload: SGO save header (total_minus4 u32, 7 u32, 522 u32, engine version, branch FString,
    zero u32, one u8, class_path FString, end_marker u64, count u64) then ``count`` property
    records.
  * Property record: name FString (len incl NUL), P u64 (absolute payload offset), value bytes
    from here to ``P + 4``; the next record starts at ``P + 4``. Last 4 bytes of the payload are
    a zero tail.
  * Value encodings: Bool = 1 byte; Int = i32; Float = f32; Array<Float> = i32 count + f32[];
    Array<Str> = i32 count + FString[].

Docs: docs/aimbeast-sgo-format.md section 6 (`.bot`), docs/aimbeast-scen-format.md section on
SGO classes. Read-only. Usage:
    python decod_aimbeast_movement.py FILE [FILE ...] [--json] [--stats]
"""
from __future__ import annotations

import argparse
import json
import os
import struct
import sys
import zlib
from collections import Counter, OrderedDict
from dataclasses import dataclass, field
from typing import Any, Dict, Iterable, List, Optional, Sequence, Tuple

MAGIC = 0x9E2A83C1
STEAM_APPS = r"C:\Program Files (x86)\Steam\steamapps"
AIMBEAST_TRAINER = os.path.join(STEAM_APPS, "common", "Aimbeast", "Aimbeast", "Trainer")
AIMBEAST_WORKSHOP = os.path.join(STEAM_APPS, "workshop", "content", "1100990")
DEFAULT_DIRS = [
    os.path.join(AIMBEAST_TRAINER, "Bots", "LMP"),
    os.path.join(AIMBEAST_TRAINER, "Bots", "TDS"),
    AIMBEAST_WORKSHOP,
]

LMP_CLASS_PATH = "/Game/Aimbeast/SGOs/LMP.LMP_C"
TDS_CLASS_PATH = "/Game/Aimbeast/SGOs/TDS.TDS_C"

LMP_BOOL_FIELDS: Tuple[str, ...] = (
    "CanCrouch?", "CanIdle?", "CanJump?", "ForcedLR?", "ForcedFB?", "AvoidRepeatingDodgeDirections",
)
"""LMP_C properties stored as BoolPropertyData (1 byte)."""

LMP_FLOAT_FIELDS: Tuple[str, ...] = (
    "LeftWeight", "RightWeight", "ForwardWeight", "BackWeight",
    "IdleTimer", "IdleChance", "IdleTimeMin", "IdleTimeMax",
    "JumpTimer", "JumpChance",
    "CrouchTimer", "CrouchChance", "CrouchTimeMin", "CrouchTimeMax",
    "CrouchHeightMultiplier", "CrouchSpeedMultiplier",
    "LeftMinTime", "LeftMaxTime", "RightMinTime", "RightMaxTime",
    "ForwardMinTime", "ForwardMaxTime", "BackMinTime", "BackMaxTime",
    "GameVersion",
)
"""LMP_C properties stored as FloatPropertyData (f32)."""

LMP_INT_FIELDS: Tuple[str, ...] = ("JumpMaxCount",)
"""LMP_C properties stored as IntPropertyData (i32)."""

LMP_CLASS_ONLY_FIELDS: Tuple[str, ...] = (
    "JumpTimerMax", "InAirJumpTimer", "InAirJumpTimerMax",
    "LR Swap Pause Time", "LR Swap Pause Time Max", "LR Swap Pause Chance",
    "FB Swap Pause Time", "FB Swap Pause Time Max", "FB Swap Pause Chance",
)
"""LMP_C class-level float fields read by AB_M_BOT that no shipped `.lmp` serializes.

`JumpTimerMax` also appears in the extracted `LMP.uasset` NameMap; the InAir/Swap Pause names
appear only in AB_M_BOT bytecode (`CallFunc_Array_Get_Item_1.self.<name>`). Unserialized
properties keep their class defaults; SaveSystem defaults for these are not observable on disk
(assumed 0, inferred)."""

TDS_TRACKS: Tuple[str, ...] = (
    "Idle", "Right", "Left", "Forward", "Backwards",
    "Right_Forward", "Left_Forward", "Right_Backwards", "Left_Backwards",
)
"""TDS_C recorded tracks; each has `A_<track>_Times` (Array<Float>) and `A_<track>_Actions` (Array<Str>)."""

TDS_FLOAT_FIELDS: Tuple[str, ...] = (
    "CrouchChance", "CrouchMinTime", "CrouchMaxTime",
    "IdleChance", "IdleMinTime", "IdleMaxTime",
    "JumpChance", "TotalTimeRecorded", "GameVersion",
)
"""TDS_C scalar FloatPropertyData fields."""


class SgoError(Exception):
    """Raised when an SGO movement file is malformed."""


@dataclass
class PayloadHeader:
    """Decoded SGO save-system payload header for an `.lmp`/`.tds` file."""

    end_marker: int
    """u64 stored as `payload_len - 8`; equals the last record's P field."""
    count: int
    """Number of property records in the payload."""
    class_path: str
    """Class path FString (`/Game/Aimbeast/SGOs/LMP.LMP_C` or `.../TDS.TDS_C`)."""
    engine_branch: str
    """Engine branch FString (`++UE4+Release-4.26` in shipped files)."""
    payload_len: int
    """Total inflated payload length in bytes."""


@dataclass
class LmpProfile:
    """Decoded LMP_C movement profile values with absent fields filled from runtime defaults."""

    fields: Dict[str, Any] = field(default_factory=dict)
    """Present property values keyed by on-disk property name (bools, floats, ints)."""
    present: List[str] = field(default_factory=list)
    """Property names serialized in this file, in file order."""

    def get(self, name: str, default: Any = None) -> Any:
        """Return the value of property `name`, falling back to the runtime default when absent."""
        if name in self.fields:
            return self.fields[name]
        return LMP_RUNTIME_DEFAULTS.get(name, default)


LMP_RUNTIME_DEFAULTS: Dict[str, Any] = {
    "JumpMaxCount": 1,
    "CanCrouch?": True,
    "CanIdle?": True,
    "CanJump?": True,
    "ForcedLR?": False,
    "ForcedFB?": False,
    "AvoidRepeatingDodgeDirections": False,
}
"""Runtime defaults applied by AB_M_BOT `LoadMovementProfile` for absent LMP_C fields (TDS path)."""


@dataclass
class TdsProfile:
    """Decoded TDS_C time-domain strafing profile."""

    scalars: Dict[str, float] = field(default_factory=dict)
    """Scalar f32 fields (`CrouchChance`, `TotalTimeRecorded`, `GameVersion`, ...)."""
    times: Dict[str, List[float]] = field(default_factory=dict)
    """Track name -> cumulative timestamp array in seconds (`A_<track>_Times`)."""
    actions: Dict[str, List[str]] = field(default_factory=dict)
    """Track name -> action name array (`A_<track>_Actions`)."""
    present: List[str] = field(default_factory=list)
    """Property names serialized in this file, in file order."""


def f32(raw: bytes) -> float:
    """Decode four little-endian bytes as an IEEE-754 single-precision float."""
    return struct.unpack_from("<f", raw, 0)[0]


def decode_container(data: bytes) -> bytes:
    """Inflate an SGO container into its concatenated payload bytes."""
    payload = bytearray()
    pos = 0
    while pos < len(data):
        if len(data) - pos < 48:
            raise SgoError(f"truncated container header at {pos:#x}")
        magic, chunk_size, cs, us, cs2, us2 = struct.unpack_from("<6Q", data, pos)
        if magic != MAGIC:
            raise SgoError(f"bad magic {magic:#x} at {pos:#x}")
        if cs != cs2 or us != us2 or chunk_size == 0:
            raise SgoError(f"inconsistent container header at {pos:#x}")
        comp = data[pos + 48:pos + 48 + cs]
        if len(comp) != cs:
            raise SgoError(f"truncated zlib stream at {pos:#x}")
        raw = zlib.decompress(comp)
        if len(raw) != us:
            raise SgoError(f"inflated size mismatch at {pos:#x}")
        payload += raw
        pos += 48 + cs
    return bytes(payload)


def _read_fstring(buf: bytes, off: int) -> Tuple[str, int]:
    """Read a UE FString (i32 length including NUL, then bytes) at `off`; return (text, new_off)."""
    n = struct.unpack_from("<i", buf, off)[0]
    if n < 0 or off + 4 + n > len(buf):
        raise SgoError(f"bad FString length {n} at {off:#x}")
    text = buf[off + 4:off + 4 + n - 1].decode("latin1") if n else ""
    return text, off + 4 + n


def parse_header(payload: bytes) -> Tuple[PayloadHeader, int]:
    """Parse the SGO save payload header; return (header, offset of first property record)."""
    off = 0
    off += 12 + 6 + 4
    branch, off = _read_fstring(payload, off)
    off += 4
    off += 1
    class_path, off = _read_fstring(payload, off)
    end_marker, count = struct.unpack_from("<QQ", payload, off)
    off += 16
    return PayloadHeader(end_marker, count, class_path, branch, len(payload)), off


def parse_records(payload: bytes) -> Tuple[PayloadHeader, "OrderedDict[str, bytes]"]:
    """Split the payload into ordered name -> raw value bytes records."""
    hdr, off = parse_header(payload)
    records: "OrderedDict[str, bytes]" = OrderedDict()
    for _ in range(hdr.count):
        name, off = _read_fstring(payload, off)
        end = struct.unpack_from("<Q", payload, off)[0]
        true_end = end + 4
        if true_end > len(payload) or true_end < off + 8:
            raise SgoError(f"bad record end {end} for {name} at {off:#x}")
        records[name] = payload[off + 8:true_end]
        off = true_end
    return hdr, records


def _decode_float_array(raw: bytes) -> List[float]:
    """Decode an Array<Float> value (i32 count + f32 elements)."""
    n = struct.unpack_from("<i", raw, 0)[0]
    return list(struct.unpack_from(f"<{n}f", raw, 4))


def _decode_str_array(raw: bytes) -> List[str]:
    """Decode an Array<Str> value (i32 count + FString elements)."""
    n = struct.unpack_from("<i", raw, 0)[0]
    out: List[str] = []
    off = 4
    for _ in range(n):
        text, off = _read_fstring(raw, off)
        out.append(text)
    return out


def decode_lmp(records: "OrderedDict[str, bytes]") -> LmpProfile:
    """Decode LMP_C property records using the fixed typed schema."""
    prof = LmpProfile(present=list(records.keys()))
    for name, raw in records.items():
        if name in LMP_BOOL_FIELDS:
            prof.fields[name] = bool(raw[0])
        elif name in LMP_INT_FIELDS:
            prof.fields[name] = struct.unpack_from("<i", raw, 0)[0]
        elif name in LMP_FLOAT_FIELDS:
            prof.fields[name] = f32(raw)
        else:
            raise SgoError(f"unknown LMP_C property {name!r} ({len(raw)} bytes)")
    return prof


def decode_tds(records: "OrderedDict[str, bytes]") -> TdsProfile:
    """Decode TDS_C property records: scalar floats plus nine Times/Actions track pairs."""
    prof = TdsProfile(present=list(records.keys()))
    for name, raw in records.items():
        if name in TDS_FLOAT_FIELDS:
            prof.scalars[name] = f32(raw)
        elif name.startswith("A_") and name.endswith("_Times"):
            prof.times[name[2:-6]] = _decode_float_array(raw)
        elif name.startswith("A_") and name.endswith("_Actions"):
            prof.actions[name[2:-8]] = _decode_str_array(raw)
        else:
            raise SgoError(f"unknown TDS_C property {name!r} ({len(raw)} bytes)")
    return prof


def decode_file(path: str) -> Dict[str, Any]:
    """Decode one `.lmp` or `.tds` file into a summary dict."""
    with open(path, "rb") as fh:
        payload = decode_container(fh.read())
    hdr, records = parse_records(payload)
    if hdr.class_path == LMP_CLASS_PATH:
        prof = decode_lmp(records)
        return {"path": path, "kind": "lmp", "header": vars(hdr), "profile": vars(prof)}
    if hdr.class_path == TDS_CLASS_PATH:
        prof = decode_tds(records)
        return {"path": path, "kind": "tds", "header": vars(hdr), "profile": vars(prof)}
    raise SgoError(f"unsupported class path {hdr.class_path!r} in {path}")


def find_movement_files(paths: Sequence[str]) -> List[str]:
    """Expand directories (recursively) and files into a sorted list of `.lmp`/`.tds` paths."""
    out: List[str] = []
    for p in paths:
        if os.path.isdir(p):
            for dirpath, _dirs, files in os.walk(p):
                for fn in files:
                    if fn.lower().endswith((".lmp", ".tds")):
                        out.append(os.path.join(dirpath, fn))
        elif os.path.isfile(p):
            out.append(p)
    return sorted(set(out))


def _stat_rows(values: Iterable[Any]) -> Dict[str, Any]:
    """Compute count, distinct, min, max and top values for a sequence of scalars."""
    vals = list(values)
    nums = [v for v in vals if isinstance(v, (int, float)) and not isinstance(v, bool)]
    row: Dict[str, Any] = {"count": len(vals), "distinct": len(set(vals))}
    if nums:
        row["min"] = round(float(min(nums)), 6)
        row["max"] = round(float(max(nums)), 6)
    row["top"] = [
        {"value": k, "n": n}
        for k, n in Counter(round(v, 4) if isinstance(v, float) else v for v in vals).most_common(4)
    ]
    return row


def collect_stats(paths: Sequence[str]) -> Dict[str, Any]:
    """Decode every movement file under `paths` and aggregate per-field corpus statistics."""
    lmp_fields: Dict[str, List[Any]] = {}
    lmp_versions: Counter = Counter()
    tds_scalars: Dict[str, List[Any]] = {}
    tds_tracks: Dict[str, Dict[str, Any]] = {}
    out: Dict[str, Any] = {"files": {}, "lmp": {}, "tds": {}}
    counts: Counter = Counter()
    for path in find_movement_files(paths):
        doc = decode_file(path)
        counts[doc["kind"]] += 1
        if doc["kind"] == "lmp":
            for k, v in doc["profile"]["fields"].items():
                lmp_fields.setdefault(k, []).append(v)
            lmp_versions[round(doc["profile"]["fields"].get("GameVersion", 0.0), 4)] += 1
        else:
            for k, v in doc["profile"]["scalars"].items():
                tds_scalars.setdefault(k, []).append(v)
            for track in TDS_TRACKS:
                times = doc["profile"]["times"].get(track, [])
                acts = doc["profile"]["actions"].get(track, [])
                st = tds_tracks.setdefault(track, {"nonempty": 0, "counts": [], "actions": Counter()})
                if times:
                    st["nonempty"] += 1
                    st["counts"].append(len(times))
                st["actions"].update(acts)
    out["files"] = {"lmp": counts["lmp"], "tds": counts["tds"], "total": sum(counts.values())}
    out["lmp"]["game_versions"] = {str(k): v for k, v in sorted(lmp_versions.items())}
    out["lmp"]["fields"] = {k: _stat_rows(v) for k, v in sorted(lmp_fields.items())}
    out["tds"]["scalars"] = {k: _stat_rows(v) for k, v in sorted(tds_scalars.items())}
    out["tds"]["tracks"] = {
        track: {
            "nonempty": st["nonempty"],
            "count_range": [min(st["counts"]), max(st["counts"])] if st["counts"] else None,
            "actions": dict(st["actions"].most_common()),
        }
        for track, st in tds_tracks.items()
    }
    return out


def format_profile(doc: Dict[str, Any]) -> str:
    """Render a decoded `.lmp`/`.tds` dict as a compact human-readable block."""
    lines = [f"== {doc['path']} [{doc['kind']}]"]
    if doc["kind"] == "lmp":
        for k, v in doc["profile"]["fields"].items():
            lines.append(f"  {k:28s} {v}")
    else:
        for k, v in doc["profile"]["scalars"].items():
            lines.append(f"  {k:28s} {v}")
        for track in TDS_TRACKS:
            times = doc["profile"]["times"].get(track, [])
            acts = doc["profile"]["actions"].get(track, [])
            lines.append(f"  track {track:16s} times={len(times)} actions={len(acts)}")
    return "\n".join(lines)


def main(argv: Optional[Sequence[str]] = None) -> int:
    """CLI entry point: decode files or report corpus stats."""
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("paths", nargs="*", help="files or directories (default: installed + workshop movement dirs)")
    ap.add_argument("--json", action="store_true", help="emit JSON instead of text")
    ap.add_argument("--stats", action="store_true", help="aggregate corpus statistics instead of dumping files")
    args = ap.parse_args(argv)
    paths = args.paths or DEFAULT_DIRS
    if args.stats:
        stats = collect_stats(paths)
        print(json.dumps(stats, indent=2) if args.json else json.dumps(stats))
        return 0
    docs = [decode_file(p) for p in find_movement_files(paths)]
    if args.json:
        print(json.dumps(docs, indent=2))
    else:
        for doc in docs:
            print(format_profile(doc))
    return 0


if __name__ == "__main__":
    sys.exit(main())
