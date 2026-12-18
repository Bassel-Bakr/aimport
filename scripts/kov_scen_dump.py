#!/usr/bin/env python3
"""Dump a KovaaK's `.sce` scenario definition into a dict and print it.

Format spec: docs/kovaaks-sce-format.md. Read-only. Usage:
    python kov_scen_dump.py FILE [FILE ...] [--json] [--raw] [--full]
"""
from __future__ import annotations

import argparse
import json
import os
import re
import sys
from collections import Counter

SCE_SECTIONS = [
    "Aim Profile",
    "Bot Profile",
    "Bot Rotation Profile",
    "Character Profile",
    "Dodge Profile",
    "Weapon Profile",
    "Weapon Ability Profile",
    "Movement Ability Profile",
    "Melee Ability Profile",
    "Sprint Ability Profile",
]

NUM =r"[+-]?(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?"
NUM_RE = re.compile(rf"^{NUM}$")
INT_RE = re.compile(r"^[+-]?\d+$")
VEC3_RE = re.compile(r"^X=(\S+) Y=(\S+) Z=(\S+)$")
SECTION_RE = re.compile(r"^\[([^\[\]]+)\]\s*$")
# Keys whose value is a ';'-separated list of fixed slots. A one-slot list has no ';' at all
# (e.g. DodgeProfileWeights=1.0), so the key name decides list-ness, never the text.
# Name-list elements always stay strings; numeric-list elements coerce per element.
NAME_LIST_KEYS = {
    "PlayerCharacters", "BotCharacters", "AddedBots", "DodgeProfileNames",
    "WeaponProfileNames", "WeaponsProfileNames", "AimingProfileNames", "AbilityProfileNames",
    "ProfileNames",
}
NUM_LIST_KEYS = {"BotMaxLives", "BotTeams", "DodgeProfileWeights", "WeaponProfileWeights", "ProfileWeights"}


def read_text(path: str) -> str:
    """Read a .sce file, tolerating the encoding quirks, and normalise newlines."""
    raw = open(path, "rb").read()
    if raw[:2] in (b"\xff\xfe", b"\xfe\xff"):
        text = raw.decode("utf-16", errors="replace")
    elif raw[:3] == b"\xef\xbb\xbf":
        text = raw.decode("utf-8-sig", errors="replace")
    elif len(raw) >= 4 and raw[1:4:2] == b"\x00\x00":
        # Defensive: NUL-interleaved UTF-16LE without BOM (none in the current corpus).
        text = raw.decode("utf-16-le", errors="replace").lstrip("﻿")
    else:
        try:
            text = raw.decode("utf-8")
        except UnicodeDecodeError:
            # The 24 binary-prefixed files (3 installed, 21 workshop) are not valid UTF-8.
            text = raw.decode("cp1252", errors="replace")
    # 24 files carry a 12-byte binary header before "Name=" (spec section 1.1).
    if "Name=" not in text[:2] and "Name=" in text[:64] and not text.lstrip("﻿").startswith("["):
        text = text[text.index("Name="):]
    return text.replace("\r\n", "\n").replace("\r", "\n")


def clean_key(key: str) -> str:
    """Strip a UTF-8 BOM and stray non-printable bytes glued to a key name."""
    # Some installed files carry a UTF-8 BOM or stray control bytes glued to the first key.
    cleaned = "".join(ch for ch in key if ch == " " or ch.isprintable())
    return cleaned.strip() or key.strip()


# Free-text keys: never coerce (a character/profile/map may literally be called "773" or "360").
STR_KEYS = {"Name", "Description", "PlayerProfile", "MapName", "SearchTags", "ADSScope"}


def coerce(key: str, value: str, raw: bool = False):
    """Convert an INI string value to bool/int/float/vec3/list where unambiguous."""
    if raw or key in STR_KEYS:
        return value
    base = key.rsplit("_", 1)[-1]
    if base in NAME_LIST_KEYS:
        return value.split(";")
    if base in NUM_LIST_KEYS:
        return [coerce("", p) for p in value.split(";")]
    if value in ("true", "True"):
        return True
    if value in ("false", "False"):
        return False
    m = VEC3_RE.match(value)
    if m:
        try:
            return {"x": float(m.group(1)), "y": float(m.group(2)), "z": float(m.group(3))}
        except ValueError:
            pass
    if INT_RE.match(value):
        return int(value)
    if NUM_RE.match(value):
        return float(value)
    if "," in value and all(NUM_RE.match(p) for p in value.split(",")):
        return [float(p) for p in value.split(",")]
    return value


def _kv(line: str):
    """Split a `Key=Value` line at the first `=` into (cleaned key, value), or None."""
    if "=" not in line:
        return None
    k, v = line.split("=", 1)
    return clean_key(k), v


