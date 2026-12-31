//! Tests of the box in which there is nothing.

use super::Clearing;
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::{Point, Rotation};
use physics::PHYSICS;
use physics::obstacles::Obstacles;

/// Returns a line from one place to the side.
fn line(from: f64, length: f64) -> [[Point; 2]; 1] {
    let at = |x: f64| Point::new(x, 0.0, 0.0);
    [[at(from), at(from + length)]]
}

/// Lines are clear while nothing is in the box around them, and it only says so of lines on which there really is nothing.
#[test]
fn only_lines_without_anything_are_clear() {
    PHYSICS.load();
    let wall = Solid {
        shape: Shape::Box,
        position: Point::new(500.0, 0.0, 0.0),
        rotation: Rotation::default(),
        size: Point::new(20.0, 400.0, 400.0),
        surface: Surface::Wall,
    };
    let obstacles = Obstacles::new([&wall]);
    let mut clearing = Clearing::default();
    for step in 0..500 {
        let from = f64::from(step);
        let lines = line(from, 100.0);
        let is_clear = clearing.is_clear(&lines, 30.0, &obstacles);
        let found = obstacles.way_within(lines[0][0], Point::new(1.0, 0.0, 0.0), 100.0);
        assert!(!is_clear || found.is_none(), "at {from}");
        assert!(is_clear || from > 300.0, "at {from}");
    }
}

/// Without lines, there is nothing to find.
#[test]
fn no_lines_are_clear() {
    PHYSICS.load();
    let obstacles = Obstacles::new([]);
    assert!(Clearing::default().is_clear(&[], 1.0, &obstacles));
}
