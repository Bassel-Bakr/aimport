//! Tests for the shapes of the meshes.

use super::*;
use crate::KOVAAKS;
use crate::map::shells;

use contracts::scenario::map::Map;
use geometry::mesh::Placement;
use geometry::solid::Surface;
use geometry::space::Rotation;
use physics::obstacles::Obstacles;

/// A point as shares of the brush's lengths from its origin, and the heights
/// between which the mesh is there.
type Heights = ([f64; 2], [f64; 2]);

/// Heights of nothing.
const NONE: [f64; 2] = [0.0, 0.0];

/// Some points of each mesh, which would differ if it were mirrored, turned
/// or moved.
const MESHES: [(&str, [Heights; 2]); 33] = [
    ("Cube", [([0.9, 0.1], [0.0, 1.0]), ([-0.1, 0.5], NONE)]),
    (
        "Ramp",
        [([0.5, 0.25], [0.0, 0.75]), ([0.5, 0.9], [0.0, 0.1])],
    ),
    (
        "HalfRamp",
        [([0.5, 0.4], [0.0, 1.0]), ([0.5, 0.75], [0.0, 0.5])],
    ),
    (
        "DiagonalRamp",
        [([0.5, 0.25], [0.5, 1.0]), ([0.5, 0.75], [0.0, 0.5])],
    ),
    (
        "DoubleRamp",
        [([0.25, 0.9], [0.0, 0.5]), ([-0.4, 0.1], [0.0, 0.2])],
    ),
    (
        "Trim",
        [([0.5, 0.2], [0.0, 0.5]), ([0.5, 0.4], [0.0, 0.35])],
    ),
    ("WedgeA", [([0.3, 0.1], [0.0, 1.0]), ([0.3, 0.9], NONE)]),
    ("WedgeB", [([0.6, 0.2], [0.0, 1.0]), ([0.6, 0.6], NONE)]),
    ("WedgeC", [([0.0, 0.5], [0.0, 0.5]), ([0.4, 0.2], NONE)]),
    ("WedgeD", [([0.1, 0.5], [0.0, 0.5]), ([0.8, 0.2], NONE)]),
    (
        "WedgeE",
        [([0.2, 0.5], [0.0, 0.5]), ([0.9, 0.2], [0.0, 0.1])],
    ),
    (
        "CornerA",
        [([0.2, 0.2], [0.0, 1.0]), ([0.75, 0.75], [0.0, 0.5])],
    ),
    (
        "CornerB",
        [([0.2, 0.5], [0.0, 0.5]), ([0.9, 0.2], [0.0, 0.1])],
    ),
    (
        "HalfDiagonalRamp",
        [([0.25, 0.25], [0.5, 1.0]), ([0.75, 0.75], [0.0, 0.5])],
    ),
    (
        "QuadPyramid",
        [([0.0, 0.25], [0.0, 0.5]), ([0.0, 0.0], [0.0, 1.0])],
    ),
    (
        "TruncatedPyramid",
        [([0.2, 0.0], [0.0, 1.0]), ([0.0, 0.375], [0.0, 0.5])],
    ),
    (
        "TriPyramid",
        [([0.166, 0.0], [0.0, 0.5]), ([-0.3, 0.4], NONE)],
    ),
    ("Cylinder", [([0.0, 0.0], [0.0, 1.0]), ([0.45, 0.45], NONE)]),
    ("Tube", [([0.2, 0.0], NONE), ([0.0, -0.4], [0.0, 1.0])]),
    (
        "Cone",
        [([0.25, 0.0], [0.0, 0.5]), ([0.0, -0.4], [0.0, 0.2])],
    ),
    ("Sphere", [([0.0, 0.0], [-0.5, 0.5]), ([0.45, 0.45], NONE)]),
    ("Torus", [([0.0, 0.0], NONE), ([0.4, 0.0], [-0.125, 0.125])]),
    (
        "Pipe",
        [([0.0, 0.45], [-0.125, 0.125]), ([0.0, -0.05], NONE)],
    ),
    ("Concave", [([0.1, 0.1], [0.0, 1.0]), ([0.6, 0.6], NONE)]),
    (
        "RampConcave",
        [([0.9, 0.2], [0.0, 0.4]), ([0.1, 0.8], [0.0, 0.02])],
    ),
    (
        "RampConvex",
        [([0.9, 0.6], [0.0, 0.8]), ([0.1, 0.8], [0.0, 0.6])],
    ),
    (
        "NarrowCapsule",
        [([0.0, 0.0], [-0.5, 0.5]), ([0.3, 0.0], NONE)],
    ),
    (
        "WideCapsule",
        [([0.0, 0.0], [-0.5, 0.5]), ([0.45, 0.45], NONE)],
    ),
    (
        "Dome",
        [([0.0, 0.0], [0.9, 1.0]), ([0.0, 0.95], [0.0, 0.297])],
    ),
    (
        "Hemisphere",
        [([0.0, 0.0], [0.0, 1.0]), ([-0.7, 0.0], [0.0, 0.707])],
    ),
    (
        "QuarterHemisphere",
        [([0.1, 0.05], [0.0, 0.95]), ([-0.1, 0.1], NONE)],
    ),
    (
        "StairsA",
        [([0.5, 0.1], [0.0, 0.167]), ([0.5, 0.9], [0.0, 1.0])],
    ),
    (
        "StairsB",
        [([0.5, 0.25], [0.25, 0.333]), ([0.5, 0.95], [0.95, 1.0])],
    ),
];

