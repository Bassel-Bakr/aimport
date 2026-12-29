//! Tests of the ways of blinks. Their rules are tested by the game that has them, and the moves by the tests of bots.

use super::*;

/// A blink is turned around the first axis of the map, so one along that axis stays level, and one along the second axis
/// leads up. What it ends higher comes on top.
#[test]
fn blinks_are_turned_around_an_axis_of_the_map() {
    let aim = Aim {
        level: [0.0, 1.0],
        tilt: 90.0,
        way: 500.0,
        lift: 20.0,
    };
    let is_at = |found: Point, expected: [f64; 3]| {
        assert!((found - Point::from(expected)).length() < 1e-9, "{found:?}");
    };
    is_at(aim.turned(Point::new(1.0, 0.0, 0.0)), [500.0, 0.0, 20.0]);
    is_at(aim.turned(Point::new(0.0, 1.0, 0.0)), [0.0, 0.0, 520.0]);
    is_at(aim.turned(Point::new(0.0, -1.0, 0.0)), [0.0, 0.0, -480.0]);
}
