"""Measure KovaaKs/Reflex <-> Aimbeast scenario-name matches and map geometry scale.

The script loads KovaaKs scenario metadata from the corpus paths in
``scripts/check_kovaaks.py``, Aimbeast scenario and map files from the paths in
``scripts/check_aimbeast_sgo.py``, matches scenario names with exact, token-subset
and token-Jaccard tiers, and compares authored map geometry in a common UE frame.

Coordinate conventions used for every comparison:
- UE coordinates are centimetres, X forward, Y right, Z up.
- KovaaKs JSON brushes use the confirmed unit Cube formula: local box
  [0, 100*sx] x [0, 100*sy] x [0, 100*sz], rotation string (Roll, Pitch, Yaw) degrees.
  Non-Cube brush meshes are approximated by that unit Cube because their exact base
  bounds are unresolved; their count is reported as NonCubeBrushes.
- Reflex v8 vertices (Xr, Yr, Zr) map to UE (Zr, Xr, Yr); PlayerSpawn angles[0] is
  treated as UE yaw in degrees (default 0 when the angles line is absent).
- Aimbeast block local bounds come from extracted Editor/Meshes ExtendedBounds
  (UAssetGUI JSON export of pakchunk104 assets), relative transform identity and
  default scale (1, 1, 1). Quaternions are (x, y, z, w) applied to local vectors.
- Aimbeast P_Spawn and AI_Spawn translations are the stored actor transforms; the
  runtime ground-trace adjustment is documented separately and not applied here.
"""

from __future__ import annotations

import argparse
import dataclasses
import difflib
import json
import math
import os
import re
import statistics
import struct
import sys
from collections import Counter
from typing import Iterable, Sequence

SCRIPT_DIR = os.path.dirname(os.path.abspath(__file__))
if SCRIPT_DIR not in sys.path:
    sys.path.insert(0, SCRIPT_DIR)

import check_aimbeast_sgo
import check_kovaaks
import decod_scen
import kov_scen_dump

DEFAULT_FUZZY_THRESHOLD = 0.5

JSON_COLLISION_BRUSHES = frozenset({"Default", "Clip", "FullClip", "WeaponClip"})
JSON_VISUAL_BRUSHES = frozenset({"DefaultNoCollision"})

#: Local mesh bounds in centimetres as (minx, miny, minz, maxx, maxy, maxz), extracted
#: from pakchunk104 Editor/Meshes UAssetGUI JSON ExtendedBounds Origin/BoxExtent.
BLOCK_BOUNDS_CM: dict[str, tuple[float, float, float, float, float, float]] = {
    "SM_Angle_1x1_A": (0.0, -100.0, 0.0, 100.0, 0.0, 100.0),
    "SM_Angle_1x1_B": (0.0, -100.0, 0.0, 100.0, 0.0, 100.0),
    "SM_Angle_1x1_C": (0.0, -100.0, 0.0, 100.0, 0.0, 100.0),
    "SM_Angle_1x1_D": (0.0, -100.0, 0.0, 100.0, 0.0, 100.0),
    "SM_Angle_1x1_E": (0.0, -100.0, 0.0, 100.0, 0.0, 100.0),
    "SM_Angle_2x2": (0.0, -200.0, 0.0, 200.0, 0.0, 100.0),
    "SM_Angle_4x4": (0.0, -400.0, 0.0, 400.0, 0.0, 100.0),
    "SM_Cube_1x1": (0.0, -100.0, 0.0, 100.0, 0.0, 100.0),
    "SM_Cube_1x1_P": (0.0, -100.0, 0.0, 100.0, 0.0, 200.0),
    "SM_Cylinder_2x2": (-100.0, -100.0, 0.0, 100.0, 100.0, 100.0),
    "SM_Cylinder_4x4_A": (-200.0, -200.0, 0.0, 200.0, 200.0, 100.0),
    "SM_Cylinder_4x4_B": (-200.0, -200.0, 0.0, 200.0, 200.0, 125.0),
    "SM_Cylinder_4x4_C": (-200.0, -200.0, 0.0, 200.0, 200.0, 125.0),
    "SM_Cylinder_4x4_D": (-200.0, -200.0, 0.0, 200.0, 200.0, 200.0),
    "SM_Platform_2x2_H": (0.0, -200.0, 0.0, 200.0, 0.0, 100.0),
    "SM_Platform_2x2_P": (0.0, -200.0, 0.0, 200.0, 0.0, 200.0),
    "SM_Platform_2x2_R_In": (0.0, -200.0, 0.0, 200.0, 0.0, 100.0),
    "SM_Platform_2x2_R_Out": (0.0, -200.0, 0.0, 200.0, 0.0, 100.0),
    "SM_Platform_4x4": (0.0, -400.0, 0.0, 400.0, 0.0, 100.0),
    "SM_Platform_4x4_Border": (0.0, -400.0, 0.0, 400.0, 0.0, 125.0),
    "SM_Platform_4x4_P": (0.0, -400.0, 0.0, 400.0, 0.0, 200.0),
    "SM_Platform_4x4_R_In": (0.0, -400.0, 0.0, 400.0, 0.0, 100.0),
    "SM_Platform_4x4_R_Out": (0.0, -400.0, 0.0, 400.0, 0.0, 100.0),
    "SM_Platform_8x8_R_In": (0.0, -800.0, 0.0, 800.0, 0.0, 100.0),
    "SM_Platform_8x8_R_Out": (0.0, -800.0, 0.0, 800.0, 0.0, 100.0),
    "SM_Sphere_2x2": (-99.93, -99.93, -100.0, 99.93, 99.93, 100.0),
    "SM_Torus_2x2": (-125.0, -125.0, -25.0, 125.0, 125.0, 25.0),
    "SM_Tube_2x2": (-100.0, -100.0, 0.0, 100.0, 100.0, 100.0),
    "SM_Wall_1x4": (0.0, -100.0, 0.0, 100.0, 0.0, 400.0),
    "SM_Wall_2x4": (0.0, -200.0, 0.0, 100.0, 0.0, 400.0),
    "SM_Wall_4x4": (0.0, -400.0, 0.0, 100.0, 0.0, 400.0),
    "SM_Wall_Corner_1x4": (0.0, -100.0, 0.0, 100.0, 0.0, 400.0),
    "SM_Terrain_4x4_A": (0.0, -400.0, 0.0, 400.0, 0.0, 137.54),
    "SM_Terrain_4x4_B": (0.0, -400.0, 0.0, 400.0, 0.0, 115.70),
    "SM_Terrain_4x4_C": (0.0, -400.0, 0.0, 400.0, 0.0, 100.48),
    "Invisible_Block": (0.0, -100.0, 0.0, 100.0, 0.0, 100.0),
    "Kill_Block": (0.0, -100.0, 0.0, 100.0, 0.0, 100.0),
    "End_Game_Block": (0.0, -100.0, 0.0, 100.0, 0.0, 100.0),
    "AI_Spawn": (-50.0, -50.0, -50.0, 50.0, 50.0, 50.0),
    "AI_Spawn_BotPreview": (-50.0, -50.0, -50.0, 50.0, 50.0, 50.0),
    "P_Spawn": (-50.0, -50.0, -50.0, 50.0, 50.0, 50.0),
}


@dataclasses.dataclass
class Transform:
    """UE local-to-world transform of one Aimbeast map actor."""

    loc: tuple[float, float, float]  #: Translation in cm (UE X, Y, Z).
    rot: tuple[float, float, float, float]  #: Quaternion (x, y, z, w) applied to local vectors.
    scale: tuple[float, float, float]  #: Scale3D factors per local axis.


@dataclasses.dataclass
class AimMap:
    """Parsed geometry and spawn records of one Aimbeast .map file."""

    path: str  #: Absolute path of the .map file.
    objects: list[tuple[str, Transform]]  #: Objects class short names paired with their Transforms.
    invisible: list[tuple[str, Transform]]  #: InvisibleWalls class short names paired with their Transforms.
    ai_spawns: list[tuple[str, Transform]]  #: AISpawnPoints class short names paired with their Transforms.
    ai_groups: list[int]  #: AISpawnPointsGroups int32 values, parallel to ai_spawns.
    player_spawns: list[tuple[str, Transform]]  #: PSpawnPoints class short names paired with their Transforms.
    game_version: str  #: GameVersion record text.
    last_edited: str  #: LastEdited record text.
    jump_pads: int  #: Number of JumpPads struct elements.
    teleporters: int  #: Number of Teleporters struct elements.
    containers: int  #: Number of Containers struct elements.


@dataclasses.dataclass
class KvkScenario:
    """Metadata for one KovaaKs scenario file in the corpus."""

    path: str  #: Absolute path of the .sce file.
    stem: str  #: Filename stem of the scenario.
    name: str | None  #: Scenario Name field from top-level metadata.
    kind: str  #: Map kind reported by kov_scen_dump ('json' or 'reflex').
    version: str | None  #: JSON map version ('1.0.0' or '0.0.7'); None for Reflex.
    map_name: str | None  #: Top-level MapName (map file referenced by the scenario).
    map_scale: float | None  #: Top-level MapScale.
    player_team: int  #: Top-level PlayerTeam, defaulting to 1 when absent.
    bot_teams: list[int]  #: Top-level BotTeams list.


