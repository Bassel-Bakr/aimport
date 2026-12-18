"""Corpus and map statistics backing the open Aimbeast questions (Q3-Q8).

Reads the installed Aimbeast trainer and workshop files through
check_aimbeast_sgo (SGO parsing) and porting_map_scale (map parsing).
Q3: P_Spawn locations vs floor block top surfaces, and AI_Spawn ground
distances. Q4: bot spawn-flag cross-tab and default capsule geometry.
Q5: movement-profile swap/cycle corpus counts. Q6: KeepDistance settings.
Q7: capsule/head defaults and derived world-space numbers. Q8: Fly System
distribution and Jetpack field values. Optional --json writes the report.
"""

from __future__ import annotations

import argparse
import json
import os
import sys
from collections import Counter
from dataclasses import dataclass
from typing import Any, Iterable, Optional, Sequence

#: Directory holding this script and its sibling check modules.
SCRIPT_DIR = os.path.dirname(os.path.abspath(__file__))
if SCRIPT_DIR not in sys.path:
    sys.path.insert(0, SCRIPT_DIR)

import check_aimbeast_sgo as sgo
import porting_map_scale as pms

#: AB_C_Trainer CollisionCylinder CDO CapsuleHalfHeight in cm (AB_C_Trainer.json).
PLAYER_CAPSULE_HALF_HEIGHT_CM = 85.0
#: AB_C_Trainer CollisionCylinder CDO CapsuleRadius in cm (AB_C_Trainer.json).
PLAYER_CAPSULE_RADIUS_CM = 26.0
#: BLOCK_BOUNDS_CM classes that are spawn markers, never floor geometry.
SPAWN_MARKER_CLASSES = frozenset({"P_Spawn", "AI_Spawn", "AI_Spawn_BotPreview"})
#: XY tolerance in cm for a spawn counting as standing over a block top.
XY_TOLERANCE_CM = 0.5
#: How far above the spawn Z a block top may be and still count as its floor.
TOP_TOLERANCE_CM = 1.0
#: Expected tick-order of (KeepSpawnHeightFromGround?, SpawnInAir?) pairs.
SPAWN_FLAG_COMBOS = ((True, False), (True, True), (False, False), (False, True))
#: BotType string that gets the CAPSULE hitbox branch in LoadBotModel.
CAPSULE_BOT_TYPE = "CAPSULE"
#: base sphere radius of the c_head static mesh in mesh units (ExtendedBounds SphereRadius 50).
HEAD_MESH_RADIUS_CM = 50.0
#: Local Z of the c_head sphere centre inside the c_head mesh (ExtendedBounds.Origin.Z).
HEAD_MESH_CENTER_LOCAL_Z_CM = 50.0
#: LoadBotModel scale factor applied to capsule/head radii (0.35 multiply constant).
RADIUS_SCALE_FACTOR = 0.35
#: LoadBotModel scale factor applied to capsule height (0.5 multiply constant).
HEIGHT_SCALE_FACTOR = 0.5
#: c_middle_c mesh half extent in Z (mesh BoxExtent.Z = 100, centred at 0).
MIDDLE_MESH_HALF_Z_CM = 100.0
#: c_top mesh socket HeadPoint local Z in cm (c_top mesh top).
TOP_HEAD_SOCKET_LOCAL_Z_CM = 100.0
#: c_middle_c mesh socket HighBody local Z in cm.
MIDDLE_HIGH_SOCKET_LOCAL_Z_CM = 100.0
#: Fly System string that selects the jetpack routines.
JETPACK_FLY_SYSTEM = "Jetpack"
#: Bootstrapping default of Fly System in the AB_M_BOT CDO.
DEFAULT_FLY_SYSTEM = "V1"
#: Bot schema fields reported for every Jetpack bot.
JETPACK_REPORT_FIELDS = (
    "BotType",
    "GravityScale",
    "LimitTerminalVelocity?",
    "TerminalVelocity",
    "TerminalVelocityDrag",
    "JetpackRandomizeActivationInterval",
    "JetpackActivationIntervalMin",
    "JetpackActivationIntervalMax",
    "JetpackActivationChance",
    "JetpackRandomizeForce",
    "JetpackForceMin",
    "JetpackForceMax",
    "JetpackTimeToFullForce",
    "JetpackForceDurationMin",
    "JetpackForceDurationMax",
    "JetpackDeactivationChance",
    "JetpackMinCeilingClearance",
    "JetpackFallingBrakingSpeedSpin",
    "JetpackForceActivateWhenGrounded",
    "JetpackMaxSpeed",
    "JetpackMinFloorClearance",
    "JetpackJumpBeforeActivation",
    "JetpackActivationDelayAfterJumpMin",
    "JetpackActivationDelayAfterJumpMax",
    "JetpackAllowJumpInAir",
    "JetpackOverrideAirControl",
    "JetpackAirControl",
    "FlySpeedScaledAccelerationDeceleration",
    "EnableJoinDirectionsBelowCooldown",
)
#: Bot schema fields with per-slot MovementProfileNN variants (slots 1..10).
PROFILE_SLOT_FIELDS = (
    ("MovementProfile{:02d}", "S"),
    ("MovementProfileWeight{:02d}", "F"),
    ("MovementProfile{:02d}OverrideSwapTime", "B"),
    ("MovementProfile{:02d}SwapTimeMin", "F"),
    ("MovementProfile{:02d}SwapTimeMax", "F"),
)


@dataclass
class BotFile:
    """One parsed .bot SGO file with its decoded top-level fields."""

    path: str  #: Absolute path of the .bot file.
    origin: str  #: Corpus origin from check_aimbeast_sgo.origin ('game'/'ws'/'other').
    label: str  #: Short unique label '<parent>/<stem>'.
    props: dict[str, Any]  #: Top-level .bot record name -> decoded value.


def _quantile(sorted_values: Sequence[float], q: float) -> float:
    """Return the linear-interpolated quantile q in [0,1] of sorted numbers."""
    if len(sorted_values) == 1:
        return float(sorted_values[0])
    pos = (len(sorted_values) - 1) * q
    lo = int(pos)
    hi = min(lo + 1, len(sorted_values) - 1)
    frac = pos - lo
    return float(sorted_values[lo]) * (1.0 - frac) + float(sorted_values[hi]) * frac


