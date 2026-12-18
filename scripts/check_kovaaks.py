#!/usr/bin/env python3
"""Validate the KovaaK's `.sce` parser in kov_scen_dump.py over a real corpus.

Parses every `.sce` found, then reports totals/failures, encoding quirks, map
kinds, section block counts and key coverage. Read-only.

Default roots (used when no PATH is given), all under the local Steam install:
  * `Saved\\SaveGames\\Scenarios`          installed scenarios
  * `Content\\Application\\Data\\ModelTest.sce`
  * `Saved\\tmp`
  * `steamapps\\workshop\\content\\824270`  workshop scenarios

Usage:
    python check_kovaaks.py [PATH ...] [--keys] [--json OUT]

PATH may be a file or a directory (searched recursively for *.sce); passing any PATH
replaces the defaults. With --keys the per-key block/file counts are printed; --json
writes the full report as JSON (`--json -` prints JSON instead of the text report).
Exit code 1 if any file fails to parse (or an explicit PATH does not exist).
"""
from __future__ import annotations

import argparse
import json
import os
import re
import sys
from collections import Counter, defaultdict

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import kov_scen_dump as K

STEAM_APPS = r"C:\Program Files (x86)\Steam\steamapps"
GAME_DIR = os.path.join(STEAM_APPS, "common", "FPSAimTrainer", "FPSAimTrainer")
SCENARIOS_DIR = os.path.join(GAME_DIR, "Saved", "SaveGames", "Scenarios")
WORKSHOP_DIR = os.path.join(STEAM_APPS, "workshop", "content", "824270")

DEFAULT_PATHS = [
    SCENARIOS_DIR,
    os.path.join(GAME_DIR, "Content", "Application", "Data", "ModelTest.sce"),
    os.path.join(GAME_DIR, "Saved", "tmp"),
    WORKSHOP_DIR,
]

TOP = "Top-level"
SCOPES = [TOP] + K.SCE_SECTIONS
HEADER_RE = re.compile(r"^\s*\[([^\[\]]+)\]\s*$")


def origin(path: str) -> str:
    """Classify a file as installed Scenarios ('inst'), workshop ('ws') or 'other'."""
    p = os.path.normcase(os.path.abspath(path))
    if p.startswith(os.path.normcase(SCENARIOS_DIR) + os.sep):
        return "inst"
    if p.startswith(os.path.normcase(WORKSHOP_DIR) + os.sep):
        return "ws"
    return "other"


def collect(paths):
    """Expand files/directories into a de-duplicated list of absolute *.sce paths."""
    files, missing = [], []
    for p in paths:
        if os.path.isfile(p):
            if p.lower().endswith(".sce"):
                files.append(os.path.abspath(p))
        elif os.path.isdir(p):
            for dp, dn, fn in os.walk(p):
                dn.sort()
                for f in sorted(fn):
                    if f.lower().endswith(".sce"):
                        files.append(os.path.abspath(os.path.join(dp, f)))
        else:
            missing.append(p)
    seen, uniq = set(), []
    for f in files:
        key = os.path.normcase(f)
        if key not in seen:
            seen.add(key)
            uniq.append(f)
    return uniq, missing


def classify_encoding(raw: bytes) -> str:
    """Mirror the quirk handling in kov_scen_dump.read_text()."""
    if raw[:2] in (b"\xff\xfe", b"\xfe\xff"):
        return "utf16-bom"
    if raw[:3] == b"\xef\xbb\xbf":
        return "utf8-bom"
    if raw[:4] == b"\xe6\xac\x5b\xf5":
        return "binary-prefix"
    if len(raw) >= 4 and raw[1:4:2] == b"\x00\x00":
        return "utf16le-nobom"
    try:
        raw.decode("utf-8")
    except UnicodeDecodeError:
        return "other-non-utf8"
    return "utf8"


def scan_structure(text: str):
    """Return (unknown section headers, count of ignored non-Key=Value lines)."""
    unknown, ignored = [], 0
    for line in text.split("\n"):
        s = line.strip()
        if not s:
            continue
        m = HEADER_RE.match(s)
        if m:
            name = m.group(1)
            if name == "Map Data":
                break
            if name not in K.SCE_SECTIONS:
                unknown.append(name)
            continue
        if "=" not in line:
            ignored += 1
    return unknown, ignored