def parse_sce(text: str):
    """Return (top_dict_raw, {section_name: [raw_dict, ...]}, map_text)."""
    lines = text.split("\n")
    top: dict = {}
    sections = {name: [] for name in SCE_SECTIONS}
    cur = None
    map_text = None
    for i, line in enumerate(lines):
        s = line.strip()
        if not s:
            continue
        m = SECTION_RE.match(s)
        if m and (m.group(1) in SCE_SECTIONS or m.group(1) == "Map Data"):
            name = m.group(1)
            if name == "Map Data":
                map_text = "\n".join(lines[i + 1:]).strip("\n")
                break
            cur = {}
            sections[name].append(cur)
            continue
        kv = _kv(line)
        if kv is None:
            continue
        if cur is None:
            top[kv[0]] = kv[1]
        else:
            cur[kv[0]] = kv[1]
    return top, sections, map_text


def _summary_common(text: str):
    """Summarise raw `[Map Data]` text: JSON map, Reflex Arena map, or unknown."""
    t = text.strip()
    if t.startswith("{"):
        try:
            # raw_decode: some files append a binary trailer after the map's closing "}".
            data, end = json.JSONDecoder().raw_decode(t)
        except json.JSONDecodeError as e:
            return {"kind": "json_error", "error": str(e)}
        objs = data.get("objects", [])
        by_type = Counter(o.get("type") for o in objs)
        names = Counter(f"{o.get('type')}:{o.get('name')}" for o in objs)
        meshes = Counter(o.get("mesh") for o in objs if o.get("type") == "brush" and o.get("mesh"))
        out = {
            "kind": "json",
            "version": data.get("version"),
            "materialSets": len(data.get("materialSets", [])),
            "objects": len(objs),
            "by_type": dict(by_type.most_common()),
            "names": dict(names.most_common(12)),
            "meshes": dict(meshes.most_common(12)),
        }
        if t[end:].strip():
            out["trailing_bytes"] = len(t) - end
        return out
    if t.startswith("reflex map"):
        brushes = 0
        entities = Counter()
        for ln in t.split("\n"):
            s = ln.strip()
            if s == "brush":
                brushes += 1
            elif s.startswith("type "):
                entities[s.split(None, 1)[1]] += 1
        first = t.split("\n", 1)[0].strip()
        return {"kind": "reflex", "header": first, "brushes": brushes, "entities": dict(entities.most_common())}
    return {"kind": "unknown", "first_line": t.split("\n", 1)[0][:80]}


def load(path: str, raw: bool = False, full: bool = False) -> dict:
    """Read a .sce file and return its parsed dict (`file`, `top`, `sections`, `map`)."""
    text = read_text(path)
    top_raw, sec_raw, map_text = parse_sce(text)
    top = {k: coerce(k, v, raw) for k, v in top_raw.items()}
    sections = {
        name: [{k: coerce(k, v, raw) for k, v in d.items()} for d in blocks]
        for name, blocks in sec_raw.items()
    }
    doc = {
        "file": os.path.basename(path),
        "top": top,
        "sections": {k: v for k, v in sections.items() if v},
        "map": _summary_common(map_text) if map_text else {"kind": "none"},
    }
    if full and map_text:
        doc["map"]["raw"] = map_text
    return doc


def format_dump(doc: dict) -> str:
    """Render a `load()` result as the human-readable text dump."""
    out = [f"== {doc['file']}"]
    out.append(f"top ({len(doc['top'])} keys):")
    for k, v in doc["top"].items():
        out.append(f"  {k} = {json.dumps(v, ensure_ascii=False)}")
    out.append("sections:")
    for name, blocks in doc["sections"].items():
        for i, block in enumerate(blocks):
            suffix = f" #{i + 1}" if len(blocks) > 1 else ""
            out.append(f"  [{name}]{suffix} ({len(block)} keys)")
            for k, v in block.items():
                out.append(f"    {k} = {json.dumps(v, ensure_ascii=False)}")
    m = dict(doc["map"])
    raw = m.pop("raw", None)
    out.append(f"map: {json.dumps(m, ensure_ascii=False)}")
    if raw is not None:
        out.append(raw)
    return "\n".join(out)


def main(argv=None) -> int:
    """CLI entry point: load each file and print the text dump or JSON."""
    ap = argparse.ArgumentParser(description="Dump KovaaK's .sce scenario definitions.")
    ap.add_argument("files", nargs="+")
    ap.add_argument("--json", action="store_true", help="emit JSON instead of a readable dump")
    ap.add_argument("--raw", action="store_true", help="keep every value as the raw string")
    ap.add_argument("--full", action="store_true", help="include the raw [Map Data] text")
    args = ap.parse_args(argv)
    docs = [load(p, raw=args.raw, full=args.full) for p in args.files]
    if args.json:
        json.dump(docs if len(docs) > 1 else docs[0], sys.stdout, ensure_ascii=False, indent=1)
        sys.stdout.write("\n")
    else:
        for i, doc in enumerate(docs):
            if i:
                print()
            print(format_dump(doc))
    return 0


if __name__ == "__main__":
    sys.exit(main())