def _summary(values: Iterable[float]) -> Optional[dict[str, Any]]:
    """Return count/min/max/mean/median/quantiles for numeric values or None when empty."""
    data = sorted(float(v) for v in values)
    if not data:
        return None
    return {
        "count": len(data),
        "min": data[0],
        "p10": _quantile(data, 0.10),
        "median": _quantile(data, 0.50),
        "mean": sum(data) / len(data),
        "p90": _quantile(data, 0.90),
        "max": data[-1],
    }


def _round_counts(values: Iterable[float], digits: int = 2, limit: Optional[int] = None) -> dict[str, int]:
    """Count values rounded to fixed decimals; return entries sorted by count then value."""
    counter: Counter[str] = Counter()
    for value in values:
        counter[f"{float(value):.{digits}f}"] += 1
    ordered = sorted(counter.items(), key=lambda kv: (-kv[1], kv[0]))
    if limit is not None:
        ordered = ordered[:limit]
    return {k: v for k, v in ordered}


def _bool_counts(values: Iterable[bool]) -> dict[str, int]:
    """Count booleans as {'true': n, 'false': n} including zero entries."""
    out = {"true": 0, "false": 0}
    for value in values:
        out["true" if bool(value) else "false"] += 1
    return out


def _jsonable(obj: Any) -> Any:
    """Recursively convert report values (Counters, tuples, non-str keys) to JSON types."""
    if isinstance(obj, Counter):
        return {str(k): int(v) for k, v in obj.items()}
    if isinstance(obj, dict):
        return {str(k): _jsonable(v) for k, v in obj.items()}
    if isinstance(obj, (list, tuple)):
        return [_jsonable(v) for v in obj]
    if isinstance(obj, float):
        return round(obj, 6)
    return obj


def _combo_key(keep: bool, spawn_in_air: bool) -> str:
    """Return the canonical label of a (KeepSpawnHeightFromGround?, SpawnInAir?) pair."""
    return f"keep={'true' if keep else 'false'},spawn_in_air={'true' if spawn_in_air else 'false'}"


def _bot_label(path: str) -> str:
    """Return '<parent dir>/<stem>' used to identify a file in report lists."""
    parent = os.path.basename(os.path.dirname(path))
    stem = os.path.splitext(os.path.basename(path))[0]
    return f"{parent}/{stem}"


def _map_label(path: str) -> str:
    """Return '<parent dir>/<file name>' used to identify a map in report lists."""
    return f"{os.path.basename(os.path.dirname(path))}/{os.path.basename(path)}"


def _field(bot: BotFile, name: str, default: Any = None) -> Any:
    """Return one decoded .bot field value or default when the record is absent."""
    return bot.props.get(name, default)


def collect_bot_files(paths: Sequence[str]) -> tuple[list[str], list[str]]:
    """Return sorted .bot file paths under paths plus any missing input paths."""
    files, missing = sgo.collect_files(paths)
    return [f for f in files if f.lower().endswith(".bot")], missing


def load_bot_files(paths: Sequence[str]) -> tuple[list[BotFile], list[dict[str, str]]]:
    """Parse every .bot file under paths; return (bots, parse failures)."""
    files, _missing = collect_bot_files(paths)
    bots: list[BotFile] = []
    failures: list[dict[str, str]] = []
    for path in files:
        try:
            with open(path, "rb") as handle:
                parsed = sgo.parse_file(handle.read(), ".bot")
            props = {record.name: record.value for record in parsed.records}
            bots.append(BotFile(path=path, origin=sgo.origin(path), label=_bot_label(path), props=props))
        except Exception as exc:
            failures.append({"path": path, "error": f"{type(exc).__name__}: {exc}"})
    return bots, failures


def _floor_boxes(aim_map: pms.AimMap) -> list[tuple[str, float, float, float, float, float, float]]:
    """Return (class, minx, miny, minz, maxx, maxy, maxz) world AABBs of solid map blocks."""
    boxes: list[tuple[str, float, float, float, float, float, float]] = []
    for cls, tf in list(aim_map.objects) + list(aim_map.invisible):
        if cls in SPAWN_MARKER_CLASSES:
            continue
        local = pms.BLOCK_BOUNDS_CM.get(cls)
        if local is None:
            continue
        bb = pms.transform_local_bounds(local, tf)
        boxes.append((cls, bb[0], bb[1], bb[2], bb[3], bb[4], bb[5]))
    return boxes


def _find_floor(
    boxes: Sequence[tuple[str, float, float, float, float, float, float]],
    x: float,
    y: float,
    z: float,
) -> Optional[tuple[float, str]]:
    """Return (top_z, class) of the highest block top at or below z covering (x, y), else None."""
    best: Optional[tuple[float, str]] = None
    for cls, minx, miny, _minz, maxx, maxy, maxz in boxes:
        if not (minx - XY_TOLERANCE_CM <= x <= maxx + XY_TOLERANCE_CM):
            continue
        if not (miny - XY_TOLERANCE_CM <= y <= maxy + XY_TOLERANCE_CM):
            continue
        if maxz > z + TOP_TOLERANCE_CM:
            continue
        if best is None or maxz > best[0]:
            best = (maxz, cls)
    return best


def _no_floor_reason(
    boxes: Sequence[tuple[str, float, float, float, float, float, float]],
    x: float,
    y: float,
    z: float,
) -> str:
    """Classify why no floor block was found under a spawn point at (x, y, z)."""
    covered_any = False
    min_top_above: Optional[float] = None
    for _cls, minx, miny, _minz, maxx, maxy, maxz in boxes:
        if minx - XY_TOLERANCE_CM <= x <= maxx + XY_TOLERANCE_CM and miny - XY_TOLERANCE_CM <= y <= maxy + XY_TOLERANCE_CM:
            covered_any = True
            if min_top_above is None or maxz < min_top_above:
                min_top_above = maxz
    if not covered_any:
        return "no_block_xy_footprint"
    if min_top_above is not None and min_top_above > z + TOP_TOLERANCE_CM:
        return "only_blocks_starting_above_spawn"
    return "other"


