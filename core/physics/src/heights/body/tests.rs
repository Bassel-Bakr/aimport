//! Tests for body.

use super::{Body, Drive};
use crate::PHYSICS;
use geometry::maths::Maths;

/// Edges that are never reached.
const NO_EDGES: [f64; 2] = [f64::NEG_INFINITY, f64::INFINITY];

/// A jetpack that is off, and a pull down of 100 cm/s².
const FALL: Drive = Drive {
    pull: -100.0,
    thrust: 0.0,
    fastest: f64::INFINITY,
    braking: 0.0,
};

/// Lets a body start at a height with a speed, and moves it with the same drive to the end of
/// its run. It returns the pattern.
fn play(bounds: [f64; 2], terminal: f64, [height, speed]: [f64; 2], drive: &Drive) -> Vec<f32> {
    let mut pattern = Vec::new();
    let mut body = Body::new(bounds, terminal, height, &mut pattern);
    body.jump(speed);
    while body.time_left() > PHYSICS.heights_body.past {
        body.advance(drive, NO_EDGES, body.time_left());
    }
    pattern
}

/// Asserts that a pattern has the height that a function gives for each time.
#[track_caller]
fn assert_way(pattern: &[f32], height: impl Fn(f64) -> f64) {
    assert_eq!(pattern.len(), PHYSICS.clock.length);
    for (index, found) in pattern.iter().enumerate() {
        let time = index as f64 * PHYSICS.clock.step;
        let expected = height(time);
        let gap = (f64::from(*found) - expected).abs();
        assert!(gap < 0.01, "{found} instead of {expected} after {time} s");
    }
}

/// A body falls on a parabola until it lies on the floor, and one that rises comes back.
#[test]
fn free_falls_end_at_the_floor() {
    let found = play([50.0, 9000.0], f64::INFINITY, [5050.0, 0.0], &FALL);
    assert_way(&found, |time| (5050.0 - 50.0 * time * time).max(50.0));
    let found = play([0.0, 9000.0], f64::INFINITY, [0.0, 500.0], &FALL);
    assert_way(&found, |time| ((500.0 - 50.0 * time) * time).max(0.0));
}

/// A falling body gets no faster than its highest speed down.
#[test]
fn falls_have_a_highest_speed() {
    let found = play([0.0, 9000.0], 200.0, [8000.0, 0.0], &FALL);
    let way = |time: f64| {
        let gone = if time < 2.0 {
            50.0 * time * time
        } else {
            200.0 * time - 200.0
        };
        (8000.0 - gone).max(0.0)
    };
    assert_way(&found, way);
}

/// A jetpack lifts a body up to its top speed, and the body then stays below the ceiling.
#[test]
fn jetpacks_have_a_top_speed() {
    let drive = Drive {
        thrust: 300.0,
        fastest: 400.0,
        ..FALL
    };
    let found = play([0.0, 9000.0], f64::INFINITY, [0.0, 0.0], &drive);
    let way = |time: f64| {
        let gone = if time < 2.0 {
            100.0 * time * time
        } else {
            400.0 * time - 400.0
        };
        gone.min(9000.0)
    };
    assert_way(&found, way);
}

/// A body that something else has made faster than the top speed of its jetpack gets slower
/// until it has that speed, and from then on the jetpack holds it there.
#[test]
fn jetpacks_hold_faster_bodies_at_their_top_speed() {
    let drive = Drive {
        thrust: 300.0,
        fastest: 100.0,
        ..FALL
    };
    let found = play([0.0, 90_000.0], f64::INFINITY, [0.0, 500.0], &drive);
    let way = |time: f64| {
        if time < 4.0 {
            500.0 * time - 50.0 * time * time
        } else {
            1200.0 + 100.0 * (time - 4.0)
        }
    };
    assert_way(&found, way);
}