@dataclasses.dataclass
class AimScenario:
    """Metadata for one Aimbeast .scen file found in installed/workshop paths."""

    path: str  #: Absolute path of the .scen file.
    stem: str  #: Filename stem of the scenario.
    map_name: str | None  #: Map record value referencing a .map file stem.
    map_scale: float | None  #: MapScale record value.
    bot_number: int | None  #: BotNumber record value.
    bots_groups: object  #: Raw BotsGroups record value.


@dataclasses.dataclass
class KvkLabel:
    """One searchable name label (filename stem or Name field) of a KovaaKs scenario."""

    scenario: KvkScenario  #: Scenario owning this label.
    label: str  #: Original label text.
    tokens: frozenset[str]  #: Lowercase alphanumeric tokens with letter/digit boundaries split.
    compact: str  #: Lowercase alphanumeric string with all separators removed.


@dataclasses.dataclass
class NameMatch:
    """Scored name relation between one Aimbeast scenario and one KovaaKs scenario."""

    aim_stem: str  #: Aimbeast scenario filename stem.
    kvk_stem: str  #: KovaaKs scenario filename stem.
    tier: str  #: 'exact', 'subset' or 'fuzzy'.
    jaccard: float  #: Token-set Jaccard similarity.
    ratio: float  #: difflib.SequenceMatcher ratio on compact names.
    kvk: KvkScenario  #: Matched KovaaKs scenario metadata.
    matched_label: str  #: KovaaKs label (stem or Name) that produced this score.


@dataclasses.dataclass
class SpawnRecord:
    """One authored spawn point with its team mask and yaw in UE coordinates."""

    pos: tuple[float, float, float]  #: Position in UE cm (X, Y, Z).
    yaw: float | None  #: UE yaw in degrees.
    team_mask: int  #: Team bitmask (1 = team 1, 2 = team 2).


@dataclasses.dataclass
class GeometrySummary:
    """Measured map geometry in UE coordinates (centimetres, X forward, Y right, Z up)."""

    kind: str  #: Source kind: 'json', 'reflex' or 'aimbeast'.
    solids_bbox: tuple[float, float, float, float, float, float] | None  #: Union AABB (minx, miny, minz, maxx, maxy, maxz) of collidable geometry.
    solid_count: int  #: Number of collidable geometry records (Aimbeast Objects only).
    visual_or_invisible_count: int  #: Visual-only JSON brushes or Aimbeast InvisibleWalls count.
    total_geometry_count: int  #: All geometry records considered.
    player_pos: tuple[float, float, float] | None  #: Chosen player spawn position.
    player_yaw: float | None  #: Player spawn yaw in UE degrees.
    bot_positions: list[tuple[float, float, float]]  #: Remaining spawn points treated as bots.
    bot_bbox: tuple[float, float, float, float, float, float] | None  #: AABB of bot spawn points.
    spawn_point_count: int  #: Total authored spawn points found.
    extra_counts: dict[str, int]  #: Format-specific auxiliary record counts.


@dataclasses.dataclass
class PairMetrics:
    """Measured geometry comparison of one Aimbeast map against one KovaaKs map."""

    aim_map_path: str  #: Path of the Aimbeast .map file.
    aim_scenario: AimScenario  #: Aimbeast scenario that selected this map.
    match: NameMatch  #: Name match that linked the scenarios.
    aim_geo: GeometrySummary  #: Aimbeast geometry summary.
    kvk_geo: GeometrySummary  #: KovaaKs geometry summary.
    dims_ratio: tuple[float | None, float | None, float | None] | None  #: Per-axis KvK/Aimbeast solid dimension ratios.
    dist_ratio: float | None  #: KvK/Aimbeast player-to-bot-centroid distance ratio.
    span_ratio: float | None  #: KvK/Aimbeast maximum bot spawn span ratio.


def vec_rotate_quat(quat: tuple[float, float, float, float], v: tuple[float, float, float]) -> tuple[float, float, float]:
    """Rotate vector v by quaternion (x, y, z, w) using the expanded UE quaternion formula."""
    x, y, z, w = quat
    vx, vy, vz = v
    cx = y * vz - z * vy
    cy = z * vx - x * vz
    cz = x * vy - y * vx
    rx = vx + 2.0 * (w * cx + (y * cz - z * cy))
    ry = vy + 2.0 * (w * cy + (z * cx - x * cz))
    rz = vz + 2.0 * (w * cz + (x * cy - y * cx))
    return (rx, ry, rz)


def quat_from_frotator(roll: float, pitch: float, yaw: float) -> tuple[float, float, float, float]:
    """Convert UE FRotator angles in degrees to quaternion (x, y, z, w) using the half-angle UE formula."""
    rx = math.radians(roll) * 0.5
    ry = math.radians(pitch) * 0.5
    rz = math.radians(yaw) * 0.5
    cr, sr = math.cos(rx), math.sin(rx)
    cp, sp = math.cos(ry), math.sin(ry)
    cy, sy = math.cos(rz), math.sin(rz)
    qx = cr * sp * sy - sr * cp * cy
    qy = -cr * sp * cy - sr * cp * sy
    qz = cr * cp * sy - sr * sp * cy
    qw = cr * cp * cy + sr * sp * sy
    return (qx, qy, qz, qw)


def normalize_quat(quat: tuple[float, float, float, float]) -> tuple[float, float, float, float]:
    """Return quaternion quat normalized to unit length, or identity if its norm is zero."""
    norm = math.sqrt(sum(c * c for c in quat))
    if norm <= 1e-12:
        return (0.0, 0.0, 0.0, 1.0)
    return tuple(c / norm for c in quat)  # type: ignore[return-value]


def frotator_from_quat(quat: tuple[float, float, float, float]) -> tuple[float, float, float]:
    """Convert quaternion (x, y, z, w) to UE FRotator (Roll, Pitch, Yaw) in degrees."""
    x, y, z, w = normalize_quat(quat)
    pitch = math.degrees(math.asin(max(-1.0, min(1.0, 2.0 * (x * z - w * y)))))
    yaw = math.degrees(math.atan2(2.0 * (x * y + w * z), 1.0 - 2.0 * (y * y + z * z)))
    roll = math.degrees(math.atan2(-2.0 * (y * z + w * x), 1.0 - 2.0 * (x * x + y * y)))
    return (roll, pitch, yaw)


def quat_yaw_deg(quat: tuple[float, float, float, float]) -> float:
    """Return the UE yaw component in degrees of quaternion quat."""
    return frotator_from_quat(quat)[2]


def mat_mul(a: Sequence[Sequence[float]], b: Sequence[Sequence[float]]) -> tuple[tuple[float, float, float], ...]:
    """Multiply two 3x3 matrices."""
    return tuple(
        tuple(sum(a[i][k] * b[k][j] for k in range(3)) for j in range(3))
        for i in range(3)
    )


def mat_vec(matrix: Sequence[Sequence[float]], v: tuple[float, float, float]) -> tuple[float, float, float]:
    """Multiply a 3x3 matrix by column vector v."""
    return tuple(sum(matrix[i][k] * v[k] for k in range(3)) for i in range(3))  # type: ignore[return-value]


def frotator_matrix(roll: float, pitch: float, yaw: float) -> tuple[tuple[float, float, float], ...]:
    """Return the KovaaKs JSON rotation matrix Rz(yaw) * Ry(-pitch) * Rx(-roll) in UE axes."""
    rx, ry, rz = math.radians(roll), math.radians(pitch), math.radians(yaw)
    cx, sx = math.cos(rx), math.sin(rx)
    cy, sy = math.cos(ry), math.sin(ry)
    cz, sz = math.cos(rz), math.sin(rz)
    rxm = ((1.0, 0.0, 0.0), (0.0, cx, sx), (0.0, -sx, cx))
    rym = ((cy, 0.0, -sy), (0.0, 1.0, 0.0), (sy, 0.0, cy))
    rzm = ((cz, -sz, 0.0), (sz, cz, 0.0), (0.0, 0.0, 1.0))
    return mat_mul(rzm, mat_mul(rym, rxm))


def self_test() -> int:
    """Verify quaternion/Euler formulas agree and round-trip; return the number of samples tested."""
    samples = [(0.0, 0.0, 0.0), (0.0, 0.0, 90.0), (0.0, 0.0, -90.0), (0.0, 90.0, 0.0), (90.0, 0.0, 0.0), (30.0, 20.0, 40.0), (-10.0, 5.0, -170.0)]
    probes = ((1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0), (2.0, -3.0, 4.0))
    for roll, pitch, yaw in samples:
        quat = quat_from_frotator(roll, pitch, yaw)
        matrix = frotator_matrix(roll, pitch, yaw)
        roundtrip_quat = quat_from_frotator(*frotator_from_quat(quat))
        for probe in probes:
            qv = vec_rotate_quat(quat, probe)
            mv = mat_vec(matrix, probe)
            rv = vec_rotate_quat(roundtrip_quat, probe)
            if math.dist(qv, mv) > 1e-3:
                raise AssertionError(f"quaternion vs Euler matrix failed for {(roll, pitch, yaw)} probe {probe}")
            if math.dist(qv, rv) > 1e-3:
                raise AssertionError(f"FRotator/quaternion round-trip failed for {(roll, pitch, yaw)} probe {probe}")
    return len(samples)