def analyze_maps(map_files: Sequence[str]) -> dict[str, Any]:
    """Compute Q3 map statistics: P_Spawn offsets to floor tops and AI_Spawn ground distances."""
    p_rows: list[dict[str, Any]] = []
    p_no_floor: list[dict[str, Any]] = []
    p_counts: Counter[int] = Counter()
    p_deltas: list[float] = []
    p_outliers: list[dict[str, Any]] = []
    a_deltas: list[float] = []
    a_no_floor: list[dict[str, Any]] = []
    a_no_floor_reasons: Counter[str] = Counter()
    a_no_floor_total = 0
    a_outliers_sample: list[dict[str, Any]] = []
    a_outlier_counts: Counter[str] = Counter()
    a_floor_classes: Counter[str] = Counter()
    object_classes: Counter[str] = Counter()
    invisible_classes: Counter[str] = Counter()
    unknown_classes: Counter[str] = Counter()
    a_total = 0
    failed: list[dict[str, str]] = []
    origins: Counter[str] = Counter()
    for path in map_files:
        try:
            aim_map = pms.parse_aimbeast_map(path)
        except Exception as exc:
            failed.append({"path": path, "error": f"{type(exc).__name__}: {exc}"})
            continue
        label = _map_label(path)
        origins[sgo.origin(path)] += 1
        for cls, _tf in aim_map.objects:
            object_classes[cls] += 1
            if cls not in pms.BLOCK_BOUNDS_CM and cls not in SPAWN_MARKER_CLASSES:
                unknown_classes[cls] += 1
        for cls, _tf in aim_map.invisible:
            invisible_classes[cls] += 1
            if cls not in pms.BLOCK_BOUNDS_CM and cls not in SPAWN_MARKER_CLASSES:
                unknown_classes[cls] += 1
        boxes = _floor_boxes(aim_map)
        p_counts[len(aim_map.player_spawns)] += 1
        for _cls, tf in aim_map.player_spawns:
            x, y, z = tf.loc
            hit = _find_floor(boxes, x, y, z)
            if hit is None:
                entry = {"map": label, "origin": sgo.origin(path), "z": z, "reason": _no_floor_reason(boxes, x, y, z)}
                p_no_floor.append(entry)
                p_rows.append({**entry, "floor_top": None, "delta": None, "feet_delta": None, "floor_class": None})
                continue
            top, fcls = hit
            delta = z - top
            p_deltas.append(delta)
            row = {
                "map": label,
                "origin": sgo.origin(path),
                "z": z,
                "floor_top": top,
                "delta": delta,
                "feet_delta": delta - PLAYER_CAPSULE_HALF_HEIGHT_CM,
                "floor_class": fcls,
            }
            p_rows.append(row)
            if abs(delta - PLAYER_CAPSULE_HALF_HEIGHT_CM) > 5.0:
                p_outliers.append(row)
        for _cls, tf in aim_map.ai_spawns:
            a_total += 1
            x, y, z = tf.loc
            hit = _find_floor(boxes, x, y, z)
            if hit is None:
                a_no_floor_total += 1
                reason = _no_floor_reason(boxes, x, y, z)
                a_no_floor_reasons[reason] += 1
                if len(a_no_floor) < 20:
                    a_no_floor.append({"map": label, "z": z, "reason": reason})
                continue
            top, fcls = hit
            delta = z - top
            a_deltas.append(delta)
            a_floor_classes[fcls] += 1
            if abs(delta) > 5.0:
                bucket = f"{delta:.1f}"
                a_outlier_counts[bucket] += 1
                if len(a_outliers_sample) < 20:
                    a_outliers_sample.append({"map": label, "z": z, "floor_top": top, "delta": delta, "floor_class": fcls})
    half = PLAYER_CAPSULE_HALF_HEIGHT_CM
    feet_deltas = [d - half for d in p_deltas]
    return {
        "maps_total": len(map_files),
        "maps_parsed": len(map_files) - len(failed),
        "origins": dict(sorted(origins.items())),
        "failed": failed,
        "object_classes": _top_counter(object_classes, 30),
        "invisible_classes": _top_counter(invisible_classes, 10),
        "unknown_classes": _top_counter(unknown_classes, 20),
        "p_spawn_count_per_map": {str(k): v for k, v in sorted(p_counts.items())},
        "p_total": len(p_rows),
        "p_with_floor": len(p_deltas),
        "p_no_floor_count": len(p_no_floor),
        "p_no_floor": p_no_floor,
        "p_delta_summary": _summary(p_deltas),
        "p_delta_counts": _round_counts(p_deltas, 1, 30),
        "p_feet_delta_summary": _summary(feet_deltas),
        "p_feet_delta_counts": _round_counts(feet_deltas, 1, 30),
        "p_delta_matches_half_height_within_1cm": sum(1 for d in p_deltas if abs(d - half) <= 1.0),
        "p_feet_on_floor_within_1cm": sum(1 for d in feet_deltas if abs(d) <= 1.0),
        "p_feet_above_floor_over_1cm": sum(1 for d in feet_deltas if d > 1.0),
        "p_feet_below_floor_over_1cm": sum(1 for d in feet_deltas if d < -1.0),
        "p_outliers_more_than_5cm_from_half_height": p_outliers,
        "p_rows": p_rows,
        "a_total": a_total,
        "a_with_floor": len(a_deltas),
        "a_no_floor_total": a_no_floor_total,
        "a_no_floor_reasons": _top_counter(a_no_floor_reasons, 10),
        "a_no_floor_sample": a_no_floor,
        "a_delta_summary": _summary(a_deltas),
        "a_delta_counts": _round_counts(a_deltas, 1, 30),
        "a_abs_delta_le_1cm": sum(1 for d in a_deltas if abs(d) <= 1.0),
        "a_abs_delta_le_5cm": sum(1 for d in a_deltas if abs(d) <= 5.0),
        "a_negative_delta_count": sum(1 for d in a_deltas if d < -TOP_TOLERANCE_CM),
        "a_outlier_counts_over_5cm": _top_counter(a_outlier_counts, 20),
        "a_outliers_sample": a_outliers_sample,
        "a_floor_classes": _top_counter(a_floor_classes, 20),
    }


def _top_counter(counter: Counter, limit: int) -> dict[str, int]:
    """Return the most common string-keyed counter entries sorted by (-count, key)."""
    ordered = sorted(((str(k), int(v)) for k, v in counter.items()), key=lambda kv: (-kv[1], kv[0]))
    return {k: v for k, v in ordered[:limit]}