def check_file(path: str):
    """Parse one file; return (doc, error). Validates the embedded map too."""
    try:
        doc = K.load(path)
    except Exception as e:  # noqa: BLE001 - report any parser failure
        return None, f"{type(e).__name__}: {e}"
    m = doc["map"]
    kind = m.get("kind")
    if kind in ("json_error", "json_array_error"):
        return None, f"map decode error: {m.get('error')}"
    if kind == "unknown":
        return None, f"unknown [Map Data] format: {m.get('first_line')!r}"
    if kind == "none":
        return None, "no [Map Data] section"
    return doc, None


def run(paths):
    """Parse every collected file and aggregate the corpus report dict."""
    files, missing = collect(paths)
    enc_counts = Counter()
    origins = Counter()
    map_kinds = Counter()
    json_versions = Counter()
    reflex_headers = Counter()
    trailing_files = 0
    section_blocks = Counter()
    section_files = Counter()
    top_files = 0
    unknown_headers = Counter()
    ignored_lines = 0
    bad_name_first = 0
    failures = []
    parsed = 0
    blank_cols = {"files": 0, "occ": 0, "inst": 0, "ws": 0, "other": 0}
    key_stats = {scope: defaultdict(lambda: dict(blank_cols)) for scope in SCOPES}

    for path in files:
        raw = open(path, "rb").read()
        enc_counts[classify_encoding(raw)] += 1
        doc, err = check_file(path)
        if err is not None:
            failures.append({"file": path, "error": err})
            continue
        parsed += 1
        o = origin(path)
        origins[o] += 1

        if doc["top"]:
            top_files += 1
        for k in doc["top"]:
            st = key_stats[TOP][k]
            st["files"] += 1
            st["occ"] += 1
            st[o] += 1

        for sname, blocks in doc["sections"].items():
            section_blocks[sname] += len(blocks)
            section_files[sname] += 1
            keys_in_file = set()
            for block in blocks:
                if not block:
                    bad_name_first += 1
                elif next(iter(block)) != "Name":
                    bad_name_first += 1
                for k in block:
                    st = key_stats[sname][k]
                    st["occ"] += 1
                    st[o] += 1
                    keys_in_file.add(k)
            for k in keys_in_file:
                key_stats[sname][k]["files"] += 1

        m = doc["map"]
        kind = m["kind"]
        map_kinds[kind] += 1
        if kind == "json":
            json_versions[str(m.get("version"))] += 1
            if "trailing_bytes" in m:
                trailing_files += 1
        elif kind == "reflex":
            reflex_headers[m.get("header")] += 1

        unknown, ignored = scan_structure(K.read_text(path))
        unknown_headers.update(unknown)
        ignored_lines += ignored

    report = {
        "roots": list(paths),
        "missing_roots": missing,
        "total": len(files),
        "parsed": parsed,
        "failures": failures,
        "origins": dict(origins),
        "encoding": dict(enc_counts),
        "maps": {
            "kinds": dict(map_kinds),
            "json_versions": dict(json_versions),
            "json_trailing_bytes": trailing_files,
            "reflex_headers": dict(reflex_headers),
        },
        "sections": {
            s: {
                "blocks": section_blocks[s],
                "files": section_files[s],
                "keys": len(key_stats[s]),
            }
            for s in K.SCE_SECTIONS
        },
        "top_level": {"files": top_files, "keys": len(key_stats[TOP])},
        "structure": {
            "unknown_headers": dict(unknown_headers),
            "ignored_non_kv_lines": ignored_lines,
            "blocks_without_leading_name": bad_name_first,
        },
        "keys": {
            scope: {k: st for k, st in sorted(key_stats[scope].items())}
            for scope in SCOPES
        },
    }
    return report