def points_bbox(points: Iterable[tuple[float, float, float]]) -> tuple[float, float, float, float, float, float] | None:
    """Return the AABB (minx, miny, minz, maxx, maxy, maxz) of points, or None when empty."""
    xs: list[float] = []
    ys: list[float] = []
    zs: list[float] = []
    for px, py, pz in points:
        xs.append(px)
        ys.append(py)
        zs.append(pz)
    if not xs:
        return None
    return (min(xs), min(ys), min(zs), max(xs), max(ys), max(zs))


def union_bboxes(boxes: Iterable[tuple[float, float, float, float, float, float] | None]) -> tuple[float, float, float, float, float, float] | None:
    """Return the union AABB of boxes, ignoring None entries; None when no boxes exist."""
    valid = [box for box in boxes if box is not None]
    if not valid:
        return None
    return (
        min(box[0] for box in valid),
        min(box[1] for box in valid),
        min(box[2] for box in valid),
        max(box[3] for box in valid),
        max(box[4] for box in valid),
        max(box[5] for box in valid),
    )


def bbox_dims(box: tuple[float, float, float, float, float, float] | None) -> tuple[float, float, float] | None:
    """Return (dx, dy, dz) extents of an AABB, or None for a missing box."""
    if box is None:
        return None
    return (box[3] - box[0], box[4] - box[1], box[5] - box[2])


def transform_local_bounds(bounds: tuple[float, float, float, float, float, float], tf: Transform) -> tuple[float, float, float, float, float, float]:
    """Return the world AABB of local box bounds under Aimbeast Transform tf."""
    minx, miny, minz, maxx, maxy, maxz = bounds
    corners: list[tuple[float, float, float]] = []
    for lx in (minx, maxx):
        for ly in (miny, maxy):
            for lz in (minz, maxz):
                scaled = (lx * tf.scale[0], ly * tf.scale[1], lz * tf.scale[2])
                rotated = vec_rotate_quat(tf.rot, scaled)
                corners.append((rotated[0] + tf.loc[0], rotated[1] + tf.loc[1], rotated[2] + tf.loc[2]))
    box = points_bbox(corners)
    if box is None:
        raise ValueError("empty local bounds")
    return box


def dist3(a: tuple[float, float, float], b: tuple[float, float, float]) -> float:
    """Return the Euclidean distance between two 3D points."""
    return math.dist(a, b)


def centroid(points: Sequence[tuple[float, float, float]]) -> tuple[float, float, float]:
    """Return the arithmetic mean of points."""
    n = float(len(points))
    return (sum(p[0] for p in points) / n, sum(p[1] for p in points) / n, sum(p[2] for p in points) / n)


def safe_div(numerator: float | None, denominator: float | None) -> float | None:
    """Return numerator / denominator, or None when an input is missing or the denominator is ~0."""
    if numerator is None or denominator is None or abs(denominator) <= 1e-9:
        return None
    return numerator / denominator


def coerce_int(value: object, default: int) -> int:
    """Return value converted to int, or default when conversion fails."""
    try:
        return int(value)  # type: ignore[arg-type]
    except (TypeError, ValueError):
        return default


def coerce_float(value: object, default: float | None) -> float | None:
    """Return value converted to float, or default when conversion fails."""
    try:
        return float(value)  # type: ignore[arg-type]
    except (TypeError, ValueError):
        return default


def clip_text(text: object, width: int) -> str:
    """Return text clipped to at most width characters with a trailing '~' marker."""
    value = str(text)
    if len(value) <= width:
        return value
    if width <= 1:
        return value[:width]
    return value[: width - 1] + "~"


def fmt_float(value: float | None, digits: int = 1) -> str:
    """Format a float with fixed decimals, returning '-' for None."""
    if value is None:
        return "-"
    return f"{value:.{digits}f}"


def fmt_ratio(value: float | None) -> str:
    """Format a dimensionless ratio with two decimals, returning '-' for None."""
    if value is None:
        return "-"
    return f"{value:.2f}"


def fmt_scale(value: float | None) -> str:
    """Format a MapScale value compactly, returning '-' for None."""
    if value is None:
        return "-"
    return f"{value:g}"


def format_bbox(box: tuple[float, float, float, float, float, float] | None) -> str:
    """Format an AABB as ranges plus extents in UE axes."""
    if box is None:
        return "none"
    dims = bbox_dims(box)
    if dims is None:
        return "none"
    return (
        f"X[{box[0]:.1f}..{box[3]:.1f}] Y[{box[1]:.1f}..{box[4]:.1f}] Z[{box[2]:.1f}..{box[5]:.1f}]"
        f" dims {dims[0]:.1f}x{dims[1]:.1f}x{dims[2]:.1f}"
    )


def format_extra_counts(extra: dict[str, int]) -> str:
    """Format nonzero auxiliary counters as a sorted comma-separated list."""
    items = [f"{key}={value}" for key, value in sorted(extra.items()) if value]
    return ", ".join(items) if items else "-"


def format_label(scenario: KvkScenario) -> str:
    """Return a compact KovaaKs map-format label for scenario."""
    if scenario.kind == "reflex":
        return "reflex v8"
    return f"json v{scenario.version}" if scenario.version else "json"


def class_name_from_path(class_path: str) -> str:
    """Extract the short block class name from an Aimbeast class-path string."""
    return class_path.rsplit("/", 1)[-1].split(".", 1)[0]


def default_transform() -> Transform:
    """Return the identity Transform used when a transform record is missing."""
    return Transform(loc=(0.0, 0.0, 0.0), rot=(0.0, 0.0, 0.0, 1.0), scale=(1.0, 1.0, 1.0))


def parse_transform_element(element: Sequence[object]) -> Transform:
    """Parse one Aimbeast StructArray transform element into a Transform."""
    loc: tuple[float, float, float] = (0.0, 0.0, 0.0)
    rot: tuple[float, float, float, float] = (0.0, 0.0, 0.0, 1.0)
    scale: tuple[float, float, float] = (1.0, 1.0, 1.0)
    for tag in element:
        raw = getattr(tag, "raw_body", None)
        name = getattr(tag, "name", "")
        if not raw:
            continue
        if name == "Rotation" and len(raw) == 16:
            values = struct.unpack("<4f", raw)
            rot = (float(values[0]), float(values[1]), float(values[2]), float(values[3]))
        elif name == "Translation" and len(raw) == 12:
            values3 = struct.unpack("<3f", raw)
            loc = (float(values3[0]), float(values3[1]), float(values3[2]))
        elif name == "Scale3D" and len(raw) == 12:
            values3 = struct.unpack("<3f", raw)
            scale = (float(values3[0]), float(values3[1]), float(values3[2]))
    return Transform(loc=loc, rot=rot, scale=scale)


def record_list(records: dict[str, object], name: str) -> list[object]:
    """Return a record value as a list, or an empty list when absent or not list-valued."""
    record = records.get(name)
    if record is None:
        return []
    value = getattr(record, "value", None)
    return list(value) if isinstance(value, list) else []


def record_string(records: dict[str, object], name: str, default: str = "") -> str:
    """Return a scalar record value as a string, or default when absent."""
    record = records.get(name)
    if record is None:
        return default
    value = getattr(record, "value", None)
    return value if isinstance(value, str) else (default if value is None else str(value))


def record_transforms(records: dict[str, object], field_name: str) -> list[Transform]:
    """Extract the Transform list paired with an Aimbeast class-path/struct record."""
    record = records.get(field_name + "Transform")
    if record is None:
        return []
    value = getattr(record, "value", None)
    elements = getattr(value, "elements", None)
    if not elements:
        return []
    return [parse_transform_element(element) for element in elements]


def pair_classes_and_transforms(classes: Sequence[str], transforms: Sequence[Transform]) -> list[tuple[str, Transform]]:
    """Pair class short names with transforms index-wise, padding missing transforms with identity."""
    paired: list[tuple[str, Transform]] = []
    for index, class_name in enumerate(classes):
        tf = transforms[index] if index < len(transforms) else default_transform()
        paired.append((class_name, tf))
    return paired


