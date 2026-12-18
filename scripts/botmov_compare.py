#!/usr/bin/env python3
"""Compare KovaaKs dodge profiles with Aimbeast LMP/TDS movement profiles.

Reads the installed + workshop `.sce` corpus through `kov_scen_dump` and the installed +
workshop `.lmp`/`.tds` corpus through `decod_aimbeast_movement`, then reports:
  * corpus statistics for every movement-relevant KovaaKs `[Dodge Profile]` /
    `[Bot Profile]` / `[Character Profile]` key (`--stats`),
  * feature vectors (hold times, spreads, asymmetries, jump/crouch probabilities) and the
    nearest KovaaKs dodge profiles for each installed Aimbeast LMP profile (`--match`),
  * action-distribution summaries for installed TDS profiles (`--tds`).

Read-only; no files are written. Usage:
    python botmov_compare.py [--stats] [--match] [--tds] [--top N]
"""
from __future__ import annotations

import argparse
import json
import math
import os
import sys
from collections import Counter
from typing import Any, Dict, Iterable, List, Optional, Sequence, Tuple

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import decod_aimbeast_movement as aim
import kov_scen_dump as kov

STEAM_APPS = r"C:\Program Files (x86)\Steam\steamapps"
KOVAAKS_DIRS = [
    os.path.join(STEAM_APPS, "common", "FPSAimTrainer", "FPSAimTrainer", "Saved", "SaveGames", "Scenarios"),
    os.path.join(STEAM_APPS, "workshop", "content", "824270"),
]
LMP_DIR = os.path.join(aim.AIMBEAST_TRAINER, "Bots", "LMP")
TDS_DIR = os.path.join(aim.AIMBEAST_TRAINER, "Bots", "TDS")

DODGE_KEYS: Tuple[str, ...] = (
    "ToggleLeftRight", "ToggleForwardBack",
    "MinLRTimeChange", "MaxLRTimeChange", "MinFBTimeChange", "MaxFBTimeChange",
    "LeftStrafeTimeMult", "RightStrafeTimeMult", "ForwardTimeMult", "BackTimeMult",
    "StrafeSwapMinPause", "StrafeSwapMaxPause",
    "TargetStrafeOverride", "TargetStrafeMinDelay", "TargetStrafeMaxDelay",
    "MinProfileChangeTime", "MaxProfileChangeTime",
    "JumpFrequency", "CrouchInAirFrequency", "CrouchOnGroundFrequency",
    "MinJumpTime", "MaxJumpTime", "MinCrouchTime", "MaxCrouchTime",
    "ToggleUpDownMinTime", "ToggleUpDownMaxTime",
    "UpDownSwapPauseMinTime", "UpDownSwapPauseMaxTime",
    "AlterateJumpCrouchInput",
    "BlockedMovementPercent", "BlockedMovementReactionMin", "BlockedMovementReactionMax",
    "WaypointLogic", "WaypointTurnRate",
    "CounterStrafeOnCollision",
    "InitialForwardMovementState", "InitialRightMovementState",
    "InitialLeftRightStrafeResetBehavior", "InitialForwardBackStrafeResetBehavior",
    "DamageReactionChanceToIgnore", "DamageReactionCooldown", "DamageReactionThreshold",
    "MinTimeBeforeShot", "MaxTimeBeforeShot", "IgnoreShotChance",
    "LOSReactType", "LOSReactChanceIgnore", "LOSReactCooldownTime",
)
"""KovaaKs `[Dodge Profile]` keys reported by `--stats` (subset of the 74 keys, movement-relevant)."""

BOT_KEYS: Tuple[str, ...] = (
    "RandomizeDodgeProfiles", "RepeatDodgeProfileEntries", "NoDodging", "StandStillUntilHurt",
    "DodgeProfileMinChangeTime", "DodgeProfileMaxChangeTime",
    "RestartDodgeProfileTimerOnRespawn", "ResetDodgeProfileEntries",
)
"""KovaaKs `[Bot Profile]` keys reported by `--stats`."""

CHAR_KEYS: Tuple[str, ...] = (
    "MaxSpeed", "MaxCrouchSpeed", "Acceleration", "CrouchingAcceleration",
    "Friction", "BrakingFrictionFactor", "JumpVelocityMin", "JumpVelocityMax",
    "Gravity", "AirControl", "CanCrouch", "CanCrouchInAir", "CanJumpFromCrouch", "CanPogoJump",
    "MainBBType", "MainBBHeight", "MainBBRadius", "MainBBHasHead", "MainBBHeadRadius", "MainBBHeadOffset",
)
"""KovaaKs `[Character Profile]` keys reported by `--stats` (movement + hitbox dimensions)."""

