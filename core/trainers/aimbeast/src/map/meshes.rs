//! The shapes of the blocks of the map editor, measured in the game's own
//! meshes in centimetres. Blocks mostly go forward and to the left from their
//! origin.

use std::f64::consts::FRAC_PI_2;

use super::blocks::HOLE;
use crate::model::mesh::{Axis, Part};
use crate::model::solid::Shape;
use crate::model::space::Point;

/// Width in centimetres of every rim.
const RIM: f64 = 25.0;

/// Share of the width of a large round block that is inside its rim.
const INSIDE: f64 = 0.875;

/// Share of the width of a ring that is empty.
const RING_HOLE: f64 = 0.6;

/// Number of flat sides that stand for a quarter of a circle.
const SIDES: u32 = 8;

/// Start of the names of blocks with uneven ground.
const TERRAIN: &str = "SM_Terrain_4x4_";

/// The only ring.
const RING: &str = "SM_Torus_2x2";

/// Tells whether the parts of a block are not quite the same as the block.
pub(super) fn is_simplified(kind: &str) -> bool {
    kind == RING || kind.starts_with(TERRAIN)
}

/// Returns the parts of a block, or nothing if its shape is not known.
pub(super) fn parts(kind: &str) -> Option<Vec<Part>> {
    let single = match kind {
        "SM_Cube_1x1" | "Invisible_Block" => cuboid([100.0, 100.0, 100.0]),
        "SM_Platform_4x4" => cuboid([400.0, 400.0, 100.0]),
        "SM_Wall_1x4" => cuboid([100.0, 100.0, 400.0]),
        "SM_Wall_2x4" => cuboid([100.0, 200.0, 400.0]),
        "SM_Wall_4x4" => cuboid([100.0, 400.0, 400.0]),
        "SM_Angle_1x1_A" => upright_wedge(100.0, 100.0),
        "SM_Angle_2x2" => upright_wedge(200.0, 100.0),
        "SM_Angle_4x4" => upright_wedge(400.0, 100.0),
        "SM_Wall_Corner_1x4" => upright_wedge(100.0, 400.0),
        "SM_Angle_1x1_B" => ramp(),
        "SM_Angle_1x1_C" => Part::convex(&[
            Point::new(0.0, -100.0, 0.0),
            Point::new(0.0, 0.0, 0.0),
            Point::new(0.0, 0.0, 100.0),
            Point::new(100.0, 0.0, 0.0),
        ]),
        "SM_Angle_1x1_D" => quarter_cone(),
        "SM_Angle_1x1_E" => cut_cube(),
        "SM_Cube_1x1_P" => spire(100.0),
        "SM_Platform_2x2_P" => spire(200.0),
        "SM_Platform_4x4_P" => spire(400.0),
        "SM_Platform_2x2_R_Out" => quarter(Shape::Quarter, 200.0),
        "SM_Platform_4x4_R_Out" => quarter(Shape::Quarter, 400.0),
        "SM_Platform_8x8_R_Out" => quarter(Shape::Quarter, 800.0),
        "SM_Platform_2x2_R_In" => quarter(Shape::Cove, 200.0),
        "SM_Platform_4x4_R_In" => quarter(Shape::Cove, 400.0),
        "SM_Platform_8x8_R_In" => quarter(Shape::Cove, 800.0),
        "SM_Cylinder_2x2" => Part::round(Shape::Cylinder, 100.0, 0.0, 100.0),
        "SM_Cylinder_4x4_A" => Part::round(Shape::Cylinder, 200.0, 0.0, 100.0),
        "SM_Tube_2x2" => Part::round(Shape::Tube(HOLE), 100.0, 0.0, 100.0),
        "SM_Sphere_2x2" => Part::round(Shape::Ball, 100.0, -100.0, 100.0),
        RING => Part::round(Shape::Tube(RING_HOLE), 125.0, -25.0, 25.0),
        _ if is_simplified(kind) => cuboid([400.0, 400.0, 100.0]),
        _ => return composed(kind),
    };
    Some(vec![single])
}

/// Returns the parts of a block that is no single shape.
fn composed(kind: &str) -> Option<Vec<Part>> {
    let rim = |bottom| Part::round(Shape::Tube(INSIDE), 200.0, bottom, 125.0);
    let floor = |top| Part::round(Shape::Cylinder, 200.0, 0.0, top);
    Some(match kind {
        "SM_Platform_2x2_H" => frame(200.0, 0.0, 100.0),
        "SM_Platform_4x4_Border" => {
            let mut parts = frame(400.0, 100.0, 125.0);
            parts.push(cuboid([400.0, 400.0, 100.0]));
            parts
        }
        "SM_Cylinder_4x4_B" => vec![floor(100.0), rim(100.0)],
        "SM_Cylinder_4x4_C" => vec![floor(25.0), rim(25.0)],
        "SM_Cylinder_4x4_D" => {
            let cone = Part::round(Shape::Cone, 175.0, 100.0, 200.0);
            vec![floor(100.0), rim(100.0), cone]
        }
        _ => return None,
    })
}