def parse_aimbeast_map(path: str) -> AimMap:
    """Parse one Aimbeast .map file into geometry and spawn records."""
    with open(path, "rb") as handle:
        raw = handle.read()
    parsed = check_aimbeast_sgo.parse_file(raw, ".map")
    records = {record.name: record for record in parsed.records}
    object_classes = [class_name_from_path(str(item)) for item in record_list(records, "Objects")]
    invisible_classes = [class_name_from_path(str(item)) for item in record_list(records, "InvisibleWalls")]
    ai_classes = [class_name_from_path(str(item)) for item in record_list(records, "AISpawnPoints")]
    player_classes = [class_name_from_path(str(item)) for item in record_list(records, "PSpawnPoints")]
    ai_groups = [coerce_int(group, 0) for group in record_list(records, "AISpawnPointsGroups")]
    return AimMap(
        path=path,
        objects=pair_classes_and_transforms(object_classes, record_transforms(records, "Objects")),
        invisible=pair_classes_and_transforms(invisible_classes, record_transforms(records, "InvisibleWalls")),
        ai_spawns=pair_classes_and_transforms(ai_classes, record_transforms(records, "AISpawnPoints")),
        ai_groups=ai_groups,
        player_spawns=pair_classes_and_transforms(player_classes, record_transforms(records, "PSpawnPoints")),
        game_version=record_string(records, "GameVersion"),
        last_edited=record_string(records, "LastEdited"),
        jump_pads=len(record_list(records, "JumpPads")),
        teleporters=len(record_list(records, "Teleporters")),
        containers=len(record_list(records, "Containers")),
    )


def parse_vec_csv(value: object) -> tuple[float, float, float]:
    """Parse a three-component comma-separated vector string into floats."""
    parts = [part.strip() for part in str(value).split(",")]
    if len(parts) != 3:
        raise ValueError(f"expected 3 components, got {value!r}")
    return (float(parts[0]), float(parts[1]), float(parts[2]))


def parse_triple(values: Sequence[object]) -> tuple[float, float, float]:
    """Parse up to three numeric components, defaulting missing entries to 0.0."""
    numbers = [float(value) for value in values[:3]]
    while len(numbers) < 3:
        numbers.append(0.0)
    return (numbers[0], numbers[1], numbers[2])


def decode_json_map(raw: str) -> dict[str, object]:
    """Decode the JSON object embedded in a KovaaKs JSON map payload."""
    start = raw.find("{")
    if start < 0:
        raise ValueError("no JSON object found in map payload")
    data, _ = json.JSONDecoder().raw_decode(raw[start:])
    return data


def json_brush_world_bbox(obj: dict[str, object]) -> tuple[float, float, float, float, float, float] | None:
    """Compute the UE AABB of one JSON brush using the confirmed unit-Cube convention."""
    loc = parse_vec_csv(obj.get("location", "0,0,0"))
    rot = parse_vec_csv(obj.get("rotation", "0,0,0"))
    scale = parse_vec_csv(obj.get("scale", "1,1,1"))
    matrix = frotator_matrix(rot[0], rot[1], rot[2])
    points: list[tuple[float, float, float]] = []
    for lx in (0.0, 100.0 * scale[0]):
        for ly in (0.0, 100.0 * scale[1]):
            for lz in (0.0, 100.0 * scale[2]):
                wx = loc[0] + matrix[0][0] * lx + matrix[0][1] * ly + matrix[0][2] * lz
                wy = loc[1] + matrix[1][0] * lx + matrix[1][1] * ly + matrix[1][2] * lz
                wz = loc[2] + matrix[2][0] * lx + matrix[2][1] * ly + matrix[2][2] * lz
                points.append((wx, wy, wz))
    return points_bbox(points)


def split_player_bots(spawns: Sequence[SpawnRecord], player_team: int) -> tuple[SpawnRecord | None, list[tuple[float, float, float]], int]:
    """Select one player spawn and the remaining bot spawns using team masks and PlayerTeam."""
    player_mask = 2 if coerce_int(player_team, 1) == 2 else 1
    candidates = [index for index, spawn in enumerate(spawns) if spawn.team_mask == player_mask]
    if not candidates:
        candidates = [index for index, spawn in enumerate(spawns) if spawn.team_mask == 1]
    if not candidates:
        candidates = list(range(len(spawns)))
    if not candidates:
        return (None, [], len(spawns))
    candidate_set = set(candidates)
    others = [spawn for index, spawn in enumerate(spawns) if index not in candidate_set]
    if len(candidates) == 1:
        chosen = candidates[0]
    else:
        bot_center = centroid([spawn.pos for spawn in others]) if others else centroid([spawn.pos for spawn in spawns])
        chosen = max(candidates, key=lambda index: dist3(spawns[index].pos, bot_center))
    bots = [spawns[index].pos for index in range(len(spawns)) if index != chosen]
    return (spawns[chosen], bots, len(spawns))


def summarize_json_geometry(raw: str, player_team: int) -> GeometrySummary:
    """Summarize collision bounds and spawns from a KovaaKs JSON map payload."""
    data = decode_json_map(raw)
    solid_boxes: list[tuple[float, float, float, float, float, float] | None] = []
    collision_brushes = 0
    visual_brushes = 0
    unknown_roles = 0
    non_cube_brushes = 0
    other_objects = 0
    spawns: list[SpawnRecord] = []
    spawn_volumes = 0
    waypoints = 0
    other_gameobjects = 0
    objects = data.get("objects", [])
    if not isinstance(objects, list):
        objects = []
    for obj in objects:
        if not isinstance(obj, dict):
            continue
        otype = obj.get("type")
        if otype == "brush":
            role = str(obj.get("name", ""))
            if role in JSON_COLLISION_BRUSHES:
                collision_brushes += 1
                solid_boxes.append(json_brush_world_bbox(obj))
                if str(obj.get("mesh", "Cube")) != "Cube":
                    non_cube_brushes += 1
            elif role in JSON_VISUAL_BRUSHES:
                visual_brushes += 1
            else:
                unknown_roles += 1
        elif otype == "gameObject":
            oname = str(obj.get("name", ""))
            if oname == "SpawnPoint":
                props_raw = obj.get("properties") or []
                props = {str(prop.get("name")): prop.get("value") for prop in props_raw if isinstance(prop, dict)}
                pos = parse_vec_csv(obj.get("location", "0,0,0"))
                rot = parse_vec_csv(obj.get("rotation", "0,0,0"))
                spawns.append(SpawnRecord(pos=pos, yaw=rot[2], team_mask=coerce_int(props.get("TeamMask"), 0)))
            elif oname == "SpawnVolume":
                spawn_volumes += 1
            elif oname == "Waypoint":
                waypoints += 1
            else:
                other_gameobjects += 1
        else:
            other_objects += 1
    player, bots, total_spawns = split_player_bots(spawns, player_team)
    extras = {
        "VisualBrushes": visual_brushes,
        "NonCubeBrushes": non_cube_brushes,
        "UnknownBrushRoles": unknown_roles,
        "OtherObjects": other_objects,
        "SpawnVolumes": spawn_volumes,
        "Waypoints": waypoints,
        "OtherGameObjects": other_gameobjects,
    }
    return GeometrySummary(
        kind="json",
        solids_bbox=union_bboxes(solid_boxes),
        solid_count=collision_brushes,
        visual_or_invisible_count=visual_brushes,
        total_geometry_count=collision_brushes + visual_brushes,
        player_pos=player.pos if player else None,
        player_yaw=player.yaw if player else None,
        bot_positions=bots,
        bot_bbox=points_bbox(bots),
        spawn_point_count=total_spawns,
        extra_counts=extras,
    )


def parse_reflex_raw(raw: str) -> tuple[list[list[tuple[float, float, float]]], list[dict[str, object]]]:
    """Parse brush vertex lists and entity property dictionaries from a Reflex v8 map text."""
    brushes: list[list[tuple[float, float, float]]] = []
    entities: list[dict[str, object]] = []
    current_brush: list[tuple[float, float, float]] | None = None
    current_entity: dict[str, object] | None = None
    mode: str | None = None
    for line in raw.splitlines():
        stripped = line.strip()
        if stripped == "entity":
            current_entity = {}
            entities.append(current_entity)
            current_brush = None
            mode = None
            continue
        if stripped == "brush":
            current_brush = []
            brushes.append(current_brush)
            current_entity = None
            mode = None
            continue
        if stripped == "vertices":
            mode = "vertices"
            continue
        if stripped == "faces":
            mode = "faces"
            continue
        if current_entity is not None and mode is None and stripped:
            if stripped.startswith("type "):
                parts = stripped.split()
                current_entity["type"] = parts[1] if len(parts) > 1 else ""
            else:
                parts = stripped.split()
                if len(parts) >= 2:
                    current_entity[parts[1]] = parts[2:]
            continue
        if current_brush is not None and mode == "vertices" and stripped:
            parts = stripped.split()
            if len(parts) == 3:
                try:
                    current_brush.append((float(parts[0]), float(parts[1]), float(parts[2])))
                except ValueError:
                    pass
    return (brushes, entities)


def reflex_to_ue(point: tuple[float, float, float]) -> tuple[float, float, float]:
    """Convert a Reflex (Xr lateral, Yr up, Zr forward) point to UE (X forward, Y right, Z up)."""
    return (point[2], point[0], point[1])


