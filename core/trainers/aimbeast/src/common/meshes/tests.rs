//! Tests for the shapes of the blocks.

use super::*;
use crate::AIMBEAST;
use crate::map::build::build;
use contracts::scenario::map::Map;
use geometry::mesh::Placement;
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::{Rotation, bounds};
use physics::obstacles::Obstacles;

/// A point next to the origin, and the heights between which the block is
/// there.
type Heights = ([f64; 2], [f64; 2]);

/// Heights of nothing.
const NONE: [f64; 2] = [0.0, 0.0];

/// Some points of blocks, which would differ if they were mirrored, turned
/// or moved.
const BLOCKS: [(&str, [Heights; 2]); 20] = [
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
        "SM_Platform_8x8_R_Out",
        [([80.0, -80.0], [0.0, 100.0]), ([400.0, -400.0], NONE)],
    ),
    (
        "SM_Platform_8x8_R_In",
        [([400.0, -400.0], [0.0, 100.0]), ([760.0, -760.0], NONE)],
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
        [([100.0, 0.0], [0.0, 67.9]), ([0.0, -185.0], [0.0, 125.0])],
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
        Shape::Tube(AIMBEAST.common_blocks.hole),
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