FEATURE_WEIGHTS: Dict[str, float] = {
    "lr_hold": 2.0, "fb_hold": 1.0, "lr_spread": 1.0, "fb_spread": 0.3,
    "lr_asym": 0.5, "fb_asym": 0.3, "jump": 2.0, "crouch": 2.0,
}
"""Weights used by `vector_distance`; hold/spread/asymmetry compare in log2 space."""

LOG_FEATURES = frozenset(("lr_hold", "fb_hold", "lr_spread", "fb_spread", "lr_asym", "fb_asym"))
"""Features compared as log2 ratios; the rest are absolute differences."""

FLOOR = 1e-4
"""Smallest value substituted before log2 to keep zero-valued profiles finite."""


def num(d: Dict[str, Any], key: str, default: float) -> float:
    """Return `d[key]` as float, or `default` when missing or non-numeric."""
    v = d.get(key, default)
    if isinstance(v, bool):
        return float(v)
    if isinstance(v, (int, float)):
        return float(v)
    try:
        return float(v)
    except (TypeError, ValueError):
        return default


def scan_sce(paths: Sequence[str]) -> List[str]:
    """Recursively list `.sce` files under `paths`."""
    out: List[str] = []
    for p in paths:
        if os.path.isdir(p):
            for dp, _dn, fns in os.walk(p):
                out.extend(os.path.join(dp, fn) for fn in fns if fn.lower().endswith(".sce"))
        elif os.path.isfile(p):
            out.append(p)
    return sorted(set(out))


def load_kovaaks(paths: Sequence[str]) -> List[Dict[str, Any]]:
    """Load every `.sce` under `paths` into dicts with `file`, `name`, and section maps."""
    docs: List[Dict[str, Any]] = []
    for path in scan_sce(paths):
        try:
            doc = kov.load(path)
        except Exception as exc:
            docs.append({"file": path, "error": str(exc)})
            continue
        top = doc.get("top", {})
        secs = doc.get("sections", {})
        docs.append({
            "file": os.path.basename(path),
            "dir": os.path.dirname(path),
            "name": top.get("Name"),
            "top": top,
            "dodges": secs.get("Dodge Profile") or [],
            "bots": secs.get("Bot Profile") or [],
            "chars": secs.get("Character Profile") or [],
        })
    return docs


def _round_num(v: Any) -> Any:
    """Round floats for compact JSON output, leaving other types unchanged."""
    if isinstance(v, float):
        return round(v, 6)
    return v


def range_row(values: List[Any]) -> Dict[str, Any]:
    """Summarise a list of scalar values: count, distinct, min, max, top four values."""
    nums = [float(v) for v in values if isinstance(v, (int, float)) and not isinstance(v, bool)]
    row: Dict[str, Any] = {"count": len(values), "distinct": len(set(map(str, values)))}
    if nums:
        row["min"] = round(min(nums), 6)
        row["max"] = round(max(nums), 6)
        row["mean"] = round(sum(nums) / len(nums), 6)
    top = Counter(_round_num(v) if isinstance(v, float) else v for v in values).most_common(4)
    row["top"] = [{"value": k, "n": n} for k, n in top]
    return row


def kovaaks_stats(docs: Sequence[Dict[str, Any]], sections: Sequence[Tuple[str, Tuple[str, ...]]]) -> Dict[str, Any]:
    """Compute per-key value statistics over every block of the named KovaaKs sections."""
    out: Dict[str, Any] = {"files": len(docs), "errors": sum(1 for d in docs if "error" in d), "sections": {}}
    for sec, keys in sections:
        buckets: Dict[str, List[Any]] = {k: [] for k in keys}
        blocks = [b for d in docs for b in (d.get(sec) or [])]
        for block in blocks:
            for k in keys:
                if k in block:
                    buckets[k].append(block[k])
        out["sections"][sec] = {"blocks": len(blocks), "keys": {k: range_row(v) for k, v in buckets.items()}}
    return out