def reflex_team_mask(entity: dict[str, object]) -> int:
    """Derive the TeamMask equivalent of a Reflex PlayerSpawn team key."""
    lower_keys = {str(key).lower() for key in entity}
    mask = 0
    if "teama" in lower_keys:
        mask |= 2
    if "teamb" in lower_keys:
        mask |= 1
    return mask


def summarize_reflex_geometry(raw: str, player_team: int) -> GeometrySummary:
    """Summarize collision brush bounds and spawns from a Reflex v8 map text."""
    brushes, entities = parse_reflex_raw(raw)
    solid_boxes = [points_bbox([reflex_to_ue(vertex) for vertex in brush]) for brush in brushes]
    entity_counts = Counter(str(entity.get("type", "")) for entity in entities)
    spawns: list[SpawnRecord] = []
    for entity in entities:
        if entity.get("type") != "PlayerSpawn":
            continue
        position_raw = entity.get("position", ["0", "0", "0"])
        angles_raw = entity.get("angles", ["0", "0", "0"])
        position = parse_triple(position_raw if isinstance(position_raw, (list, tuple)) else [position_raw])
        angles = parse_triple(angles_raw if isinstance(angles_raw, (list, tuple)) else [angles_raw])
        spawns.append(SpawnRecord(pos=reflex_to_ue(position), yaw=angles[0], team_mask=reflex_team_mask(entity)))
    player, bots, total_spawns = split_player_bots(spawns, player_team)
    extras = {f"Entity:{key}": value for key, value in entity_counts.items() if key}
    return GeometrySummary(
        kind="reflex",
        solids_bbox=union_bboxes(solid_boxes),
        solid_count=len(brushes),
        visual_or_invisible_count=0,
        total_geometry_count=len(brushes),
        player_pos=player.pos if player else None,
        player_yaw=player.yaw if player else None,
        bot_positions=bots,
        bot_bbox=points_bbox(bots),
        spawn_point_count=total_spawns,
        extra_counts=extras,
    )


def summarize_aim_geometry(aim_map: AimMap) -> GeometrySummary:
    """Summarize collision bounds and spawns of a parsed Aimbeast map in UE coordinates."""
    boxes: list[tuple[float, float, float, float, float, float] | None] = []
    unknown_classes = 0
    for class_name, tf in aim_map.objects + aim_map.invisible:
        bounds = BLOCK_BOUNDS_CM.get(class_name)
        if bounds is None:
            unknown_classes += 1
            continue
        boxes.append(transform_local_bounds(bounds, tf))
    player_tf = aim_map.player_spawns[0][1] if aim_map.player_spawns else None
    bots = [tf.loc for _, tf in aim_map.ai_spawns]
    extras = {
        "UnknownClasses": unknown_classes,
        "PlayerSpawns": len(aim_map.player_spawns),
        "AISpawnPoints": len(aim_map.ai_spawns),
        "AIGroups": len(set(aim_map.ai_groups)),
        "JumpPads": aim_map.jump_pads,
        "Teleporters": aim_map.teleporters,
        "Containers": aim_map.containers,
    }
    return GeometrySummary(
        kind="aimbeast",
        solids_bbox=union_bboxes(boxes),
        solid_count=len(aim_map.objects),
        visual_or_invisible_count=len(aim_map.invisible),
        total_geometry_count=len(aim_map.objects) + len(aim_map.invisible),
        player_pos=player_tf.loc if player_tf else None,
        player_yaw=quat_yaw_deg(player_tf.rot) if player_tf else None,
        bot_positions=bots,
        bot_bbox=points_bbox(bots),
        spawn_point_count=len(aim_map.player_spawns) + len(aim_map.ai_spawns),
        extra_counts=extras,
    )


def load_kvk_geometry(scenario: KvkScenario, cache: dict[str, GeometrySummary]) -> GeometrySummary:
    """Load a KovaaKs scenario map payload as a GeometrySummary, caching results by scenario path."""
    if scenario.path in cache:
        return cache[scenario.path]
    loaded = kov_scen_dump.load(scenario.path, full=True)
    raw = str((loaded.get("map") or {}).get("raw") or "")
    kind = (loaded.get("map") or {}).get("kind")
    if kind == "json":
        summary = summarize_json_geometry(raw, scenario.player_team)
    else:
        summary = summarize_reflex_geometry(raw, scenario.player_team)
    cache[scenario.path] = summary
    return summary


def player_bot_distance(geo: GeometrySummary) -> float | None:
    """Return distance from the chosen player spawn to the bot-spawn centroid, or None."""
    if geo.player_pos is None or not geo.bot_positions:
        return None
    return dist3(geo.player_pos, centroid(geo.bot_positions))


def bot_span(geo: GeometrySummary) -> float | None:
    """Return the largest axis extent of the bot spawn AABB, or None when there are no bots."""
    dims = bbox_dims(geo.bot_bbox)
    if dims is None:
        return None
    return max(dims)


def bbox_axis_ratios(numerator_bb: tuple[float, float, float, float, float, float] | None, denominator_bb: tuple[float, float, float, float, float, float] | None) -> tuple[float | None, float | None, float | None] | None:
    """Return per-axis numerator/denominator dimension ratios, or None when a bbox is missing."""
    if numerator_bb is None or denominator_bb is None:
        return None
    num_dims = bbox_dims(numerator_bb)
    den_dims = bbox_dims(denominator_bb)
    if num_dims is None or den_dims is None:
        return None
    return (safe_div(num_dims[0], den_dims[0]), safe_div(num_dims[1], den_dims[1]), safe_div(num_dims[2], den_dims[2]))


def measure_pair(aim_map_path: str, aim_scenario: AimScenario, aim_geo: GeometrySummary, match: NameMatch, kvk_geo: GeometrySummary) -> PairMetrics:
    """Measure geometry ratios between one Aimbeast map and one KovaaKs map."""
    dims_ratio = bbox_axis_ratios(kvk_geo.solids_bbox, aim_geo.solids_bbox)
    dist_ratio = safe_div(player_bot_distance(kvk_geo), player_bot_distance(aim_geo))
    span_ratio = safe_div(bot_span(kvk_geo), bot_span(aim_geo))
    return PairMetrics(
        aim_map_path=aim_map_path,
        aim_scenario=aim_scenario,
        match=match,
        aim_geo=aim_geo,
        kvk_geo=kvk_geo,
        dims_ratio=dims_ratio,
        dist_ratio=dist_ratio,
        span_ratio=span_ratio,
    )


def pair_ratio_values(pair: PairMetrics) -> list[float]:
    """Return all valid KvK/Aimbeast ratios of a pair (three solid-axis ratios, distance, bot span)."""
    values: list[float] = []
    if pair.dims_ratio is not None:
        values.extend(value for value in pair.dims_ratio if value is not None)
    if pair.dist_ratio is not None:
        values.append(pair.dist_ratio)
    if pair.span_ratio is not None:
        values.append(pair.span_ratio)
    return values


def ratio_spread(pair: PairMetrics) -> float | None:
    """Return max/min of all valid ratios of a pair, or None when fewer than two ratios exist."""
    values = pair_ratio_values(pair)
    if len(values) < 2 or min(values) <= 1e-12:
        return None
    return max(values) / min(values)


def is_uniform_pair(pair: PairMetrics, tolerance: float = 0.10) -> bool:
    """Return True when all valid ratios of a pair lie within 1 + tolerance of their minimum."""
    spread = ratio_spread(pair)
    return spread is not None and spread <= 1.0 + tolerance


def tokenize_name(name: str) -> tuple[str, ...]:
    """Split a scenario name into lowercase alphanumeric tokens, separating letter/digit boundaries."""
    text = name.lower()
    text = re.sub(r"(?<=[a-z])(?=[0-9])", " ", text)
    text = re.sub(r"(?<=[0-9])(?=[a-z])", " ", text)
    return tuple(token for token in re.split(r"[^a-z0-9]+", text) if token)


def compact_name(name: str) -> str:
    """Return a lowercase alphanumeric-only key for scenario name comparison."""
    return re.sub(r"[^a-z0-9]+", "", name.lower())


def matches_highlight(name: str) -> tuple[frozenset[str], str]:
    """Return the token set and compact key of one scenario name."""
    return (frozenset(tokenize_name(name)), compact_name(name))


def build_kvk_label_index(scenarios: Sequence[KvkScenario]) -> list[KvkLabel]:
    """Build searchable label entries (stem and Name) for all KovaaKs scenarios."""
    index: list[KvkLabel] = []
    for scenario in scenarios:
        labels = {scenario.stem}
        if scenario.name:
            labels.add(scenario.name)
        for label in sorted(labels):
            tokens, compact = matches_highlight(label)
            index.append(KvkLabel(scenario=scenario, label=label, tokens=tokens, compact=compact))
    return index


