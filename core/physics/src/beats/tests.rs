//! Tests of the time between two pushes.

use super::between;
use contracts::scenario::profiles::{Boost, Movement, Range};

/// Returns the time between two pushes that throw a bot up for a second, with an interval and a chance.
fn time(interval: f64, chance: f64, in_air: bool) -> Range {
    let movement = Movement {
        gravity: 800.0,
        ..Movement::default()
    };
    let boost = Boost {
        speed: movement.gravity / 2.0,
        adds: false,
        along: None,
        in_air,
        health: 0.0,
        pause: Range::new(interval, interval),
        delay: Range::default(),
        waits: true,
        beat: Some(chance),
    };
    between(&boost, &movement)
}

/// The first try after the landing counts, and each one without luck adds an interval. In the air, no try is lost.
#[test]
fn tries_in_the_air_are_lost() {
    assert_eq!(time(1.5, 1.0, false), Range::new(1.5, 1.5));
    assert_eq!(time(0.375, 1.0, false), Range::new(1.125, 1.125));
    assert_eq!(time(0.375, 0.5, false), Range::new(1.125, 1.875));
    assert_eq!(time(0.375, 0.5, true), Range::new(0.375, 1.125));
}
