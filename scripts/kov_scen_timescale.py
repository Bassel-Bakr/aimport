#!/usr/bin/env python3
"""Report `Timescale` / `Timelimit` / `TimeRefilledByKill` statistics over the `.sce` corpus.

Reads every `.sce` found under the default Steam corpus roots (same roots as
`check_kovaaks.py`) or explicit PATHs, using `kov_scen_dump.load`, and prints:
  * total parsed files and how many have `Timescale != 1`
  * the `Timescale` value distribution
  * the joint `(Timescale, Timelimit)` distribution for non-unit timescales
  * how many non-unit-timescale files also use `TimeRefilledByKill != 0`

Usage:
    python kov_scen_timescale.py [PATH ...] [--json OUT]
"""
from __future__ import annotations

import argparse
import json
import os
import sys
from collections import Counter

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import check_kovaaks as C
import kov_scen_dump as K


def collect_top_values(paths: list[str]) -> list[dict]:
    """Load each `.sce` under `paths` and return its parsed top-level dict."""
    files, missing = C.collect(paths)
    if missing:
        raise FileNotFoundError(f"missing path(s): {missing}")
    return [K.load(path)["top"] for path in files]


def summarize(tops: list[dict]) -> dict:
    """Compute Timescale/Timelimit/TimeRefilledByKill counts over parsed top dicts."""
    scale_counts: Counter = Counter()
    scaled_pairs: Counter = Counter()
    scaled_refill = 0
    non_unit = 0
    for top in tops:
        scale = top.get("Timescale", 1.0)
        if isinstance(scale, bool):
            continue
        scale = float(scale)
        scale_counts[scale] += 1
        if scale != 1.0:
            non_unit += 1
            scaled_pairs[(scale, top.get("Timelimit", 60.0))] += 1
            refill = top.get("TimeRefilledByKill", 0.0)
            if isinstance(refill, (int, float)) and not isinstance(refill, bool) and refill != 0:
                scaled_refill += 1
    return {
        "total": len(tops),
        "timescale_ne_1": non_unit,
        "timescale_distribution": {str(k): v for k, v in sorted(scale_counts.items())},
        "scaled_timescale_timelimit_pairs": {
            f"{k[0]}x{k[1]}": v for k, v in sorted(scaled_pairs.items())
        },
        "scaled_with_refill_by_kill": scaled_refill,
    }


def main(argv=None) -> int:
    """CLI entry point: gather corpus stats and print text or JSON."""
    ap = argparse.ArgumentParser(description="KovaaK's Timescale/Timelimit corpus statistics.")
    ap.add_argument("paths", nargs="*", help="files/dirs to scan (defaults to Steam corpus)")
    ap.add_argument("--json", metavar="OUT", help="write JSON report to OUT ('-' = stdout)")
    args = ap.parse_args(argv)
    tops = collect_top_values(args.paths or C.DEFAULT_PATHS)
    report = summarize(tops)
    text = json.dumps(report, indent=1, ensure_ascii=False)
    if args.json == "-":
        print(text)
    elif args.json:
        with open(args.json, "w", encoding="utf-8") as fh:
            fh.write(text + "\n")
        print(text)
    else:
        print(f"files: {report['total']}")
        print(f"Timescale != 1: {report['timescale_ne_1']}")
        print(f"Timescale distribution: {report['timescale_distribution']}")
        print(f"non-unit (timescale, timelimit): {report['scaled_timescale_timelimit_pairs']}")
        print(f"non-unit with TimeRefilledByKill != 0: {report['scaled_with_refill_by_kill']}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