/// Builds a box with a length in each direction.
fn cuboid([length, width, height]: [f64; 3]) -> Part {
    Part::new(Shape::Box, [0.0, -width, 0.0], [length, 0.0, height])
}

/// Builds half a box, which is cut upright between two corners. The right angle
/// is at the origin.
fn upright_wedge(length: f64, height: f64) -> Part {
    let outline = [[0.0, 0.0], [length, 0.0], [0.0, -length]];
    Part::extruded(Axis::Z, [0.0, height], &outline)
}

/// Builds a ramp that is high at its origin.
fn ramp() -> Part {
    let outline = [[0.0, 0.0], [100.0, 0.0], [0.0, 100.0]];
    Part::extruded(Axis::Y, [-100.0, 0.0], &outline)
}

/// Builds a quarter of a cone, with its axis at the origin.
fn quarter_cone() -> Part {
    let arc = (0..=SIDES).map(|side| {
        let (sin, cos) = (FRAC_PI_2 * f64::from(side) / f64::from(SIDES)).sin_cos();
        Point::new(100.0 * cos, -100.0 * sin, 0.0)
    });
    let axis = [0.0, 100.0].map(|height| Point::new(0.0, 0.0, height));
    Part::convex(&arc.chain(axis).collect::<Vec<_>>())
}

/// Returns the corners of a square block that is 100 cm high.
fn corners(length: f64) -> Vec<Point> {
    let sides = [0.0, length].into_iter();
    let outline = sides.flat_map(|x| [0.0, -length].map(|y| (x, y)));
    let corners = outline.flat_map(|(x, y)| [0.0, 100.0].map(|z| Point::new(x, y, z)));
    corners.collect()
}

/// Builds a cube without its highest corner forward and to the left.
fn cut_cube() -> Part {
    let mut corners = corners(100.0);
    corners.retain(|corner| *corner != Point::new(100.0, -100.0, 100.0));
    Part::convex(&corners)
}

/// Builds a square block with a pyramid on top that is as high as the block.
fn spire(length: f64) -> Part {
    let mut corners = corners(length);
    corners.push(Point::new(length / 2.0, -length / 2.0, 200.0));
    Part::convex(&corners)
}

/// Builds a part of a round block, with the axis or the full corner at the
/// origin.
fn quarter(shape: Shape, length: f64) -> Part {
    let part = Part::new(shape, [0.0, -length, 0.0], [length, 0.0, 100.0]);
    part.turned([Axis::Left, Axis::X, Axis::Z])
}

/// Builds the rim of a square between two heights.
fn frame(length: f64, bottom: f64, top: f64) -> Vec<Part> {
    let side =
        |x: [f64; 2], y: [f64; 2]| Part::new(Shape::Box, [x[0], -y[1], bottom], [x[1], -y[0], top]);
    let ends = [[0.0, RIM], [length - RIM, length]];
    let inside = [RIM, length - RIM];
    vec![
        side(ends[0], [0.0, length]),
        side(ends[1], [0.0, length]),
        side(inside, ends[0]),
        side(inside, ends[1]),
    ]
}

/// Tests for the shapes of the blocks.
#[cfg(test)]
mod tests {
    use super::super::blocks::build;
    use super::*;
    use crate::model::map::Map;
    use crate::model::mesh::Placement;
    use crate::model::solid::{Solid, Surface};
    use crate::model::space::{Rotation, bounds};
    use crate::obstacles::Obstacles;

    /// A point next to the origin, and the heights between which the block is
    /// there.
    type Heights = ([f64; 2], [f64; 2]);

    /// Heights of nothing.
    const NONE: [f64; 2] = [0.0, 0.0];