/// While a jetpack brakes a fall, the speed comes close to the one at which both are equal.
#[test]
fn jetpacks_brake_falls() {
    let drive = Drive {
        thrust: 50.0,
        braking: 5.0,
        ..FALL
    };
    let mut pattern = Vec::new();
    let mut body = Body::new([0.0, 9000.0], f64::INFINITY, 9000.0, &mut pattern);
    while body.time_left() > 50.0 {
        body.advance(&drive, NO_EDGES, 1.0);
    }
    assert!((body.speed + 10.0).abs() < 0.01, "{}", body.speed);
}

/// A body that turns around inside a zone leaves it with the speed with which it came, and is
/// exactly at an edge at each event.
#[test]
fn bodies_turn_around_inside_a_zone() {
    let mut pattern = Vec::new();
    let mut body = Body::new([0.0, 9000.0], f64::INFINITY, 1000.0, &mut pattern);
    let edges = [800.0, 9500.0];
    let fall = body.advance(&FALL, edges, 60.0);
    assert!((fall - 2.0).abs() < 1e-6, "{fall}");
    assert!((body.height - 800.0).abs() <= PHYSICS.heights_body.past && body.height < 800.0);
    let push = Drive {
        pull: 400.0,
        ..FALL
    };
    let turn = body.advance(&push, edges, 60.0);
    assert!((turn - 1.0).abs() < 1e-4, "{turn}");
    assert!((body.speed - 200.0).abs() < 1e-2, "{}", body.speed);
    assert!(body.height > 800.0);
}

/// Each run has its own heights, also if its last event ends after the last one.
#[test]
fn each_run_has_its_own_heights() {
    let mut pattern = Vec::new();
    for start in [1000.0, 2000.0] {
        let mut body = Body::new([0.0, 9000.0], f64::INFINITY, start, &mut pattern);
        while body.time_left() > PHYSICS.heights_body.past {
            body.advance(&FALL, NO_EDGES, 7.0);
        }
    }
    assert_eq!(pattern.len(), 2 * PHYSICS.clock.length);
    assert_eq!(
        [pattern[0], pattern[PHYSICS.clock.length]],
        [1000.0, 2000.0]
    );
}

/// A jetpack that is weaker than the pull and brakes a fall.
const WEAK: Drive = Drive {
    thrust: 40.0,
    braking: 0.5,
    ..FALL
};

/// Returns the way of a fall from rest that a jetpack brakes: the speed comes closer and closer to
/// 120 cm/s.
fn braked_way(time: f64) -> f64 {
    120.0 * time - 240.0 * (1.0 - (-0.5 * time).exponential())
}

/// A jetpack takes away the same share of the speed of a fall at any moment.
#[test]
fn braked_falls_lose_a_share_of_their_speed() {
    let found = play([0.0, 9000.0], f64::INFINITY, [8000.0, 0.0], &WEAK);
    assert_way(&found, |time| 8000.0 - braked_way(time));
    let strong = Drive {
        thrust: 200.0,
        ..WEAK
    };
    let found = play([0.0, 9e6], f64::INFINITY, [5000.0, -300.0], &strong);
    let fall = |time: f64| 5000.0 + 200.0 * time - 1000.0 * (1.0 - (-0.5 * time).exponential());
    let stop = 2.0 * 2.5_f64.logarithm();
    assert_way(&found, |time| {
        let rest = (time - stop).max(0.0);
        fall(time.min(stop)) + 50.0 * rest * rest
    });
}

/// The braking begins at the top of the way of a body that still rises.
#[test]
fn braking_begins_with_the_fall() {
    let found = play([0.0, 9000.0], f64::INFINITY, [7000.0, 300.0], &WEAK);
    assert_way(&found, |time| {
        let rise = time.min(5.0);
        7000.0 + (300.0 - 30.0 * rise) * rise - braked_way(time - rise)
    });
}

/// A braked fall gets no faster than the highest speed down, and reaches it.
#[test]
fn braked_falls_have_a_highest_speed() {
    let found = play([0.0, 9000.0], 90.0, [8000.0, 0.0], &WEAK);
    let until = 2.0 * 4.0_f64.logarithm();
    assert_way(&found, |time| {
        let rest = (time - until).max(0.0);
        8000.0 - braked_way(time.min(until)) - 90.0 * rest
    });
}