def format_report(rep, show_keys: bool) -> str:
    """Render a run() report as the plain-text summary (optionally with the key table)."""
    out = ["KovaaK's .sce corpus check"]
    out.append("roots:")
    out.extend(f"  {r}" for r in rep["roots"])
    if rep["missing_roots"]:
        out.append("missing roots (skipped):")
        out.extend(f"  {r}" for r in rep["missing_roots"])
    out.append(
        f"files: {rep['total']}  parsed OK: {rep['parsed']}  failures: {len(rep['failures'])}"
    )
    for f in rep["failures"]:
        out.append(f"  FAIL {f['file']}: {f['error']}")
    origins = rep["origins"]
    if origins:
        out.append(
            "files by origin: "
            + ", ".join(f"{k} {origins.get(k, 0)}" for k in ("inst", "ws", "other"))
        )

    out.append("")
    out.append("Encoding:")
    for name, n in sorted(rep["encoding"].items(), key=lambda kv: (-kv[1], kv[0])):
        out.append(f"  {name:16s} {n}")

    maps = rep["maps"]
    out.append("")
    out.append("Maps:")
    versions = ", ".join(f"{k}={v}" for k, v in sorted(maps["json_versions"].items())) or "-"
    out.append(
        f"  json    {maps['kinds'].get('json', 0):5d}  versions: {versions}; "
        f"files with trailing bytes: {maps['json_trailing_bytes']}"
    )
    headers = ", ".join(f"{k}={v}" for k, v in maps["reflex_headers"].items()) or "-"
    out.append(f"  reflex  {maps['kinds'].get('reflex', 0):5d}  headers: {headers}")

    out.append("")
    out.append("Key coverage (blocks / files / distinct keys):")
    out.append(f"  {'scope':26s} {'blocks':>7s} {'files':>7s} {'keys':>5s}")
    tl = rep["top_level"]
    out.append(f"  {'Top-level':26s} {tl['files']:7d} {tl['files']:7d} {tl['keys']:5d}")
    for s in K.SCE_SECTIONS:
        st = rep["sections"][s]
        out.append(f"  {s:26s} {st['blocks']:7d} {st['files']:7d} {st['keys']:5d}")
    total_pairs = tl["keys"] + sum(rep["sections"][s]["keys"] for s in K.SCE_SECTIONS)
    out.append(f"  ({total_pairs} (scope, key) pairs)")

    st = rep["structure"]
    unknown = ", ".join(f"[{k}] x{v}" for k, v in st["unknown_headers"].items())
    out.append("")
    out.append(
        "Structure: "
        f"non-standard section headers: {sum(st['unknown_headers'].values())}"
        + (f" ({unknown})" if unknown else "")
        + f"; blocks not starting with Name: {st['blocks_without_leading_name']}"
        + f"; ignored non-Key=Value lines before [Map Data]: {st['ignored_non_kv_lines']}"
    )

    if show_keys:
        for scope in SCOPES:
            stats = rep["keys"][scope]
            if not stats:
                continue
            out.append("")
            out.append(f"[{scope}] keys ({len(stats)}):")
            out.append(f"  {'Key':42s} {'occ':>6s} {'files':>6s} {'inst':>6s} {'ws':>6s} {'other':>6s}")
            for k, s in sorted(stats.items(), key=lambda kv: (-kv[1]["occ"], kv[0])):
                out.append(
                    f"  {k:42s} {s['occ']:6d} {s['files']:6d} "
                    f"{s['inst']:6d} {s['ws']:6d} {s['other']:6d}"
                )
    return "\n".join(out)


def main(argv=None) -> int:
    """CLI entry point: run the check, print/save the report and return the exit code."""
    ap = argparse.ArgumentParser(
        description="Validate KovaaK's .sce files with kov_scen_dump.py."
    )
    ap.add_argument(
        "paths", nargs="*", help="files or directories to scan (default: installed corpus + workshop)"
    )
    ap.add_argument("--keys", action="store_true", help="print per-key block/file counts")
    ap.add_argument(
        "--json", metavar="OUT", help="write full report as JSON ('-' = stdout instead of text)"
    )
    args = ap.parse_args(argv)
    explicit = bool(args.paths)
    report = run(args.paths or DEFAULT_PATHS)

    if args.json == "-":
        json.dump(report, sys.stdout, ensure_ascii=False, indent=1)
        sys.stdout.write("\n")
    else:
        print(format_report(report, args.keys))
        if args.json:
            with open(args.json, "w", encoding="utf-8") as f:
                json.dump(report, f, ensure_ascii=False, indent=1)
                f.write("\n")
            print(f"\nJSON report written to {args.json}")

    if report["total"] == 0:
        print("no .sce files found", file=sys.stderr)
        return 2
    if report["failures"]:
        return 1
    if explicit and report["missing_roots"]:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