    /// Some points of blocks, which would differ if they were mirrored, turned
    /// or moved.
    const BLOCKS: [(&str, [Heights; 2]); 18] = [
        (
            "SM_Wall_4x4",
            [([90.0, -390.0], [0.0, 400.0]), ([110.0, -10.0], NONE)],
        ),
        (
            "SM_Wall_2x4",
            [([90.0, -190.0], [0.0, 400.0]), ([90.0, 10.0], NONE)],
        ),
        (
            "SM_Angle_2x2",
            [([150.0, -30.0], [0.0, 100.0]), ([150.0, -70.0], NONE)],
        ),
        (
            "SM_Angle_1x1_B",
            [([25.0, -90.0], [0.0, 75.0]), ([75.0, -10.0], [0.0, 25.0])],
        ),
        (
            "SM_Angle_1x1_C",
            [([25.0, -25.0], [0.0, 50.0]), ([75.0, -75.0], NONE)],
        ),
        (
            "SM_Angle_1x1_D",
            [([50.0, 0.0], [0.0, 50.0]), ([80.0, -80.0], NONE)],
        ),
        (
            "SM_Angle_1x1_E",
            [([75.0, -75.0], [0.0, 50.0]), ([25.0, -25.0], [0.0, 100.0])],
        ),
        (
            "SM_Platform_2x2_P",
            [
                ([100.0, -100.0], [0.0, 200.0]),
                ([50.0, -100.0], [0.0, 150.0]),
            ],
        ),
        (
            "SM_Platform_2x2_R_Out",
            [([130.0, -130.0], [0.0, 100.0]), ([190.0, -190.0], NONE)],
        ),
        (
            "SM_Platform_2x2_R_In",
            [([20.0, -20.0], [0.0, 100.0]), ([150.0, -150.0], NONE)],
        ),
        (
            "SM_Platform_2x2_H",
            [([100.0, -100.0], NONE), ([100.0, -190.0], [0.0, 100.0])],
        ),
        (
            "SM_Platform_4x4_Border",
            [
                ([200.0, -200.0], [0.0, 100.0]),
                ([390.0, -200.0], [0.0, 125.0]),
            ],
        ),
        (
            "SM_Cylinder_2x2",
            [([-60.0, 60.0], [0.0, 100.0]), ([90.0, 90.0], NONE)],
        ),
        (
            "SM_Cylinder_4x4_C",
            [([0.0, 0.0], [0.0, 25.0]), ([0.0, -185.0], [0.0, 125.0])],
        ),
        (
            "SM_Cylinder_4x4_D",
            [([0.0, 0.0], [0.0, 200.0]), ([160.0, 0.0], [0.0, 108.6])],
        ),
        (
            "SM_Tube_2x2",
            [([0.0, 0.0], NONE), ([0.0, 85.0], [0.0, 100.0])],
        ),
        (
            "SM_Sphere_2x2",
            [([0.0, 0.0], [-100.0, 100.0]), ([90.0, 90.0], NONE)],
        ),
        (
            "SM_Torus_2x2",
            [([0.0, 0.0], NONE), ([0.0, 100.0], [-25.0, 25.0])],
        ),
    ];

    /// Places the parts of a block.
    fn place(kind: &str, place: &Placement) -> Vec<Solid> {
        let parts = parts(kind).expect("the block is known");
        let solids = parts.iter().map(|part| part.place(place, Surface::Wall));
        solids.collect()
    }

    /// Blocks have their slopes and round sides where the game has them.
    #[test]
    fn blocks_have_the_right_shape() {
        for (kind, points) in BLOCKS {
            let origin = Placement {
                position: Point::default(),
                rotation: Rotation::default(),
                scale: Point::new(1.0, 1.0, 1.0),
            };
            let map = Map {
                solids: place(kind, &origin),
                ..Map::default()
            };
            let obstacles = Obstacles::of(&map);
            for ([x, y], expected) in points {
                let column = obstacles.column(x, y);
                let found = column.first().map_or(NONE, |found| [found.min, found.max]);
                let is_near = (0..2).all(|end| (found[end] - expected[end]).abs() < 4.0);
                assert!(is_near, "{kind} at {x} {y}: {found:?}");
            }
        }
        assert_eq!(parts("Kill_Block"), None);
    }

    /// Reading what was written gives a solid that fills the same space.
    #[test]
    fn written_solids_are_read_again() {
        let wedge = [[-0.5, -0.5], [0.5, -0.5], [-0.5, 0.5]];
        let wedge = wedge.map(|[x, y]| [-0.5, 0.5].map(|z| Point::new(x, y, z)));
        for shape in [
            Shape::Box,
            Shape::Cylinder,
            Shape::Ball,
            Shape::Cone,
            Shape::Quarter,
            Shape::Cove,
            Shape::Tube(HOLE),
            Shape::Convex(wedge.concat()),
        ] {
            let solid = Solid {
                shape,
                position: Point::new(1000.0, 200.0, 30.0),
                rotation: Rotation::from_degrees(10.0, 20.0, 30.0),
                size: Point::new(300.0, 200.0, 100.0),
                surface: Surface::Wall,
            };
            let blocks = build(&solid).into_iter();
            let read = blocks.flat_map(|block| {
                let placement = Placement {
                    position: block.position,
                    rotation: block.rotation,
                    scale: block.scale,
                };
                place(block.kind, &placement)
            });
            let own = |solids: &[Solid]| {
                let corners: Vec<_> = solids.iter().flat_map(Solid::bodies).flatten().collect();
                let back = solid.rotation.inverse();
                let corners = corners
                    .iter()
                    .map(|corner| back.apply(*corner - solid.position));
                bounds(&corners.collect::<Vec<_>>())
            };
            let (low, high) = own(&read.collect::<Vec<_>>());
            let (expected_low, expected_high) = own(std::slice::from_ref(&solid));
            assert!((low - expected_low).length() < 1.0, "{solid:?} {low:?}");
            assert!((high - expected_high).length() < 1.0, "{solid:?} {high:?}");
        }
    }
}
