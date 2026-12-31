//! Tests of where a body comes to rest. The numbers are those of the steps of the game (0x142b36920, 0x142b2d710 and 0x142b742c0).

use super::*;
use crate::samples::map;
use contracts::scenario::profiles::{Flight, Whole};

/// The radius of the body.
const RADIUS: f64 = 30.0;

/// Half of its height.
const HALF: f64 = 85.0;

/// Returns how high the feet of a body are above a floor in the end that begins at a height, with a gravity and a height of steps.
fn feet(start: f64, gravity: f64, step_height: f64, flight: Option<Flight>) -> f64 {
    let map = map(&[]);
    let middle = Point::new(0.0, 0.0, start + HALF);
    let movement = Movement {
        gravity,
        step_height,
        steepest_slope: 45.0,
        flight,
        ..Movement::default()
    };
    let body = Capsule::upright(middle, [RADIUS, HALF]);
    rest(body, &movement, &Obstacles::of(&map)).z - HALF
}

/// Checks where the feet are in the end.
fn assert_feet(found: f64, wanted: f64) {
    assert!((found - wanted).abs() < 1e-3, "{found} instead of {wanted}");
}

/// Without gravity, a floor up to 77.4 cm below the feet carries a body that can step up 75 cm, and one that is farther away does not.
#[test]
fn steps_reach_a_floor_without_gravity() {
    for (start, wanted) in [
        (30.0, 2.15),
        (70.0, 2.15),
        (77.39, 2.15),
        (77.41, 77.41),
        (200.0, 200.0),
    ] {
        assert_feet(feet(start, 0.0, 75.0, None), wanted);
    }
}

/// Who cannot step still finds a floor up to 2.4 cm below, and hangs anywhere above that. What hangs 1.9 to 2.4 cm above a floor stays there.
#[test]
fn feet_without_steps_hang() {
    for (start, wanted) in [(2.0, 2.0), (1.0, 2.15), (3.0, 3.0), (30.0, 30.0)] {
        assert_feet(feet(start, 0.0, 0.0, None), wanted);
    }
}

/// With gravity, everybody gets to the floor, however far it is.
#[test]
fn gravity_leads_to_the_floor() {
    for start in [30.0, 200.0, 800.0] {
        let found = feet(start, 800.0, 0.0, None);
        assert!((1.9..=2.4).contains(&found), "{found}");
    }
}

/// A body in a floor gets out of it. Its first step ends 32.275 cm above the floor, because the way out counts twice there, up to the radius. A lower step finds
/// no floor from there, so that the body hangs in the air for good if nothing pulls it down.
#[test]
fn bodies_get_out_of_a_floor() {
    for start in [-30.0, -70.0] {
        assert_feet(feet(start, 0.0, 75.0, None), 2.15);
        assert_feet(feet(start, 0.0, 0.0, None), 32.275);
    }
}

/// Who flies along the view stays in the air. Somebody whose keys alone lead up and down begins by walking.
#[test]
fn only_flights_along_the_view_stay() {
    let keys = Flight::default();
    let view = Flight {
        whole: Some(Whole {
            friction: 0.0,
            braking: 0.0,
            gain: 0.0,
        }),
        ..keys
    };
    assert_feet(feet(30.0, 0.0, 75.0, Some(view)), 30.0);
    assert_feet(feet(30.0, 0.0, 75.0, Some(keys)), 2.15);
}
