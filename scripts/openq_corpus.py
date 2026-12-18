#!/usr/bin/env python3
"""Corpus statistics for the open questions Q10, Q11 and Q12.

Parses every scenario in the KovaaK's corpus with `kov_scen_dump.py` and
summarises the fields relevant to the unit / formula questions:

* Q10 - Character Profile bounding-box and camera keys (`MainBB*`, `ProjBB*`,
  `CameraOffset`): value ranges, height-to-radius ratios, head-offset formulas.
* Q11 - Weapon / Character / Melee keys for spread, recoil and knockback:
  distinct values, boolean mixes, per-shot vector keys (`PSR*`, `PBS*`).
* Q12 - top-level FOV lock keys (`LockFOVRange`, `LockedFOVMin`,
  `LockedFOVMax`, `LockedFOVScale`): distributions and joint combinations,
  plus a search for any other top-level FOV / aspect key.

Read-only. Usage:
    python openq_corpus.py [PATH ...] [--only q10,q11,q12] [--json OUT]

PATH may be a file or a directory (searched recursively for *.sce); passing any
PATH replaces the defaults from `check_kovaaks.DEFAULT_PATHS`. `--json -`
prints the raw statistics as JSON instead of the text report.
"""
from __future__ import annotations

import argparse
import json
import math
import re
import sys
from collections import Counter, defaultdict

import check_kovaaks as C
import kov_scen_dump as K

Q10_KEYS = (
    "MainBBHeight",
    "MainBBRadius",
    "MainBBHeadRadius",
    "MainBBHeadOffset",
    "MainBBType",
    "MainBBHasHead",
    "ProjBBHeight",
    "ProjBBRadius",
    "ProjBBHeadRadius",
    "ProjBBHeadOffset",
    "ProjBBType",
    "ProjBBHasHead",
    "CameraOffset",
)
Q11_PATTERN = re.compile(r"(spread|recoil|knock|^psr|^pbs)", re.IGNORECASE)
Q12_KEYS = ("LockFOVRange", "LockedFOVMin", "LockedFOVMax", "LockedFOVScale", "LockedFOVScalar")
TOP_FOV_PATTERN = re.compile(r"(fov|aspect|hor\+|scale)", re.IGNORECASE)
ROUND_DIGITS = 4


def load_docs(paths):
    """Load and parse every scenario under paths, returning (docs, missing)."""
    files, missing = C.collect(paths)
    docs = []
    for path in files:
        try:
            doc = K.load(path)
        except Exception:
            continue
        doc["path"] = path
        docs.append(doc)
    return docs, missing


def rnd(value, digits=ROUND_DIGITS):
    """Round a float for stable grouping, or return None when not finite."""
    if value is None or not math.isfinite(value):
        return None
    out = round(float(value), digits)
    if out == 0.0:
        return 0.0
    return out


def as_num(value):
    """Return value as a finite float when it is numeric and not a bool."""
    if isinstance(value, bool) or value is None:
        return None
    if isinstance(value, (int, float)):
        return float(value) if math.isfinite(value) else None
    if isinstance(value, str):
        try:
            out = float(value)
        except ValueError:
            return None
        return out if math.isfinite(out) else None
    return None


def as_vec3(value):
    """Return value as an (x, y, z) float tuple, or None when not a 3-vector."""
    if isinstance(value, dict) and {"x", "y", "z"} <= set(value):
        parts = (value["x"], value["y"], value["z"])
    elif isinstance(value, (list, tuple)) and len(value) == 3:
        parts = value
    else:
        return None
    nums = [as_num(p) for p in parts]
    if any(n is None for n in nums):
        return None
    return tuple(nums)


def rvec3(vec):
    """Round every component of an (x, y, z) tuple for display and grouping."""
    return tuple(rnd(c) for c in vec)


def top_pairs(counter, limit=12):
    """Return the most common (value, count) pairs of a Counter as a list."""
    ordered = sorted(counter.items(), key=lambda kv: (-kv[1], str(kv[0])))
    return [[k, v] for k, v in ordered[:limit]]


