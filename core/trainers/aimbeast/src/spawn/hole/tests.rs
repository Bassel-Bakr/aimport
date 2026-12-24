//! Tests for the space of the player.

use super::*;
use crate::common::blocks::build;
use crate::spawn::hole::cut;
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