def match_rank(match: NameMatch) -> tuple[int, float, float]:
    """Return a sortable quality key where exact > subset > fuzzy, then Jaccard, then ratio."""
    tier_weight = {"exact": 3, "subset": 2, "fuzzy": 1}.get(match.tier, 0)
    return (tier_weight, match.jaccard, match.ratio)


def score_label(aim_tokens: frozenset[str], aim_compact: str, label: KvkLabel, threshold: float) -> tuple[str, float, float] | None:
    """Score one Aimbeast name against one KovaaKs label, returning (tier, jaccard, ratio) or None."""
    union = aim_tokens | label.tokens
    jaccard = len(aim_tokens & label.tokens) / len(union) if union else 0.0
    ratio = difflib.SequenceMatcher(None, aim_compact, label.compact).ratio()
    if aim_compact == label.compact and aim_compact:
        return ("exact", 1.0, 1.0)
    if aim_tokens and label.tokens and (aim_tokens <= label.tokens or label.tokens <= aim_tokens):
        return ("subset", jaccard, ratio)
    if jaccard >= threshold:
        return ("fuzzy", jaccard, ratio)
    return None


def match_aim_scenario(aim: AimScenario, index: Sequence[KvkLabel], threshold: float) -> list[NameMatch]:
    """Return the best match per KovaaKs normalized stem for one Aimbeast scenario."""
    aim_tokens, aim_compact = matches_highlight(aim.stem)
    best_by_stem: dict[str, NameMatch] = {}
    for label in index:
        scored = score_label(aim_tokens, aim_compact, label, threshold)
        if scored is None:
            continue
        tier, jaccard, ratio = scored
        candidate = NameMatch(
            aim_stem=aim.stem,
            kvk_stem=label.scenario.stem,
            tier=tier,
            jaccard=jaccard,
            ratio=ratio,
            kvk=label.scenario,
            matched_label=label.label,
        )
        key = compact_name(label.scenario.stem) or label.scenario.stem.lower()
        previous = best_by_stem.get(key)
        if previous is None or match_rank(candidate) > match_rank(previous):
            best_by_stem[key] = candidate
    return sorted(best_by_stem.values(), key=match_rank, reverse=True)


def collect_kovaaks_scenarios() -> tuple[list[KvkScenario], int]:
    """Load metadata for every KovaaKs scenario file in check_kovaaks.DEFAULT_PATHS."""
    files, missing = check_kovaaks.collect(check_kovaaks.DEFAULT_PATHS)
    scenarios: list[KvkScenario] = []
    for path in files:
        loaded = kov_scen_dump.load(path)
        top = loaded.get("top") or {}
        summary = loaded.get("map") or {}
        bot_teams_raw = top.get("BotTeams")
        bot_teams = [coerce_int(team, 0) for team in bot_teams_raw] if isinstance(bot_teams_raw, list) else []
        name_raw = top.get("Name")
        scenarios.append(
            KvkScenario(
                path=path,
                stem=os.path.splitext(os.path.basename(path))[0],
                name=str(name_raw) if name_raw is not None else None,
                kind=str(summary.get("kind") or ""),
                version=str(summary["version"]) if summary.get("version") is not None else None,
                map_name=str(top["MapName"]) if top.get("MapName") is not None else None,
                map_scale=coerce_float(top.get("MapScale"), None),
                player_team=coerce_int(top.get("PlayerTeam"), 1),
                bot_teams=bot_teams,
            )
        )
    return (scenarios, len(missing))


def collect_aimbeast_files() -> tuple[list[str], list[str]]:
    """Return sorted .scen and .map file paths found under check_aimbeast_sgo.DEFAULT_PATHS."""
    scenario_files: list[str] = []
    map_files: list[str] = []
    for root in check_aimbeast_sgo.DEFAULT_PATHS:
        if not os.path.isdir(root):
            continue
        for directory, _, filenames in os.walk(root):
            for filename in filenames:
                lower = filename.lower()
                full = os.path.join(directory, filename)
                if lower.endswith(".scen"):
                    scenario_files.append(full)
                elif lower.endswith(".map"):
                    map_files.append(full)
    return (sorted(scenario_files), sorted(map_files))


def parse_aim_scenario(path: str) -> AimScenario:
    """Parse one Aimbeast .scen file, extracting map reference and scenario grouping fields."""
    loaded = decod_scen.load_file(path)
    records = {record.name: record.val.v for record in loaded[5]}
    stem = os.path.splitext(os.path.basename(path))[0]
    map_value = records.get("Map")
    bot_number_value = records.get("BotNumber")
    return AimScenario(
        path=path,
        stem=stem,
        map_name=str(map_value) if map_value is not None else None,
        map_scale=coerce_float(records.get("MapScale"), None),
        bot_number=coerce_int(bot_number_value, 0) if bot_number_value is not None else None,
        bots_groups=records.get("BotsGroups"),
    )


def dedupe_aim_scenarios(scenarios: Sequence[AimScenario]) -> tuple[list[AimScenario], int]:
    """Keep the first Aimbeast scenario per normalized name, returning (kept, duplicate count)."""
    seen: set[str] = set()
    kept: list[AimScenario] = []
    duplicates = 0
    for scenario in scenarios:
        key = compact_name(scenario.stem)
        if key in seen:
            duplicates += 1
            continue
        seen.add(key)
        kept.append(scenario)
    return (kept, duplicates)


def build_map_lookup(map_files: Sequence[str]) -> dict[str, str]:
    """Map lowercase .map filename stems to the first sorted .map path."""
    lookup: dict[str, str] = {}
    for path in map_files:
        stem = os.path.splitext(os.path.basename(path))[0].lower()
        lookup.setdefault(stem, path)
    return lookup


def resolve_aim_map_path(aim: AimScenario, map_lookup: dict[str, str]) -> str | None:
    """Resolve an Aimbeast scenario Map record value to a .map path in map_lookup."""
    if not aim.map_name:
        return None
    stem = os.path.splitext(os.path.basename(aim.map_name))[0].lower()
    return map_lookup.get(stem)


def build_formats_by_stem(scenarios: Sequence[KvkScenario]) -> dict[str, set[str]]:
    """Map normalized KovaaKs stems to the set of map formats in which each name occurs."""
    formats: dict[str, set[str]] = {}
    for scenario in scenarios:
        key = compact_name(scenario.stem) or scenario.stem.lower()
        formats.setdefault(key, set()).add(format_label(scenario))
    return formats


def format_presence(formats: dict[str, set[str]], names: Iterable[str]) -> str:
    """Format format-presence counts over a set of normalized scenario names."""
    counter: Counter[str] = Counter()
    total = 0
    for name in names:
        total += 1
        for fmt in formats.get(name, set()):
            counter[fmt] += 1
    ordered = ", ".join(f"{fmt}={counter[fmt]}" for fmt in sorted(counter))
    return f"{total} names [{ordered}]"


def choose_better_aim_pair(candidate: tuple[AimScenario, NameMatch, str], current: tuple[AimScenario, NameMatch, str] | None) -> bool:
    """Return True when candidate should represent a shared Aimbeast map instead of current."""
    if current is None:
        return True
    candidate_rank = match_rank(candidate[1])
    current_rank = match_rank(current[1])
    if candidate_rank != current_rank:
        return candidate_rank > current_rank
    return candidate[0].stem < current[0].stem


def print_table(headers: Sequence[str], rows: Sequence[Sequence[str]]) -> None:
    """Print a fixed-width text table with two-space column separation."""
    widths = [len(header) for header in headers]
    for row in rows:
        for index, cell in enumerate(row):
            if index < len(widths):
                widths[index] = max(widths[index], len(cell))
    print("  ".join(header.ljust(widths[index]) for index, header in enumerate(headers)))
    print("  ".join("-" * width for width in widths))
    for row in rows:
        print("  ".join(row[index].ljust(widths[index]) for index in range(len(headers))))


def print_corpus_section(kvk_scenarios: Sequence[KvkScenario], aim_scenarios: Sequence[AimScenario], aim_duplicates: int, aim_map_files: Sequence[str], map_lookup: dict[str, str], missing: int) -> None:
    """Print corpus sizes, map-format distribution, MapScale values and Aimbeast scenario resolution."""
    kvk_formats = Counter(format_label(scenario) for scenario in kvk_scenarios)
    kvk_unique_stems = len({compact_name(scenario.stem) for scenario in kvk_scenarios})
    kvk_scales = Counter(fmt_scale(scenario.map_scale) for scenario in kvk_scenarios)
    aim_scales = Counter(fmt_scale(scenario.map_scale) for scenario in aim_scenarios)
    resolved = sum(1 for scenario in aim_scenarios if resolve_aim_map_path(scenario, map_lookup))
    print("=== Corpus ===")
    print(f"KovaaKs scenario files: {len(kvk_scenarios)} (unique normalized names {kvk_unique_stems}, missing configured paths {missing})")
    print("KovaaKs map formats (files): " + ", ".join(f"{fmt}={kvk_formats[fmt]}" for fmt in sorted(kvk_formats)))
    print("KovaaKs MapScale values (top 8): " + ", ".join(f"{scale}x{count}" for scale, count in kvk_scales.most_common(8)))
    print(f"Aimbeast scenario files: {len(aim_scenarios) + aim_duplicates} (.scen, unique normalized names {len(aim_scenarios)}, duplicate files {aim_duplicates})")
    print(f"Aimbeast .map files: {len(aim_map_files)} (unique lowercase stems {len(map_lookup)})")
    print("Aimbeast scenario MapScale values: " + ", ".join(f"{scale}x{count}" for scale, count in sorted(aim_scales.items())))
    print(f"Aimbeast scenarios with resolved .map path: {resolved}/{len(aim_scenarios)}")
    print()