def analyze_spawn_flags(bots: Sequence[BotFile]) -> dict[str, Any]:
    """Compute Q4 bot spawn-flag cross-tabs, per-combo fields and default offsets."""
    keys = [_combo_key(k, a) for k, a in SPAWN_FLAG_COMBOS]
    cap_height_min: dict[str, list[float]] = {k: [] for k in keys}
    cap_height_max: dict[str, list[float]] = {k: [] for k in keys}
    cap_radius_min: dict[str, list[float]] = {k: [] for k in keys}
    hfg_min: dict[str, list[float]] = {k: [] for k in keys}
    hfg_max: dict[str, list[float]] = {k: [] for k in keys}
    random_hfg: dict[str, list[bool]] = {k: [] for k in keys}
    bot_types: dict[str, Counter] = {k: Counter() for k in keys}
    keep_true: list[dict[str, Any]] = []
    gravity: Counter[str] = Counter()
    combo_counts: Counter[str] = Counter()
    for bot in bots:
        keep = bool(_field(bot, "KeepSpawnHeightFromGround?", False))
        air = bool(_field(bot, "SpawnInAir?", False))
        key = _combo_key(keep, air)
        combo_counts[key] += 1
        cap_height_min[key].append(float(_field(bot, "CapsuleHeightMin", 0.0)))
        cap_height_max[key].append(float(_field(bot, "CapsuleHeightMax", 0.0)))
        cap_radius_min[key].append(float(_field(bot, "CapsuleRadiusMin", 0.0)))
        hfg_min[key].append(float(_field(bot, "HeightFromGroundMin", 0.0)))
        hfg_max[key].append(float(_field(bot, "HeightFromGroundMax", 0.0)))
        random_hfg[key].append(bool(_field(bot, "RandomHeightFromGround?", False)))
        bot_types[key][str(_field(bot, "BotType", ""))] += 1
        gravity[f"{float(_field(bot, 'GravityScale', 0.0)):.2f}"] += 1
        if keep:
            keep_true.append(
                {
                    "bot": bot.label,
                    "origin": bot.origin,
                    "bot_type": str(_field(bot, "BotType", "")),
                    "spawn_in_air": air,
                    "capsule_height_min": float(_field(bot, "CapsuleHeightMin", 0.0)),
                    "random_height": bool(_field(bot, "RandomHeightFromGround?", False)),
                    "height_from_ground_min": float(_field(bot, "HeightFromGroundMin", 0.0)),
                    "height_from_ground_max": float(_field(bot, "HeightFromGroundMax", 0.0)),
                }
            )
    half_default = _head_geometry(1.0, 1.0, 1.0, -25.0)["capsule_half_height_cm"]
    offsets: dict[str, Any] = {}
    for keep, air in SPAWN_FLAG_COMBOS:
        key = _combo_key(keep, air)
        hmin = _field_corpus_height_min(cap_height_min[key])
        if hmin is None:
            hmin = 1.0
        if air and not keep:
            offsets[key] = {
                "actor_location_source": "AI_Spawn actor location (raw transform, scale 1,1,1)",
                "capsule_center_z": "AI_Spawn.Z (no half-height added because SpawnInAir?=true)",
                "default_capsule_center_above_floor_cm": None,
                "default_capsule_center_above_ai_spawn_cm": 0.0,
                "default_feet_above_floor_cm": None,
                "default_feet_relative_to_ai_spawn_cm": -half_default,
                "visual_height_from_ground_source": "RandomHeightFromGround? ? Random(HeightFromGroundMin, HeightFromGroundMax) : HeightFromGroundMin",
            }
            continue
        offsets[key] = {
            "actor_location_source": "AI_Spawn.GroundPoint + CapsuleHeightMin (GroundPoint = down-trace hit on floor)",
            "capsule_center_z": (
                "floorZ + CapsuleHeightMin (no half-height added because SpawnInAir?=true)"
                if air
                else "floorZ + CapsuleHeightMin + CapsuleHalfHeight (AdvancedActorTeleport adds half-height when SpawnInAir?=false)"
            ),
            "default_capsule_center_above_floor_cm": None if hmin is None else hmin + (0.0 if air else half_default),
            "default_capsule_center_above_ai_spawn_cm": None,
            "default_feet_above_floor_cm": None if hmin is None else hmin + (0.0 if air else half_default) - half_default,
            "default_feet_relative_to_ai_spawn_cm": None,
            "visual_height_from_ground_source": "Spawn Point Ground Distance (= AI_Spawn.Z - floor trace hit Z)" if keep else "RandomHeightFromGround? ? Random(HeightFromGroundMin, HeightFromGroundMax) : HeightFromGroundMin",
        }
    per_combo: dict[str, Any] = {}
    for key in keys:
        per_combo[key] = {
            "count": combo_counts.get(key, 0),
            "bot_types": _top_counter(bot_types[key], 10),
            "capsule_height_min_counts": _round_counts(cap_height_min[key], 2, 15),
            "capsule_height_max_counts": _round_counts(cap_height_max[key], 2, 15),
            "capsule_radius_min_counts": _round_counts(cap_radius_min[key], 3, 15),
            "height_from_ground_min_counts": _round_counts(hfg_min[key], 2, 15),
            "height_from_ground_max_counts": _round_counts(hfg_max[key], 2, 15),
            "random_height_from_ground": _bool_counts(random_hfg[key]),
        }
    return {
        "combo_counts": {k: combo_counts.get(k, 0) for k in keys},
        "per_combo": per_combo,
        "keep_true_bots": keep_true,
        "gravity_scale_counts": _top_counter(gravity, 20),
        "default_half_height_cm": half_default,
        "default_offsets": offsets,
    }


def _field_corpus_height_min(values: Sequence[float]) -> Optional[float]:
    """Return the most common CapsuleHeightMin value in a combo (None when empty)."""
    if not values:
        return None
    return float(Counter(f"{v:.4f}" for v in values).most_common(1)[0][0])