def _vector_from_bounds(lr_lo: float, lr_hi: float, fb_lo: float, fb_hi: float,
                        lr_right: float, lr_left: float, fb_fwd: float, fb_back: float,
                        jump: float, crouch: float) -> Dict[str, float]:
    """Build the comparable feature dict from effective hold bounds, asymmetries and probabilities."""
    lr_mean = 0.5 * (lr_lo + lr_hi)
    fb_mean = 0.5 * (fb_lo + fb_hi)
    return {
        "lr_hold": max(lr_mean, FLOOR),
        "fb_hold": max(fb_mean, FLOOR),
        "lr_spread": max(lr_hi, FLOOR) / max(lr_lo, FLOOR),
        "fb_spread": max(fb_hi, FLOOR) / max(fb_lo, FLOOR),
        "lr_asym": max(lr_right, FLOOR) / max(lr_left, FLOOR),
        "fb_asym": max(fb_fwd, FLOOR) / max(fb_back, FLOOR),
        "jump": jump,
        "crouch": crouch,
    }


def kovaaks_vector(d: Dict[str, Any]) -> Dict[str, float]:
    """Derive the comparable feature vector from a KovaaKs `[Dodge Profile]` dict.

    Effective LR bounds fold the per-state multipliers into the base range: a flip samples
    ``rand(MinLR, MaxLR) * (RightStrafeTimeMult | LeftStrafeTimeMult)`` (FUN_1411d6320), so the
    effective range spans ``[MinLR * min(mL, mR), MaxLR * max(mL, mR)]``. FB uses
    ``ForwardTimeMult`` for the new +1 (forward) state and ``BackTimeMult`` for -1 (FUN_1411d8620).
    """
    lr_min, lr_max = num(d, "MinLRTimeChange", 0.5), num(d, "MaxLRTimeChange", 0.5)
    fb_min, fb_max = num(d, "MinFBTimeChange", 0.5), num(d, "MaxFBTimeChange", 0.5)
    ml, mr = num(d, "LeftStrafeTimeMult", 1.0), num(d, "RightStrafeTimeMult", 1.0)
    mf, mb = num(d, "ForwardTimeMult", 1.0), num(d, "BackTimeMult", 1.0)
    lr_mult_lo, lr_mult_hi = min(ml, mr), max(ml, mr)
    fb_mult_lo, fb_mult_hi = min(mf, mb), max(mf, mb)
    return _vector_from_bounds(
        lr_min * lr_mult_lo, lr_max * lr_mult_hi, fb_min * fb_mult_lo, fb_max * fb_mult_hi,
        mr, ml, mf, mb,
        num(d, "JumpFrequency", 0.0), num(d, "CrouchOnGroundFrequency", 0.0),
    )


def lmp_vector(fields: Dict[str, Any]) -> Dict[str, float]:
    """Derive the comparable feature vector from a decoded LMP_C property dict.

    LMP samples each direction's hold uniformly from its own `[DirMinTime, DirMaxTime]` pair
    after a weighted direction draw (AB_M_BOT bytecode 62758-64797 LR, 70317-72030 FB), so the
    effective LR range is ``[min(LeftMin, RightMin), max(LeftMax, RightMax)]``.
    """
    lmin, lmax = num(fields, "LeftMinTime", 0.0), num(fields, "LeftMaxTime", 0.0)
    rmin, rmax = num(fields, "RightMinTime", 0.0), num(fields, "RightMaxTime", 0.0)
    fmin, fmax = num(fields, "ForwardMinTime", 0.0), num(fields, "ForwardMaxTime", 0.0)
    bmin, bmax = num(fields, "BackMinTime", 0.0), num(fields, "BackMaxTime", 0.0)
    return _vector_from_bounds(
        min(lmin, rmin), max(lmax, rmax), min(fmin, bmin), max(fmax, bmax),
        0.5 * (rmin + rmax), 0.5 * (lmin + lmax), 0.5 * (fmin + fmax), 0.5 * (bmin + bmax),
        num(fields, "JumpChance", 0.0), num(fields, "CrouchChance", 0.0),
    )


def vector_distance(a: Dict[str, float], b: Dict[str, float]) -> float:
    """Weighted squared distance between two feature vectors (log2 for ratio features)."""
    total = 0.0
    for key, w in FEATURE_WEIGHTS.items():
        if key in LOG_FEATURES:
            delta = math.log2(max(a[key], FLOOR)) - math.log2(max(b[key], FLOOR))
        else:
            delta = a[key] - b[key]
        total += w * delta * delta
    return total