def num_summary(values, top_n=12):
    """Summarise a list of numbers: count, distinct count, range and top values."""
    nums = [v for v in values if v is not None]
    if not nums:
        return {"n": 0}
    counter = Counter(nums)
    return {
        "n": len(nums),
        "distinct": len(counter),
        "min": min(nums),
        "max": max(nums),
        "top": top_pairs(counter, top_n),
    }


def field_summary(values, top_n=12):
    """Summarise mixed scalar/vector/bool field values seen across blocks."""
    bools = Counter()
    nums = []
    vecs = Counter()
    others = Counter()
    for value in values:
        if isinstance(value, bool):
            bools[value] += 1
        elif isinstance(value, (int, float)):
            nums.append(as_num(value))
        elif isinstance(value, dict) and {"x", "y", "z"} <= set(value):
            v = as_vec3(value)
            if v is None:
                others[str(value)] += 1
            else:
                vecs[rvec3(v)] += 1
        elif isinstance(value, (list, tuple)):
            if len(value) == 2:
                a, b = as_num(value[0]), as_num(value[1])
                if a is not None and b is not None:
                    vecs[(rnd(a), rnd(b))] += 1
                else:
                    others[str(value)] += 1
            elif len(value) == 3:
                v = as_vec3(value)
                if v is None:
                    others[str(value)] += 1
                else:
                    vecs[rvec3(v)] += 1
            else:
                others[str(value)] += 1
        else:
            others[str(value)] += 1
    out = {"n": len(values)}
    if nums:
        out["nums"] = num_summary(nums, top_n)
    if bools:
        out["bools"] = top_pairs(bools, 6)
    if vecs:
        out["vecs"] = [[list(k) if isinstance(k, tuple) else k, v] for k, v in top_pairs(vecs, top_n)]
    if others:
        out["others"] = top_pairs(others, 6)
    return out


def ratio_stats(blocks, prefix, tol=0.005):
    """Count height/radius pairs equal to H=2R, and top (type, H, R) triples."""
    sphere = Counter()
    other = Counter()
    pairs = Counter()
    for block in blocks:
        h = as_num(block.get(prefix + "Height"))
        r = as_num(block.get(prefix + "Radius"))
        if h is None or r is None or h <= 0 or r <= 0:
            continue
        kind = str(block.get(prefix + "Type", "?"))
        pairs[(kind, rnd(h), rnd(r))] += 1
        if abs(h - 2.0 * r) <= tol * max(h, 2.0 * r):
            sphere[kind] += 1
        else:
            other[kind] += 1
    return {
        "sphere": top_pairs(sphere),
        "nonsphere": top_pairs(other),
        "pairs": [[list(k), v] for k, v in top_pairs(pairs, 16)],
    }


def head_stats(blocks, prefix, tol=0.01):
    """Summarise head radius/offset and test candidate offset formulas."""
    radii = []
    offsets = []
    hits = Counter()
    examples = defaultdict(Counter)
    for block in blocks:
        hr = as_num(block.get(prefix + "HeadRadius"))
        ho = as_num(block.get(prefix + "HeadOffset"))
        if hr is not None:
            radii.append(hr)
        if ho is not None:
            offsets.append(ho)
        if hr is None or ho is None:
            continue
        h = as_num(block.get(prefix + "Height"))
        r = as_num(block.get(prefix + "Radius"))
        if h is None or r is None:
            continue
        cands = {
            "H/2-R": h / 2.0 - r,
            "H/2-HR": h / 2.0 - hr,
            "H/2-R+HR": h / 2.0 - r + hr,
            "H/2": h / 2.0,
            "H": h,
            "H/2+HR": h / 2.0 + hr,
            "R+HR": r + hr,
            "R-HR": r - hr,
            "-(H/2-HR)": -(h / 2.0 - hr),
            "-(H/2-R+HR)": -(h / 2.0 - r + hr),
            "-(H/2-R)": -(h / 2.0 - r),
            "-H/2": -h / 2.0,
        }
        scale = max(abs(ho), h, r, 1.0)
        for name, val in cands.items():
            if abs(ho - val) <= tol * scale:
                hits[name] += 1
                examples[name][(str(block.get(prefix + "Type", "?")), rnd(h), rnd(r), rnd(hr), rnd(ho))] += 1
    return {
        "head_radius": num_summary(radii),
        "head_offset": num_summary(offsets),
        "offset_candidates": [[name, hits[name]] for name in
                              sorted(hits, key=lambda n: -hits[n])],
        "offset_examples": {name: [[list(k), v] for k, v in top_pairs(examples[name], 4)]
                            for name in sorted(hits, key=lambda n: -hits[n])},
    }