def analyze_swap(bots: Sequence[BotFile]) -> dict[str, Any]:
    """Compute Q5 movement-profile swap and cycle corpus statistics."""
    swap_counts: Counter[str] = Counter()
    cycle_counts: Counter[str] = Counter()
    crosstab: Counter[str] = Counter()
    randomize: Counter[str] = Counter()
    profiles_count_all: Counter[str] = Counter()
    profiles_count_swap: Counter[str] = Counter()
    type_counts: Counter[str] = Counter()
    swap_min: list[float] = []
    swap_max: list[float] = []
    finish_dodge: Counter[str] = Counter()
    choose_lr: Counter[str] = Counter()
    choose_fb: Counter[str] = Counter()
    override_slots: Counter[str] = Counter()
    override_bots: list[str] = []
    swap_bots: list[dict[str, Any]] = []
    swap_true_cycle_false: list[str] = []
    weight_values_swap: list[float] = []
    profiles_gt1: Counter[str] = Counter()
    for bot in bots:
        swap = bool(_field(bot, "SwapMovementProfiles?", False))
        cycle = bool(_field(bot, "CycleMovementProfiles?", False))
        count = int(round(float(_field(bot, "MovementProfilesCount", 0.0))))
        rnd = bool(_field(bot, "RandomizeProfileOnSpawn?", False))
        ptype = str(_field(bot, "MovementProfilesType", ""))
        smin = float(_field(bot, "SwapProfileTimeMin", 0.0))
        smax = float(_field(bot, "SwapProfileTimeMax", 0.0))
        swap_counts["true" if swap else "false"] += 1
        cycle_counts["true" if cycle else "false"] += 1
        crosstab[f"swap={'true' if swap else 'false'},cycle={'true' if cycle else 'false'}"] += 1
        randomize["true" if rnd else "false"] += 1
        profiles_count_all[str(count)] += 1
        type_counts[ptype] += 1
        profiles_gt1[f"count_gt_1={'true' if count > 1 else 'false'}"] += 1
        slotted: dict[str, Any] = {
            "bot": bot.label,
            "origin": bot.origin,
            "cycle": cycle,
            "randomize_on_spawn": rnd,
            "profiles_count": count,
            "profiles_type": ptype,
            "swap_time_min": smin,
            "swap_time_max": smax,
            "override_slots": [],
        }
        for slot in range(1, 11):
            fields = {}
            for pattern, _kind in PROFILE_SLOT_FIELDS:
                name = pattern.format(slot)
                fields[name] = _field(bot, name)
            slotted.setdefault("slot_values", []).append(
                {
                    "slot": slot,
                    "profile": fields.get(f"MovementProfile{slot:02d}"),
                    "weight": fields.get(f"MovementProfileWeight{slot:02d}"),
                    "override_swap_time": fields.get(f"MovementProfile{slot:02d}OverrideSwapTime"),
                    "swap_time_min": fields.get(f"MovementProfile{slot:02d}SwapTimeMin"),
                    "swap_time_max": fields.get(f"MovementProfile{slot:02d}SwapTimeMax"),
                }
            )
            if fields.get(f"MovementProfile{slot:02d}OverrideSwapTime"):
                slotted["override_slots"].append(slot)
                override_slots[str(slot)] += 1
        if slotted["override_slots"]:
            override_bots.append(bot.label)
        if swap:
            profiles_count_swap[str(count)] += 1
            swap_min.append(smin)
            swap_max.append(smax)
            finish_dodge["true" if _field(bot, "FinishDodgeBeforeSwap?", False) else "false"] += 1
            choose_lr["true" if _field(bot, "ChooseOppositeDirectionOnSwapLR?", False) else "false"] += 1
            choose_fb["true" if _field(bot, "ChooseOppositeDirectionOnSwapFB?", False) else "false"] += 1
            for slot in range(1, 11):
                if slot <= count:
                    weight_values_swap.append(float(_field(bot, f"MovementProfileWeight{slot:02d}", 0.0)))
            swap_bots.append(slotted)
            if not cycle:
                swap_true_cycle_false.append(bot.label)
    return {
        "swap_counts": dict(swap_counts),
        "cycle_counts": dict(cycle_counts),
        "crosstab": dict(crosstab),
        "swap_true_cycle_false_count": len(swap_true_cycle_false),
        "swap_true_cycle_false_bots": swap_true_cycle_false,
        "randomize_profile_on_spawn": dict(randomize),
        "profiles_count_all": _top_counter(profiles_count_all, 15),
        "profiles_count_swap_true": _top_counter(profiles_count_swap, 15),
        "profiles_count_gt_1": dict(profiles_gt1),
        "profiles_type_all": _top_counter(type_counts, 10),
        "swap_profile_time_min_counts": _round_counts(swap_min, 2, 20),
        "swap_profile_time_max_counts": _round_counts(swap_max, 2, 20),
        "swap_profile_time_min_summary": _summary(swap_min),
        "swap_profile_time_max_summary": _summary(swap_max),
        "finish_dodge_before_swap_swap_true": dict(finish_dodge),
        "choose_opposite_lr_swap_true": dict(choose_lr),
        "choose_opposite_fb_swap_true": dict(choose_fb),
        "override_slot_counts": _top_counter(override_slots, 10),
        "override_bots": override_bots,
        "weights_of_active_slots_swap_true": _round_counts(weight_values_swap, 3, 20),
        "swap_true_bots": swap_bots,
    }


def analyze_keep_distance(bots: Sequence[BotFile]) -> dict[str, Any]:
    """Compute Q6 KeepDistanceFromPlayer?, band values and profile cross-tabs."""
    keep_counts: Counter[str] = Counter()
    min_vals: list[float] = []
    max_vals: list[float] = []
    min_counts: Counter[str] = Counter()
    max_counts: Counter[str] = Counter()
    type_keep: Counter[str] = Counter()
    keep_bots: list[dict[str, Any]] = []
    all_min: list[float] = []
    all_max: list[float] = []
    for bot in bots:
        keep = bool(_field(bot, "KeepDistanceFromPlayer?", False))
        dmin = float(_field(bot, "DistanceFromPlayerMin", 0.0))
        dmax = float(_field(bot, "DistanceFromPlayerMax", 0.0))
        ptype = str(_field(bot, "MovementProfilesType", ""))
        count = int(round(float(_field(bot, "MovementProfilesCount", 0.0))))
        keep_counts["true" if keep else "false"] += 1
        all_min.append(dmin)
        all_max.append(dmax)
        type_keep[f"type={ptype},keep={'true' if keep else 'false'}"] += 1
        if keep:
            min_vals.append(dmin)
            max_vals.append(dmax)
            min_counts[f"{dmin:.2f}"] += 1
            max_counts[f"{dmax:.2f}"] += 1
            keep_bots.append(
                {
                    "bot": bot.label,
                    "origin": bot.origin,
                    "distance_min": dmin,
                    "distance_max": dmax,
                    "profiles_type": ptype,
                    "profiles_count": count,
                    "bot_type": str(_field(bot, "BotType", "")),
                }
            )
    return {
        "keep_counts": dict(keep_counts),
        "keep_true_bots": keep_bots,
        "distance_min_counts_keep_true": _top_counter(min_counts, 20),
        "distance_max_counts_keep_true": _top_counter(max_counts, 20),
        "distance_min_summary_keep_true": _summary(min_vals),
        "distance_max_summary_keep_true": _summary(max_vals),
        "distance_min_summary_all": _summary(all_min),
        "distance_max_summary_all": _summary(all_max),
        "type_x_keep": _top_counter(type_keep, 12),
    }