def geometry_counts_text(geo: GeometrySummary) -> str:
    """Return a compact geometry-record count description for a GeometrySummary."""
    extras = format_extra_counts(geo.extra_counts)
    if geo.kind == "aimbeast":
        base = f"Objects={geo.solid_count} InvisibleWalls={geo.visual_or_invisible_count} total={geo.total_geometry_count}"
    elif geo.kind == "json":
        base = f"collision brushes={geo.solid_count} visual-only={geo.visual_or_invisible_count} total={geo.total_geometry_count}"
    else:
        base = f"brushes={geo.solid_count} total={geo.total_geometry_count}"
    return f"{base}; extras: {extras}"


def format_geo_brief(geo: GeometrySummary) -> str:
    """Format one-line bounds, player spawn, bot count and auxiliary counts for a GeometrySummary."""
    player = tuple(round(value, 1) for value in geo.player_pos) if geo.player_pos else None
    return (
        f"solids {format_bbox(geo.solids_bbox)}; {geometry_counts_text(geo)};"
        f" player {player} yaw={fmt_float(geo.player_yaw)}; bots n={len(geo.bot_positions)}"
    )


def choose_cross_format_pair(format_map: dict[str, list[KvkScenario]]) -> tuple[KvkScenario, KvkScenario] | None:
    """Pick the most similarly named scenario pair across two map formats sharing a map stem."""
    formats = sorted(format_map)
    best_key: tuple[float, str, str] | None = None
    best_pair: tuple[KvkScenario, KvkScenario] | None = None
    for first_index in range(len(formats)):
        for second_index in range(first_index + 1, len(formats)):
            for first in format_map[formats[first_index]]:
                for second in format_map[formats[second_index]]:
                    ratio = difflib.SequenceMatcher(None, compact_name(first.stem), compact_name(second.stem)).ratio()
                    key = (ratio, first.stem, second.stem)
                    if best_key is None or key > best_key:
                        best_key = key
                        best_pair = (first, second)
    return best_pair


def print_cross_format_section(strict_names: set[str], kvk_scenarios: Sequence[KvkScenario], cache: dict[str, GeometrySummary]) -> None:
    """Compare same-map-stem KovaaKs scenario variants authored in different map formats."""
    groups: dict[str, dict[str, list[KvkScenario]]] = {}
    for scenario in kvk_scenarios:
        if compact_name(scenario.stem) not in strict_names or not scenario.map_name:
            continue
        map_stem = os.path.splitext(os.path.basename(scenario.map_name))[0].lower()
        groups.setdefault(map_stem, {}).setdefault(format_label(scenario), []).append(scenario)
    print("=== Cross-format check: strict-matched KvK variants sharing a MapName stem ===")
    printed = 0
    for map_stem in sorted(groups):
        format_map = groups[map_stem]
        if len(format_map) < 2:
            continue
        pair = choose_cross_format_pair(format_map)
        if pair is None:
            continue
        first, second = pair
        print(f"MapName stem '{map_stem}': [{format_label(first)}] '{first.stem}' vs [{format_label(second)}] '{second.stem}'")
        for scenario in (first, second):
            geo = load_kvk_geometry(scenario, cache)
            print(f"  {format_label(scenario)}: MapName={scenario.map_name or '-'} MapScale={fmt_scale(scenario.map_scale)}; {format_geo_brief(geo)}")
        printed += 1
    if not printed:
        print("  (no MapName stem shared across formats among strict variants)")
    print()


def bot_summary_text(geo: GeometrySummary) -> str:
    """Return a compact player/bot spawn metric description for a GeometrySummary."""
    span = bot_span(geo)
    distance = player_bot_distance(geo)
    return f"bots n={len(geo.bot_positions)} span={fmt_float(span)} player->centroid={fmt_float(distance)}"


def format_dims_ratio(dims_ratio: tuple[float | None, float | None, float | None] | None) -> str:
    """Format three per-axis KvK/Aimbeast dimension ratios as X/Y/Z."""
    if dims_ratio is None:
        return "-/-/-"
    return "/".join(fmt_ratio(value) for value in dims_ratio)


def format_spread(pair: PairMetrics) -> str:
    """Format ratio spread with a uniform-scale verdict."""
    spread = ratio_spread(pair)
    if spread is None:
        return "-"
    verdict = "yes" if is_uniform_pair(pair) else "no"
    return f"{spread:.2f} ({verdict})"


def print_geometry_table(pairs: Sequence[PairMetrics]) -> None:
    """Print the compact per-pair geometry comparison table."""
    headers = [
        "Aimbeast map",
        "Aim scenario",
        "KvK representative",
        "KvK fmt",
        "MapScale K/A",
        "solid dims K/A X/Y/Z",
        "dist K/A",
        "bot span K/A",
        "spread (uniform<=1.10)",
    ]
    rows: list[list[str]] = []
    for pair in pairs:
        aim_scale = fmt_scale(pair.aim_scenario.map_scale)
        kvk_scale = fmt_scale(pair.match.kvk.map_scale)
        rows.append(
            [
                clip_text(os.path.basename(pair.aim_map_path), 24),
                clip_text(pair.aim_scenario.stem, 26),
                clip_text(pair.match.kvk_stem, 30),
                format_label(pair.match.kvk),
                f"{kvk_scale}/{aim_scale}",
                format_dims_ratio(pair.dims_ratio),
                fmt_ratio(pair.dist_ratio),
                fmt_ratio(pair.span_ratio),
                format_spread(pair),
            ]
        )
    print_table(headers, rows)


def print_pair_detail(pair: PairMetrics) -> None:
    """Print the full geometry detail block for one matched Aimbeast/KovaaKs map pair."""
    kvk = pair.match.kvk
    print(
        f"[Aimbeast {os.path.basename(pair.aim_map_path)}] <-> [KovaaKs {kvk.stem}]"
        f" | match {pair.match.tier} J={pair.match.jaccard:.2f} R={pair.match.ratio:.2f} label='{pair.match.matched_label}'"
        f" | aim scenario '{pair.aim_scenario.stem}' MapScale={fmt_scale(pair.aim_scenario.map_scale)}"
    )
    print(
        f"  KvK scenario metadata: {format_label(kvk)}, MapName={kvk.map_name or '-'}, MapScale={fmt_scale(kvk.map_scale)},"
        f" PlayerTeam={kvk.player_team}, BotTeams={kvk.bot_teams}"
    )
    print(f"  Aimbeast geometry: solids {format_bbox(pair.aim_geo.solids_bbox)}; {geometry_counts_text(pair.aim_geo)}")
    print(
        f"    player {tuple(round(v, 1) for v in pair.aim_geo.player_pos) if pair.aim_geo.player_pos else None} yaw={fmt_float(pair.aim_geo.player_yaw)};"
        f" {bot_summary_text(pair.aim_geo)}"
    )
    print(f"  KovaaKs geometry:  solids {format_bbox(pair.kvk_geo.solids_bbox)}; {geometry_counts_text(pair.kvk_geo)}")
    print(
        f"    player {tuple(round(v, 1) for v in pair.kvk_geo.player_pos) if pair.kvk_geo.player_pos else None} yaw={fmt_float(pair.kvk_geo.player_yaw)};"
        f" {bot_summary_text(pair.kvk_geo)}"
    )
    print(
        f"  Ratios KvK/Aimbeast: dims X/Y/Z={format_dims_ratio(pair.dims_ratio)}, dist={fmt_ratio(pair.dist_ratio)},"
        f" bot span={fmt_ratio(pair.span_ratio)}, spread={format_spread(pair)}"
    )


def aggregate_ratio_stats(pairs: Sequence[PairMetrics]) -> dict[str, dict[str, float | int | None]]:
    """Compute min, median and max for each ratio class and uniform-pair counts."""
    stats: dict[str, dict[str, float | int | None]] = {}
    groups = [("all", pairs), ("strict", [pair for pair in pairs if pair.match.tier in ("exact", "subset")])]
    for group_name, group_pairs in groups:
        axis_values: list[list[float]] = [[], [], []]
        dist_values: list[float] = []
        span_values: list[float] = []
        for pair in group_pairs:
            if pair.dims_ratio is not None:
                for index, value in enumerate(pair.dims_ratio):
                    if value is not None:
                        axis_values[index].append(value)
            if pair.dist_ratio is not None:
                dist_values.append(pair.dist_ratio)
            if pair.span_ratio is not None:
                span_values.append(pair.span_ratio)
        group_stats: dict[str, float | int | None] = {
            "pairs": len(group_pairs),
            "uniform": sum(1 for pair in group_pairs if is_uniform_pair(pair)),
        }
        for label, values in (("dimX", axis_values[0]), ("dimY", axis_values[1]), ("dimZ", axis_values[2]), ("dist", dist_values), ("span", span_values)):
            group_stats[f"{label}_n"] = len(values)
            group_stats[f"{label}_min"] = min(values) if values else None
            group_stats[f"{label}_median"] = statistics.median(values) if values else None
            group_stats[f"{label}_max"] = max(values) if values else None
        stats[group_name] = group_stats
    return stats


