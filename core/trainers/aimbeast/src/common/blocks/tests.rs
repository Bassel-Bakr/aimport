//! Tests for the blocks.

use std::f64::consts::SQRT_2;

use super::*;
use crate::map::build::build;

/// The lowest corner of a block depends on its turn and its shape. Half a box has none where
/// the other half would be, and a thin block is not thicker than it is.
#[test]
fn lowest_corners_are_found() {
    let wedge = [[-0.5, -0.5], [0.5, -0.5], [-0.5, 0.5]];
    let wedge = wedge.map(|[x, y]| [-0.5, 0.5].map(|z| Point::new(x, y, z)));
    let wedge = Shape::Convex(wedge.concat());
    for (shape, height, degrees, depth) in [
        (Shape::Box, 100.0, [0.0, 0.0, 0.0], 50.0),
        (Shape::Box, 0.1, [0.0, 0.0, 30.0], 0.05),
        (Shape::Box, 100.0, [45.0, 0.0, 0.0], 50.0 * SQRT_2),
        (Shape::Box, 100.0, [0.0, 45.0, 0.0], 50.0 * SQRT_2),
        (Shape::Box, 100.0, [180.0, 0.0, 0.0], 50.0),
        (Shape::Ball, 100.0, [0.0, 0.0, 0.0], 50.0),
        (Shape::Cone, 100.0, [180.0, 0.0, 0.0], 50.0),
        (wedge.clone(), 100.0, [90.0, 0.0, 45.0], 0.0),
        (wedge, 100.0, [-90.0, 0.0, 45.0], 50.0 * SQRT_2),
    ] {
        let [roll, pitch, yaw] = degrees;
        let turn = Rotation::from_degrees(roll, pitch, 0.0);
        let solid = Solid {
            shape,
            position: Point::new(300.0, -200.0, 1000.0),
            rotation: turn.after(Rotation::from_degrees(0.0, 0.0, yaw)),
            size: Point::new(100.0, 100.0, height),
            surface: Surface::Wall,
        };
        let heights = build(&solid).into_iter().map(|block| block.lowest());
        let lowest = heights.fold(f64::INFINITY, f64::min);
        assert!(
            (1000.0 - lowest - depth).abs() < 1e-6,
            "{solid:?}: {lowest}"
        );
    }
}