def _head_geometry(
    radius: float,
    height: float,
    head_radius: float,
    head_offset: float,
    size_mult: float = 1.0,
    height_from_ground: float = 0.0,
) -> dict[str, float]:
    """Return derived capsule and c_head geometry in cm for the LoadBotModel formulas."""
    w = size_mult
    capsule_radius = RADIUS_SCALE_FACTOR * radius * w * MIDDLE_MESH_HALF_Z_CM
    capsule_half_height = (HEIGHT_SCALE_FACTOR * height + RADIUS_SCALE_FACTOR * radius) * w * MIDDLE_MESH_HALF_Z_CM
    world_head_radius = HEAD_MESH_RADIUS_CM * RADIUS_SCALE_FACTOR * head_radius * w
    top_origin_z = (
        HEIGHT_SCALE_FACTOR * height * w * MIDDLE_MESH_HALF_Z_CM
        + RADIUS_SCALE_FACTOR * radius * w * TOP_HEAD_SOCKET_LOCAL_Z_CM
    )
    head_origin_z = height_from_ground + top_origin_z + (RADIUS_SCALE_FACTOR * radius * w) * (head_offset * w)
    head_center_z = head_origin_z + world_head_radius
    return {
        "capsule_radius_cm": capsule_radius,
        "capsule_half_height_cm": capsule_half_height,
        "head_world_radius_cm": world_head_radius,
        "head_component_origin_z_above_actor_cm": head_origin_z,
        "head_center_z_above_actor_cm": head_center_z,
        "head_center_above_feet_cm": head_center_z + capsule_half_height,
        "head_top_z_above_actor_cm": head_center_z + world_head_radius,
        "head_bottom_z_above_actor_cm": head_center_z - world_head_radius,
        "capsule_top_z_above_actor_cm": capsule_half_height,
    }


def analyze_capsule(bots: Sequence[BotFile]) -> dict[str, Any]:
    """Compute Q7 capsule/head defaults and derived geometry for shipped bots."""
    bot_type: Counter[str] = Counter()
    fields: dict[str, Counter[str]] = {
        name: Counter()
        for name in (
            "CapsuleRandomDimensions?",
            "CapsuleHideHead?",
            "CapsuleRadiusMin",
            "CapsuleRadiusMax",
            "CapsuleHeightMin",
            "CapsuleHeightMax",
            "CapsuleHeadRadiusMin",
            "CapsuleHeadRadiusMax",
            "CapsuleHeadVerticalOffset",
        )
    }
    capsule_bots: list[dict[str, Any]] = []
    for bot in bots:
        btype = str(_field(bot, "BotType", ""))
        bot_type[btype] += 1
        for name in ("CapsuleRandomDimensions?", "CapsuleHideHead?"):
            fields[name]["true" if bool(_field(bot, name, False)) else "false"] += 1
        for name in (
            "CapsuleRadiusMin",
            "CapsuleRadiusMax",
            "CapsuleHeightMin",
            "CapsuleHeightMax",
            "CapsuleHeadRadiusMin",
            "CapsuleHeadRadiusMax",
            "CapsuleHeadVerticalOffset",
        ):
            fields[name][f"{float(_field(bot, name, 0.0)):.2f}"] += 1
        if btype == CAPSULE_BOT_TYPE:
            r = float(_field(bot, "CapsuleRadiusMin", 1.0))
            h = float(_field(bot, "CapsuleHeightMin", 1.0))
            hr = float(_field(bot, "CapsuleHeadRadiusMin", 1.0))
            vo = float(_field(bot, "CapsuleHeadVerticalOffset", 0.0))
            geom = _head_geometry(r, h, hr, vo)
            capsule_bots.append(
                {
                    "bot": bot.label,
                    "origin": bot.origin,
                    "capsule_radius_min": r,
                    "capsule_height_min": h,
                    "head_radius_min": hr,
                    "head_vertical_offset": vo,
                    "random_dimensions": bool(_field(bot, "CapsuleRandomDimensions?", False)),
                    "hide_head": bool(_field(bot, "CapsuleHideHead?", False)),
                    **geom,
                }
            )
    defaults = _head_geometry(1.0, 1.0, 1.0, -25.0)
    return {
        "bot_type_counts": _top_counter(bot_type, 10),
        "field_counts": {name: _top_counter(counter, 15) for name, counter in fields.items()},
        "derived_default_r1_h1_hr1_vo-25_w1_hfg0": defaults,
        "capsule_bots_min_defaults": capsule_bots,
        "derived_head_radius_cm_counts": _round_counts([b["head_world_radius_cm"] for b in capsule_bots], 3, 20),
        "derived_capsule_half_height_cm_counts": _round_counts([b["capsule_half_height_cm"] for b in capsule_bots], 3, 20),
        "derived_head_center_above_actor_cm_counts": _round_counts([b["head_center_z_above_actor_cm"] for b in capsule_bots], 2, 20),
    }


def analyze_jetpack(bots: Sequence[BotFile]) -> dict[str, Any]:
    """Compute Q8 Fly System distribution, gravity/terminal settings and Jetpack bot fields."""
    fly_system: Counter[str] = Counter()
    fly_labels: dict[str, list[str]] = {}
    gravity: Counter[str] = Counter()
    limit_tv: Counter[str] = Counter()
    tv: Counter[str] = Counter()
    tvd: Counter[str] = Counter()
    jetpack_bots: list[dict[str, Any]] = []
    for bot in bots:
        fs_raw = _field(bot, "Fly System", None)
        fs_key = "<absent>" if fs_raw is None else str(fs_raw)
        fly_system[fs_key] += 1
        fly_labels.setdefault(fs_key, []).append(bot.label)
        gravity[f"{float(_field(bot, 'GravityScale', 0.0)):.2f}"] += 1
        limit_tv["true" if bool(_field(bot, "LimitTerminalVelocity?", False)) else "false"] += 1
        tv[f"{float(_field(bot, 'TerminalVelocity', 0.0)):.1f}"] += 1
        tvd[f"{float(_field(bot, 'TerminalVelocityDrag', 0.0)):.2f}"] += 1
        if fs_key.strip().upper() == JETPACK_FLY_SYSTEM.upper():
            jetpack_bots.append(
                {
                    "bot": bot.label,
                    "origin": bot.origin,
                    "fly_system_raw": fs_key,
                    "fields": {name: _field(bot, name, None) for name in JETPACK_REPORT_FIELDS},
                }
            )
    return {
        "fly_system_counts": _top_counter(fly_system, 10),
        "fly_system_labels_except_default": {
            k: v for k, v in fly_labels.items() if k != DEFAULT_FLY_SYSTEM
        },
        "gravity_scale_counts": _top_counter(gravity, 20),
        "limit_terminal_velocity": dict(limit_tv),
        "terminal_velocity_counts": _top_counter(tv, 20),
        "terminal_velocity_drag_counts": _top_counter(tvd, 20),
        "jetpack_bot_count": len(jetpack_bots),
        "jetpack_bots": jetpack_bots,
    }


