//! Tests for the ways out of solids.

use super::*;
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::Rotation;

/// A capsule touches a box only where its round body reaches it, and moves out over the nearest
/// side.
#[test]
fn capsules_move_out_of_boxes() {
    let solid = Solid {
        shape: Shape::Box,
        position: Point::default(),
        rotation: Rotation::default(),
        size: Point::new(200.0, 200.0, 200.0),
        surface: Surface::Wall,
    };
    let obstacles = Obstacles::new([&solid]);
    for (middle, expected) in [
        ([120.0, 0.0, 0.0], Some([10.0, 0.0, 0.0])),
        ([129.5, 0.0, 0.0], None),
        ([125.0, 125.0, 0.0], None),
        ([120.0, 120.0, 0.0], Some([10.0, 0.0, 0.0])),
        ([0.0, 0.0, 150.0], Some([0.0, 0.0, 10.0])),
        ([0.0, 0.0, 160.0], None),
    ] {
        let capsule = Capsule {
            middle: Point::from(middle),
            radius: 30.0,
            half: 60.0,
        };
        let found = obstacles.ways_out(&capsule);
        let expected = Vec::from_iter(expected.map(Point::from));
        assert_eq!(found.len(), expected.len(), "{middle:?}: {found:?}");
        let lengths = [&found, &expected].map(|ways| ways.first().map(|way| way.length()));
        let [found, expected] = lengths.map(Option::unwrap_or_default);
        assert!((found - expected).abs() < 1e-9, "{middle:?}");
    }
}