def camera_stats(blocks):
    """Summarise CameraOffset vectors: axis extents and top values."""
    vecs = [rvec3(v) for v in (as_vec3(b.get("CameraOffset")) for b in blocks) if v is not None]
    x = Counter(v[0] for v in vecs)
    y = Counter(v[1] for v in vecs)
    z = Counter(v[2] for v in vecs)
    return {
        "n": len(vecs),
        "x_nonzero": sum(c for k, c in x.items() if k != 0.0),
        "y_nonzero": sum(c for k, c in y.items() if k != 0.0),
        "x_top": top_pairs(x, 6),
        "y_top": top_pairs(y, 6),
        "z_top": top_pairs(z, 16),
        "z_positive": sum(c for k, c in z.items() if k > 0),
        "z_zero": z.get(0.0, 0),
        "z_negative": sum(c for k, c in z.items() if k < 0),
        "triples": [[list(k), v] for k, v in top_pairs(Counter(vecs), 16)],
    }


def q10_stats(docs):
    """Collect Q10 statistics over every Character Profile block."""
    blocks = [b for d in docs for b in d["sections"].get("Character Profile", [])]
    result = {"blocks": len(blocks), "files": len(docs)}
    fields = {}
    for key in Q10_KEYS:
        fields[key] = field_summary([b[key] for b in blocks if key in b])
    result["fields"] = fields
    for prefix in ("MainBB", "ProjBB"):
        result[prefix] = {
            "ratio": ratio_stats(blocks, prefix),
            "head": head_stats(blocks, prefix),
        }
    result["camera"] = camera_stats(blocks)
    return result


def q11_stats(docs):
    """Collect Q11 statistics over Weapon, Character and Melee ability blocks."""
    weapon = [b for d in docs for b in d["sections"].get("Weapon Profile", [])]
    char = [b for d in docs for b in d["sections"].get("Character Profile", [])]
    melee = [b for d in docs for b in d["sections"].get("Melee Ability Profile", [])]
    keys = Counter()
    for block in weapon:
        for key in block:
            keys[key] += 1
    selected = [k for k in keys if Q11_PATTERN.search(k)]
    scalar = {}
    grouped = defaultdict(list)
    for block in weapon:
        for key in selected:
            if key in block:
                group = key
                m = re.match(r"^(PSR|PBS)(\d+)$", key)
                if m:
                    group = m.group(1) + "[i]"
                grouped[group].append(block[key])
    for group, values in grouped.items():
        scalar[group] = field_summary(values, 10)
    result = {
        "weapon_blocks": len(weapon),
        "weapon_keys_matching": [[k, keys[k]] for k in sorted(selected)],
        "weapon_stats": scalar,
        "char_blocks": len(char),
        "char_DamageKnockbackFactor": field_summary(
            [b["DamageKnockbackFactor"] for b in char if "DamageKnockbackFactor" in b], 12),
        "melee_blocks": len(melee),
        "melee_stats": {},
    }
    melee_keys = sorted({k for b in melee for k in b if Q11_PATTERN.search(k)})
    for key in melee_keys:
        result["melee_stats"][key] = field_summary(
            [b[key] for b in melee if key in b], 10)
    result["all_weapon_keys"] = [[k, keys[k]] for k in sorted(keys)]
    return result