def build_report(paths: Sequence[str], skip_maps: bool = False, skip_bots: bool = False) -> dict[str, Any]:
    """Build the full Q3-Q8 report dict from the corpus under paths."""
    report: dict[str, Any] = {"corpus": {}}
    map_files: list[str] = []
    if not skip_maps:
        files, missing = sgo.collect_files(paths)
        map_files = [f for f in files if f.lower().endswith(".map")]
        report["corpus"]["missing_paths"] = missing
        report["corpus"]["map_files"] = len(map_files)
        report["q3_maps"] = analyze_maps(map_files)
    if not skip_bots:
        bots, failures = load_bot_files(paths)
        bot_origins: Counter[str] = Counter(b.origin for b in bots)
        report["corpus"]["bot_files"] = len(bots)
        report["corpus"]["bot_origins"] = dict(bot_origins)
        report["corpus"]["bot_failures"] = failures
        report["q4_spawn"] = analyze_spawn_flags(bots)
        report["q5_swap"] = analyze_swap(bots)
        report["q6_keep_distance"] = analyze_keep_distance(bots)
        report["q7_capsule"] = analyze_capsule(bots)
        report["q8_jetpack"] = analyze_jetpack(bots)
    return report


def _fmt_dist(dist: Optional[dict[str, Any]]) -> str:
    """Format a _summary dict as one compact line."""
    if not dist:
        return "none"
    return (
        f"n={dist['count']} min={dist['min']:.2f} p10={dist['p10']:.2f} median={dist['median']:.2f} "
        f"mean={dist['mean']:.2f} p90={dist['p90']:.2f} max={dist['max']:.2f}"
    )


def _fmt_counts(counts: dict[str, int], limit: int = 12) -> str:
    """Format the first entries of a count dict as 'k=v' pairs."""
    items = list(counts.items())[:limit]
    return ", ".join(f"{k}={v}" for k, v in items)


