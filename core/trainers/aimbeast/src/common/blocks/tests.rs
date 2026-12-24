//! Tests for the blocks.

use super::*;
use physics::obstacles::Obstacles;

/// Builds an invisible cube.
fn cube(position: Point, length: f64, yaw: f64) -> Solid {
    Solid {
        shape: Shape::Box,
        position,
        rotation: Rotation::from_degrees(0.0, 0.0, yaw),
        size: Point::new(length, length, length),
        surface: Surface::CharacterClip,
    }
}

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

/// What is left around a hole fills the block except for the hole, whichever way it is turned.
/// A hole next to it changes nothing.
#[test]
fn blocks_are_cut() {
    for (yaw, hole, count, volume) in [
        (0.0, [0.0, 0.0, 0.0], 6, 1e6 - 8e3),
        (90.0, [0.0, 0.0, 0.0], 6, 1e6 - 8e3),
        (45.0, [0.0, 0.0, 0.0], 6, 1e6 - 16e3),
        (0.0, [45.0, 0.0, 0.0], 5, 1e6 - 6e3),
        (90.0, [45.0, 0.0, 50.0], 4, 1e6 - 3e3),
        (0.0, [70.0, 0.0, 0.0], 1, 1e6),
    ] {
        let middle = Point::new(300.0, -200.0, 50.0);
        let block = build(&cube(middle, 100.0, yaw)).remove(0);
        let hole = cube(middle + Point::from(hole), 20.0, 0.0);
        let parts = cut(&block, &hole).into_iter();
        let parts: Vec<_> = parts.map(|part| INVISIBLE.solid(&part)).collect();
        let sizes = parts.iter().map(|part| part.size.axes());
        let sum: f64 = sizes.map(|size| size.iter().product::<f64>()).sum();
        let name = format!("{yaw} {:?}", hole.position);
        assert_eq!(parts.len(), count, "{name}");
        assert!((sum - volume).abs() < 1.0, "{name}: {sum}");
        assert!(!Obstacles::new(&parts).contains(hole.position), "{name}");
    }
}