def print_aggregate_section(pairs: Sequence[PairMetrics]) -> None:
    """Print aggregate ratio statistics and the uniform-scale pair count."""
    stats = aggregate_ratio_stats(pairs)
    print("=== Aggregate KvK/Aimbeast ratios ===")
    headers = ["group", "pairs", "uniform<=1.10", "solid dim X min/med/max", "solid dim Y min/med/max", "solid dim Z min/med/max", "dist min/med/max", "bot span min/med/max"]
    rows: list[list[str]] = []
    for group_name in ("strict", "all"):
        group = stats[group_name]
        rows.append(
            [
                group_name,
                str(group["pairs"]),
                str(group["uniform"]),
                f"{fmt_ratio(group['dimX_min'])}/{fmt_ratio(group['dimX_median'])}/{fmt_ratio(group['dimX_max'])}",
                f"{fmt_ratio(group['dimY_min'])}/{fmt_ratio(group['dimY_median'])}/{fmt_ratio(group['dimY_max'])}",
                f"{fmt_ratio(group['dimZ_min'])}/{fmt_ratio(group['dimZ_median'])}/{fmt_ratio(group['dimZ_max'])}",
                f"{fmt_ratio(group['dist_min'])}/{fmt_ratio(group['dist_median'])}/{fmt_ratio(group['dist_max'])}",
                f"{fmt_ratio(group['span_min'])}/{fmt_ratio(group['span_median'])}/{fmt_ratio(group['span_max'])}",
            ]
        )
    print_table(headers, rows)


def build_parser() -> argparse.ArgumentParser:
    """Build the command-line argument parser for the map scale-check script."""
    parser = argparse.ArgumentParser(description="Match KovaaKs/Reflex and Aimbeast scenario names and compare map geometry scale.")
    parser.add_argument("--fuzzy-threshold", type=float, default=DEFAULT_FUZZY_THRESHOLD, help="Minimum token Jaccard similarity for fuzzy scenario-name matches.")
    parser.add_argument("--max-details", type=int, default=0, help="Maximum geometry detail blocks to print (0 prints all).")
    return parser


def main(argv: Sequence[str] | None = None) -> int:
    """Run the scenario matching and geometry scale report."""
    args = build_parser().parse_args(argv)
    tested = self_test()
    print("porting_map_scale.py - KovaaKs/Reflex <-> Aimbeast map scale check")
    print(f"Rotation self-test: ok ({tested} FRotator/quaternion samples, 4 probe vectors each)")
    print()

    kvk_scenarios, missing = collect_kovaaks_scenarios()
    aim_scenario_files, aim_map_files = collect_aimbeast_files()
    aim_all = [parse_aim_scenario(path) for path in aim_scenario_files]
    aim_scenarios, aim_duplicates = dedupe_aim_scenarios(aim_all)
    map_lookup = build_map_lookup(aim_map_files)
    print_corpus_section(kvk_scenarios, aim_scenarios, aim_duplicates, aim_map_files, map_lookup, missing)

    label_index = build_kvk_label_index(kvk_scenarios)
    formats_by_stem = build_formats_by_stem(kvk_scenarios)
    aim_results: list[tuple[AimScenario, list[NameMatch]]] = []
    for aim in aim_scenarios:
        aim_results.append((aim, match_aim_scenario(aim, label_index, args.fuzzy_threshold)))

    table_headers = ["Aimbeast scenario", "Aimbeast map", "Tier", "J/R", "KovaaKs representative", "KvK format", "KvK MapName", "KvK scale", "names all/strict"]
    table_rows: list[list[str]] = []
    for aim, matches in aim_results:
        if not matches:
            table_rows.append([clip_text(aim.stem, 36), clip_text(aim.map_name or "-", 24), "-", "-", "-", "-", "-", fmt_scale(aim.map_scale), "0/0"])
            continue
        rep = matches[0]
        strict_count = sum(1 for match in matches if match.tier in ("exact", "subset"))
        table_rows.append(
            [
                clip_text(aim.stem, 36),
                clip_text(aim.map_name or "-", 24),
                rep.tier,
                f"{rep.jaccard:.2f}/{rep.ratio:.2f}",
                clip_text(rep.kvk.stem, 32),
                format_label(rep.kvk),
                clip_text(rep.kvk.map_name or "-", 28),
                fmt_scale(rep.kvk.map_scale),
                f"{len(matches)}/{strict_count}",
            ]
        )
    print("=== Scenario name matches (best KovaaKs representative per Aimbeast scenario) ===")
    print_table(table_headers, table_rows)
    print()

    matched_aim = [(aim, matches) for aim, matches in aim_results if matches]
    tier_counts = Counter(matches[0].tier for _, matches in matched_aim)
    rep_format_counts = Counter(format_label(matches[0].kvk) for _, matches in matched_aim)
    strict_names = {compact_name(match.kvk_stem) for _, matches in aim_results for match in matches if match.tier in ("exact", "subset")}
    fuzzy_rep_names = {compact_name(matches[0].kvk_stem) for _, matches in matched_aim if matches[0].tier == "fuzzy"}
    all_matched_names = {compact_name(match.kvk_stem) for _, matches in aim_results for match in matches}
    print(
        f"Match summary: {len(aim_scenarios)} Aimbeast names, {len(matched_aim)} matched"
        f" (exact={tier_counts.get('exact', 0)}, subset={tier_counts.get('subset', 0)}, fuzzy={tier_counts.get('fuzzy', 0)}),"
        f" {len(aim_scenarios) - len(matched_aim)} unmatched"
    )
    print(f"Representative KovaaKs formats: " + ", ".join(f"{fmt}={rep_format_counts[fmt]}" for fmt in sorted(rep_format_counts)))
    print(f"Strict-match union formats (exact+subset): {format_presence(formats_by_stem, strict_names)}")
    print(f"All-match union formats (exact+subset+fuzzy): {format_presence(formats_by_stem, all_matched_names)}")
    print("Strict variant formats per Aimbeast scenario with more than one strict-matched name:")
    variant_lines = 0
    for aim, matches in aim_results:
        strict_matches = [match for match in matches if match.tier in ("exact", "subset")]
        if len(strict_matches) > 1:
            names = {compact_name(match.kvk_stem) for match in strict_matches}
            print(f"  {aim.stem}: {format_presence(formats_by_stem, names)}")
            variant_lines += 1
    if variant_lines == 0:
        print("  (none)")
    print()

    kvk_geo_cache: dict[str, GeometrySummary] = {}
    print_cross_format_section(strict_names, kvk_scenarios, kvk_geo_cache)

    aim_geo_cache: dict[str, AimMap] = {}
    pairs: list[PairMetrics] = []
    unresolved_maps: list[AimScenario] = []
    best_for_map: dict[str, tuple[AimScenario, NameMatch, str]] = {}
    for aim, matches in matched_aim:
        map_path = resolve_aim_map_path(aim, map_lookup)
        if map_path is None:
            unresolved_maps.append(aim)
            continue
        key = os.path.normcase(os.path.abspath(map_path))
        candidate = (aim, matches[0], map_path)
        if choose_better_aim_pair(candidate, best_for_map.get(key)):
            best_for_map[key] = candidate
    for key in sorted(best_for_map, key=lambda item: os.path.basename(best_for_map[item][2]).lower()):
        aim, match, map_path = best_for_map[key]
        if map_path not in aim_geo_cache:
            aim_geo_cache[map_path] = parse_aimbeast_map(map_path)
        aim_geo = summarize_aim_geometry(aim_geo_cache[map_path])
        kvk = match.kvk
        kvk_geo = load_kvk_geometry(kvk, kvk_geo_cache)
        pairs.append(measure_pair(map_path, aim, aim_geo, match, kvk_geo))

    unique_map_count = len(best_for_map)
    print(f"=== Geometry comparison (UE cm; ratios are KovaaKs/Aimbeast) ===")
    print(f"Unique Aimbeast maps with a matched scenario: {unique_map_count}; unresolved map references: {len(unresolved_maps)}")
    print_geometry_table(pairs)
    print()

    print("=== Pair geometry details ===")
    details = pairs if args.max_details <= 0 else pairs[: args.max_details]
    for index, pair in enumerate(details):
        if index:
            print()
        print_pair_detail(pair)
    print()

    print_aggregate_section(pairs)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