def print_report(report: dict[str, Any]) -> None:
    """Print a human-readable rendering of the report dict to stdout."""
    corpus = report.get("corpus", {})
    print("== corpus ==")
    print(" ", corpus)
    q3 = report.get("q3_maps")
    if q3:
        print("== Q3 maps ==")
        print(f"  maps parsed {q3['maps_parsed']}/{q3['maps_total']} origins={q3['origins']} failed={len(q3['failed'])}")
        print(f"  P_Spawn per map: {_fmt_counts(q3['p_spawn_count_per_map'])}")
        print(f"  P_Spawn total={q3['p_total']} with_floor={q3['p_with_floor']} no_floor={q3['p_no_floor_count']}")
        print(f"  P delta (z - floorTop): {_fmt_dist(q3['p_delta_summary'])}")
        print(f"  P delta counts: {_fmt_counts(q3['p_delta_counts'])}")
        print(f"  P feet delta (z-85-floorTop): {_fmt_dist(q3['p_feet_delta_summary'])}")
        print(f"  P feet delta counts: {_fmt_counts(q3['p_feet_delta_counts'])}")
        print(
            f"  P delta~85 (+-1)={q3['p_delta_matches_half_height_within_1cm']} on_floor={q3['p_feet_on_floor_within_1cm']} "
            f"above={q3['p_feet_above_floor_over_1cm']} below={q3['p_feet_below_floor_over_1cm']} "
            f"outliers(>5cm from 85)={len(q3['p_outliers_more_than_5cm_from_half_height'])}"
        )
        for row in q3["p_outliers_more_than_5cm_from_half_height"][:20]:
            print(f"    outlier {row['map']} z={row['z']:.2f} top={row['floor_top']:.2f} delta={row['delta']:.2f} {row['floor_class']}")
        for row in q3["p_no_floor"][:20]:
            print(f"    no-floor {row['map']} z={row['z']:.2f}")
        print(f"  AI_Spawn total={q3['a_total']} with_floor={q3['a_with_floor']} no_floor={q3['a_no_floor_total']} reasons={q3['a_no_floor_reasons']}")
        print(f"  A delta (z - floorTop): {_fmt_dist(q3['a_delta_summary'])}")
        print(f"  A delta counts: {_fmt_counts(q3['a_delta_counts'])}")
        print(f"  A |delta|<=1: {q3['a_abs_delta_le_1cm']} |delta|<=5: {q3['a_abs_delta_le_5cm']} negative<-1: {q3['a_negative_delta_count']}")
        print(f"  A outlier counts >5cm: {_fmt_counts(q3['a_outlier_counts_over_5cm'])}")
        for row in q3["a_no_floor_sample"][:10]:
            print(f"    a-nofloor {row['map']} z={row['z']:.2f} reason={row['reason']}")
        for row in q3["a_outliers_sample"][:10]:
            print(f"    a-outlier {row['map']} z={row['z']:.2f} top={row['floor_top']:.2f} delta={row['delta']:.2f} {row['floor_class']}")
        print(f"  object classes: {_fmt_counts(q3['object_classes'])}")
        print(f"  invisible classes: {_fmt_counts(q3['invisible_classes'])} unknown={q3['unknown_classes']}")
    q4 = report.get("q4_spawn")
    if q4:
        print("== Q4 spawn flags ==")
        print(f"  combos: {q4['combo_counts']}")
        for key, slot in q4["per_combo"].items():
            print(
                f"  [{key}] n={slot['count']} types={slot['bot_types']} Hmin={slot['capsule_height_min_counts']} "
                f"Hmax={slot['capsule_height_max_counts']} Rmin={slot['capsule_radius_min_counts']} "
                f"HFGmin={slot['height_from_ground_min_counts']} HFGmax={slot['height_from_ground_max_counts']} "
                f"randHFG={slot['random_height_from_ground']}"
            )
        for row in q4["keep_true_bots"]:
            print(f"    keep=true {row}")
        print(f"  gravity_scale: {_fmt_counts(q4['gravity_scale_counts'])}")
        print(f"  default half-height={q4['default_half_height_cm']}")
        for key, slot in q4["default_offsets"].items():
            print(f"  offset [{key}] {slot}")
    q5 = report.get("q5_swap")
    if q5:
        print("== Q5 swap/cycle ==")
        print(f"  swap={q5['swap_counts']} cycle={q5['cycle_counts']} crosstab={q5['crosstab']}")
        print(f"  swap=true,cycle=false: {q5['swap_true_cycle_false_count']} -> {q5['swap_true_cycle_false_bots']}")
        print(f"  randomize_on_spawn={q5['randomize_profile_on_spawn']} types={q5['profiles_type_all']}")
        print(f"  profiles_count all={q5['profiles_count_all']} swap={q5['profiles_count_swap_true']} gt1={q5['profiles_count_gt_1']}")
        print(f"  swap time min: {_fmt_dist(q5['swap_profile_time_min_summary'])} counts={q5['swap_profile_time_min_counts']}")
        print(f"  swap time max: {_fmt_dist(q5['swap_profile_time_max_summary'])} counts={q5['swap_profile_time_max_counts']}")
        print(f"  finish_dodge={q5['finish_dodge_before_swap_swap_true']} oppLR={q5['choose_opposite_lr_swap_true']} oppFB={q5['choose_opposite_fb_swap_true']}")
        print(f"  override slots={q5['override_slot_counts']} override bots={q5['override_bots']}")
        print(f"  active slot weights (swap=true)={q5['weights_of_active_slots_swap_true']}")
        for row in q5["swap_true_bots"]:
            print(f"    swap {row['bot']} cyc={row['cycle']} rnd={row['randomize_on_spawn']} n={row['profiles_count']} t={row['profiles_type']} tmin={row['swap_time_min']} tmax={row['swap_time_max']} ovr={row['override_slots']}")
    q6 = report.get("q6_keep_distance")
    if q6:
        print("== Q6 KeepDistance ==")
        print(f"  keep={q6['keep_counts']} type_x_keep={q6['type_x_keep']}")
        print(f"  true min counts={q6['distance_min_counts_keep_true']} summary={_fmt_dist(q6['distance_min_summary_keep_true'])}")
        print(f"  true max counts={q6['distance_max_counts_keep_true']} summary={_fmt_dist(q6['distance_max_summary_keep_true'])}")
        print(f"  all min summary={_fmt_dist(q6['distance_min_summary_all'])} max summary={_fmt_dist(q6['distance_max_summary_all'])}")
        for row in q6["keep_true_bots"]:
            print(f"    keep {row}")
    q7 = report.get("q7_capsule")
    if q7:
        print("== Q7 capsule/head ==")
        print(f"  bot types: {q7['bot_type_counts']}")
        for name, counts in q7["field_counts"].items():
            print(f"  {name}: {_fmt_counts(counts)}")
        print(f"  derived default: {q7['derived_default_r1_h1_hr1_vo-25_w1_hfg0']}")
        print(f"  capsule bot head radius counts: {_fmt_counts(q7['derived_head_radius_cm_counts'])}")
        print(f"  capsule bot half height counts: {_fmt_counts(q7['derived_capsule_half_height_cm_counts'])}")
        print(f"  capsule bot head center above actor counts: {_fmt_counts(q7['derived_head_center_above_actor_cm_counts'])}")
        for row in q7["capsule_bots_min_defaults"]:
            print(
                f"    capsule {row['bot']} R={row['capsule_radius_min']} H={row['capsule_height_min']} HR={row['head_radius_min']} VO={row['head_vertical_offset']} "
                f"rnd={row['random_dimensions']} hide={row['hide_head']} -> r={row['capsule_radius_cm']} hh={row['capsule_half_height_cm']} "
                f"head_r={row['head_world_radius_cm']} head_origin={row['head_component_origin_z_above_actor_cm']} head_center={row['head_center_z_above_actor_cm']} "
                f"head_above_feet={row['head_center_above_feet_cm']}"
            )
    q8 = report.get("q8_jetpack")
    if q8:
        print("== Q8 jetpack ==")
        print(f"  fly_system={q8['fly_system_counts']}")
        print(f"  gravity_scale={_fmt_counts(q8['gravity_scale_counts'])} limitTV={q8['limit_terminal_velocity']}")
        print(f"  TerminalVelocity={_fmt_counts(q8['terminal_velocity_counts'])} drag={_fmt_counts(q8['terminal_velocity_drag_counts'])}")
        print(f"  jetpack bots: {q8['jetpack_bot_count']}")
        for row in q8["jetpack_bots"]:
            print(f"    JP {row['bot']} {row['fields']}")
        for fs, labels in q8["fly_system_labels_except_default"].items():
            print(f"  FS '{fs}' ({len(labels)}): {labels[:12]}")


def build_parser() -> argparse.ArgumentParser:
    """Build the CLI parser for check_aimbeast_openq."""
    parser = argparse.ArgumentParser(description="Print Q3-Q8 Aimbeast corpus and map statistics.")
    parser.add_argument("--json", dest="json_out", default=None, help="Write the report dict as JSON to this path.")
    parser.add_argument("--skip-maps", action="store_true", help="Skip the map (Q3) analysis.")
    parser.add_argument("--skip-bots", action="store_true", help="Skip the .bot (Q4-Q8) analysis.")
    parser.add_argument("paths", nargs="*", help="Corpus roots (default: trainer dir and workshop dir 1100990).")
    return parser


def main(argv: Optional[Sequence[str]] = None) -> int:
    """Parse args, build the report, print it and optionally write JSON."""
    args = build_parser().parse_args(argv)
    paths = list(args.paths) if args.paths else list(sgo.DEFAULT_PATHS)
    report = build_report(paths, skip_maps=args.skip_maps, skip_bots=args.skip_bots)
    print_report(report)
    if args.json_out:
        with open(args.json_out, "w", encoding="utf-8") as handle:
            json.dump(_jsonable(report), handle, indent=1)
        print(f"wrote {args.json_out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