def q12_stats(docs):
    """Collect Q12 statistics over the top-level scenario FOV lock keys."""
    n_docs = 0
    combos = Counter()
    flag = Counter()
    mins = Counter()
    maxs = Counter()
    scales = Counter()
    fov_like = defaultdict(Counter)
    low_keys = Counter()
    for doc in docs:
        top = doc.get("top") or {}
        if not isinstance(top, dict):
            continue
        n_docs += 1
        present = [k for k in Q12_KEYS if k in top]
        if not present:
            continue
        lo = top.get("LockedFOVMin")
        hi = top.get("LockedFOVMax")
        flag_val = top.get("LockFOVRange")
        scale_val = top.get("LockedFOVScale", top.get("LockedFOVScalar"))
        flag[repr(flag_val)] += 1
        lo_num = as_num(lo)
        hi_num = as_num(hi)
        lo_key = rnd(lo_num) if lo_num is not None else repr(lo)
        hi_key = rnd(hi_num) if hi_num is not None else repr(hi)
        if lo is not None:
            mins[repr(lo_key)] += 1
        if hi is not None:
            maxs[repr(hi_key)] += 1
        scales[repr(scale_val)] += 1
        pair = (repr(flag_val), lo_key, hi_key, repr(scale_val))
        combos[pair] += 1
        for key, value in top.items():
            low_keys[key.lower()] += 1
            if TOP_FOV_PATTERN.search(key):
                fov_like[key][repr(value)] += 1
    low_nums = []
    for combo, cnt in combos.items():
        lo, hi = combo[1], combo[2]
        if isinstance(lo, float) and isinstance(hi, float):
            low_nums.append((lo, hi, cnt))
    relations = Counter()
    for lo, hi, cnt in low_nums:
        if lo > hi:
            relations["min>max"] += cnt
        elif lo == hi:
            relations["min==max"] += cnt
        else:
            relations["min<max"] += cnt
    return {
        "docs": n_docs,
        "LockFOVRange": top_pairs(flag, 8),
        "LockedFOVMin": top_pairs(mins, 16),
        "LockedFOVMax": top_pairs(maxs, 16),
        "LockedFOVScale": top_pairs(scales, 8),
        "combinations": [[list(map(str, k)), v] for k, v in top_pairs(combos, 20)],
        "minmax_relation": top_pairs(relations, 4),
        "fov_like_top_keys": {k: top_pairs(v, 8) for k, v in sorted(fov_like.items())},
        "top_key_count": len(low_keys),
    }


def fmt_summ(name, summ, indent="  "):
    """Format one field summary as a short text line or block."""
    if not summ or not summ.get("n"):
        return f"{indent}{name}: (none)"
    lines = [f"{indent}{name}: n={summ['n']}"]
    if "distinct" in summ:
        lines.append(f"{indent}  distinct={summ['distinct']} min={summ['min']} max={summ['max']}")
        lines.append(f"{indent}  top={summ['top']}")
    if "nums" in summ:
        ns = summ["nums"]
        lines.append(f"{indent}  nums: n={ns['n']} distinct={ns['distinct']} min={ns['min']} max={ns['max']} top={ns['top']}")
    if "bools" in summ:
        lines.append(f"{indent}  bools={summ['bools']}")
    if "vecs" in summ:
        lines.append(f"{indent}  vecs={summ['vecs']}")
    if "others" in summ:
        lines.append(f"{indent}  others={summ['others']}")
    return "\n".join(lines)