/// Returns the place of a brush with another length along each axis.
fn brush(rotation: Rotation) -> Placement {
    Placement {
        position: Point::new(1000.0, 2000.0, 300.0),
        rotation,
        scale: Point::new(2.0, 4.0, 1.0) * KOVAAKS.file_json.length,
    }
}

/// Places a mesh with another length along each axis.
fn place(mesh: &str, rotation: Rotation) -> Map {
    let brush = brush(rotation);
    let parts = parts(mesh).expect("the mesh is known");
    let solids = parts.iter().map(|part| part.place(&brush, Surface::Wall));
    Map {
        solids: solids.collect(),
        ..Map::default()
    }
}

/// Meshes have their slopes and round sides where the game has them, with
/// the pivot in the right place.
#[test]
fn meshes_have_the_right_shape() {
    for (mesh, points) in MESHES {
        let obstacles = Obstacles::of(&place(mesh, Rotation::default()));
        for ([x, y], expected) in points {
            let column = obstacles.column(1000.0 + 200.0 * x, 2000.0 + 400.0 * y);
            let found = column.first().map_or(NONE, |found| {
                [found.min, found.max].map(|height| (height - 300.0) / 100.0)
            });
            let is_near = (0..2).all(|end| (found[end] - expected[end]).abs() < 0.03);
            assert!(is_near, "{mesh} at {x} {y}: {found:?}");
        }
    }
}

/// The steps of a round staircase get smaller, and other meshes are unknown.
#[test]
fn round_stairs_are_known() {
    let obstacles = Obstacles::of(&place("StairsConvex", Rotation::default()));
    let top = |x, y| {
        obstacles
            .column(x, y)
            .first()
            .map(|found| found.max.round())
    };
    assert_eq!(top(1180.0, 2040.0), Some(317.0));
    assert_eq!(top(1010.0, 2020.0), Some(400.0));
    assert_eq!(parts("SomethingElse"), None);
}

/// A turned brush turns about the origin of its mesh, not about its middle.
#[test]
fn brushes_turn_about_their_origin() {
    let turned = Rotation::from_degrees(0.0, 0.0, 90.0);
    let obstacles = Obstacles::of(&place("Cube", turned));
    assert_eq!(obstacles.column(700.0, 2150.0).len(), 1);
    assert_eq!(obstacles.column(1100.0, 2150.0).len(), 0);
    assert_eq!(obstacles.column(700.0, 1950.0).len(), 0);
}

/// Flat brushes get a little thickness.
#[test]
fn flat_brushes_are_solid() {
    let brush = Placement {
        position: Point::default(),
        rotation: Rotation::default(),
        scale: Point::new(1.0, 0.0, 2.0) * KOVAAKS.file_json.length,
    };
    let solid = parts("Cube").expect("a cube is known")[0].place(&brush, Surface::Wall);
    assert_eq!(solid.size, Point::new(100.0, 1.0, 200.0));
}

/// Meshes whose solids still have other sides than the game (docs/porting-followup.md, "Sides of the blocks"). `Dome` only has them elsewhere below its uppermost ring, which is one body without seams and so has to be flat inside. Whoever makes one of them the same takes it out here. No other one may come in without a reason there.
const COARSE: &[&str] = &[
    "Concave",
    "Dome",
    "Hemisphere",
    "Pipe180",
    "Pipe90",
    "QuarterHemisphere",
    "RampConcave",
    "RampConvex",
    "StairsConvex",
    "StairsSpiral",
    "Torus",
    "Trim90In",
    "Trim90Out",
    "WideCapsule",
];

/// The solids of a mesh end where the sides of the game's own mesh are, which `constants/kovaaks/shells.json` has from its files. Until 2026-12-30, a tube had 16 sides and not 32, so a curved wall stood up to 40 cm too far in the room, and the player of "Anti-Centering" was slower along it.
#[test]
fn walls_are_where_the_game_has_them() {
    const BESIDE: f64 = 0.3;
    KOVAAKS.load();
    let mut coarse: Vec<&str> = Vec::new();
    for mesh in names() {
        let brush = brush(Rotation::default());
        let Some(sides) = shells::of_mesh(mesh, &brush) else {
            continue;
        };
        let map = place(mesh, Rotation::default());
        let solids = Obstacles::of(&map);
        let is_beside = |side: &Vec<Point>| {
            let middle = side.iter().fold(Point::default(), |sum, it| sum + *it);
            let middle = middle * (1.0 / side.len() as f64);
            let out = (side[1] - side[0]).cross(side[2] - side[0]).unit() * BESIDE;
            solids.contains(middle + out) == solids.contains(middle - out)
        };
        if sides.iter().any(is_beside) {
            coarse.push(mesh);
        }
    }
    coarse.sort_unstable();
    coarse.dedup();
    assert_eq!(
        coarse, COARSE,
        "BLOCKED: the solids of these meshes are not where the game has their sides. Measure them in the game's files (constants/kovaaks/shells.json) and give the solid the same sides, do not choose a number of sides. If the other game has no such block, write the reason into docs/porting-followup.md and the name into COARSE."
    );
}