def nearest_kovaaks(target: Dict[str, float], pool: Sequence[Tuple[str, Dict[str, float]]], top: int) -> List[Tuple[float, str]]:
    """Return the `top` pool entries closest to `target`, sorted by distance ascending."""
    scored = [(vector_distance(target, vec), name) for name, vec in pool]
    scored.sort(key=lambda t: t[0])
    return scored[:top]


def load_lmp(paths: Sequence[str]) -> List[Dict[str, Any]]:
    """Decode all `.lmp` files under `paths` into `{name, path, fields}` dicts."""
    out: List[Dict[str, Any]] = []
    for p in aim.find_movement_files(paths):
        if not p.lower().endswith(".lmp"):
            continue
        doc = aim.decode_file(p)
        out.append({"name": os.path.splitext(os.path.basename(p))[0], "path": p, "fields": doc["profile"]["fields"]})
    return out


def tds_summary(doc: Dict[str, Any]) -> Dict[str, Any]:
    """Summarise a decoded TDS_C file: scalars, populated tracks and Idle action timing stats."""
    prof = doc["profile"]
    times = prof["times"].get("Idle", [])
    acts = prof["actions"].get("Idle", [])
    holds: List[float] = []
    for i in range(1, min(len(times), len(acts))):
        if acts[i] != acts[i - 1]:
            holds.append(times[i] - times[i - 1])
    counts = Counter(acts)
    total = sum(counts.values()) or 1
    return {
        "name": os.path.splitext(os.path.basename(doc["path"]))[0],
        "scalars": prof["scalars"],
        "idle_entries": len(acts),
        "idle_span_s": round(times[-1], 4) if times else 0.0,
        "mean_hold_s": round(sum(holds) / len(holds), 4) if holds else 0.0,
        "median_hold_s": round(sorted(holds)[len(holds) // 2], 4) if holds else 0.0,
        "action_share": {k: round(v / total, 4) for k, v in counts.most_common()},
        "populated_tracks": [t for t in aim.TDS_TRACKS if prof["times"].get(t) or prof["actions"].get(t)],
    }


def main(argv: Optional[Sequence[str]] = None) -> int:
    """CLI entry point for KovaaKs vs Aimbeast movement comparison."""
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--stats", action="store_true", help="emit KovaaKs movement-key corpus stats as JSON")
    ap.add_argument("--match", action="store_true", help="match installed LMP profiles to KovaaKs dodge profiles")
    ap.add_argument("--tds", action="store_true", help="summarise installed TDS profiles as JSON")
    ap.add_argument("--all", action="store_true", help="run --stats, --match and --tds")
    ap.add_argument("--top", type=int, default=5, help="nearest matches per LMP profile")
    ap.add_argument("--kovaaks", nargs="*", default=KOVAAKS_DIRS, help="KovaaKs scenario dirs/files")
    ap.add_argument("--lmp-dir", default=LMP_DIR, help="installed LMP directory")
    ap.add_argument("--tds-dir", default=TDS_DIR, help="installed TDS directory")
    args = ap.parse_args(argv)
    run_all = args.all or not (args.stats or args.match or args.tds)
    if run_all or args.stats:
        docs = load_kovaaks(args.kovaaks)
        stats = kovaaks_stats(docs, [("dodges", DODGE_KEYS), ("bots", BOT_KEYS), ("chars", CHAR_KEYS)])
        print(json.dumps(stats))
        print(f"SCE files loaded: {len(docs)}", file=sys.stderr)
    if run_all or args.match:
        docs = load_kovaaks(args.kovaaks)
        pool = [
            (f"{b.get('Name')} [{d['file']}]", kovaaks_vector(b))
            for d in docs if "error" not in d for b in d.get("dodges", [])
        ]
        for lmp in sorted(load_lmp([args.lmp_dir]), key=lambda x: x["name"]):
            vec = lmp_vector(lmp["fields"])
            hits = nearest_kovaaks(vec, pool, args.top)
            print(f"== {lmp['name']}  vec={ {k: round(v, 4) for k, v in vec.items()} }")
            for dist, name in hits:
                print(f"   d2={dist:8.4f}  {name}")
    if run_all or args.tds:
        out = []
        for p in aim.find_movement_files([args.tds_dir]):
            if p.lower().endswith(".tds"):
                out.append(tds_summary(aim.decode_file(p)))
        print(json.dumps(out))
    return 0


if __name__ == "__main__":
    sys.exit(main())