def format_report(result, only):
    """Render the selected statistics sections as a text report."""
    out = []
    if "q10" in only:
        q = result["q10"]
        out.append(f"== Q10: Character Profile units ({q['blocks']} blocks in {q['files']} files)")
        for key in Q10_KEYS:
            out.append(fmt_summ(key, q["fields"].get(key)))
        for prefix in ("MainBB", "ProjBB"):
            r = q[prefix]["ratio"]
            out.append(f"{prefix} ratio (H=2R within 0.5%): sphere={r['sphere']} nonsphere={r['nonsphere']}")
            out.append(f"{prefix} top (type,H,R): {r['pairs']}")
            h = q[prefix]["head"]
            out.append(fmt_summ(prefix + "HeadRadius", h["head_radius"]))
            out.append(fmt_summ(prefix + "HeadOffset", h["head_offset"]))
            out.append(f"{prefix} offset formula matches: {h['offset_candidates']}")
            out.append(f"{prefix} offset examples: {h['offset_examples']}")
        c = q["camera"]
        out.append(f"CameraOffset: n={c['n']} x_nonzero={c['x_nonzero']} y_nonzero={c['y_nonzero']} "
                   f"z>0={c['z_positive']} z=0={c['z_zero']} z<0={c['z_negative']}")
        out.append(f"  x_top={c['x_top']}")
        out.append(f"  y_top={c['y_top']}")
        out.append(f"  z_top={c['z_top']}")
        out.append(f"  triples={c['triples'][:10]}")
    if "q11" in only:
        q = result["q11"]
        out.append(f"== Q11: spread/recoil/knockback ({q['weapon_blocks']} Weapon Profile blocks)")
        out.append(f"weapon keys matching: {q['weapon_keys_matching']}")
        for key in sorted(q["weapon_stats"]):
            out.append(fmt_summ(key, q["weapon_stats"][key]))
        out.append(f"Character Profile ({q['char_blocks']} blocks):")
        out.append(fmt_summ("DamageKnockbackFactor", q["char_DamageKnockbackFactor"]))
        out.append(f"Melee Ability Profile ({q['melee_blocks']} blocks):")
        for key in sorted(q["melee_stats"]):
            out.append(fmt_summ(key, q["melee_stats"][key]))
    if "q12" in only:
        q = result["q12"]
        out.append(f"== Q12: FOV lock keys ({q['docs']} docs)")
        out.append(f"LockFOVRange: {q['LockFOVRange']}")
        out.append(f"LockedFOVMin: {q['LockedFOVMin']}")
        out.append(f"LockedFOVMax: {q['LockedFOVMax']}")
        out.append(f"LockedFOVScale: {q['LockedFOVScale']}")
        out.append(f"min/max relation: {q['minmax_relation']}")
        out.append("combinations (flag, min, max, scale): count")
        for combo, cnt in q["combinations"]:
            out.append(f"  {combo}: {cnt}")
        out.append(f"top-level keys matching fov/aspect/scale: {q['fov_like_top_keys']}")
    return "\n".join(out)


def main(argv=None):
    """Command-line entry point: parse arguments, collect, print or dump JSON."""
    parser = argparse.ArgumentParser(description="Corpus statistics for open questions Q10-Q12.")
    parser.add_argument("paths", nargs="*", help="scenario files or directories")
    parser.add_argument("--only", default="q10,q11,q12",
                        help="comma list of sections to compute: q10,q11,q12")
    parser.add_argument("--json", dest="json_out", default=None,
                        help="write the raw statistics as JSON to this path (or -)")
    args = parser.parse_args(argv)
    only = [x.strip().lower() for x in args.only.split(",") if x.strip()]
    docs, missing = load_docs(args.paths or C.DEFAULT_PATHS)
    result = {"docs": len(docs), "missing": missing}
    if "q10" in only:
        result["q10"] = q10_stats(docs)
    if "q11" in only:
        result["q11"] = q11_stats(docs)
    if "q12" in only:
        result["q12"] = q12_stats(docs)
    if args.json_out == "-":
        print(json.dumps(result, indent=2, default=str))
    else:
        if args.json_out:
            with open(args.json_out, "w", encoding="utf-8") as fh:
                json.dump(result, fh, indent=2, default=str)
        print(format_report(result, only))
    return 0


if __name__ == "__main__":
    sys.exit(main())
