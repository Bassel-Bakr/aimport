//! Tests for the movement rules of older games.

use super::{RULES, SLOPES, settle};
use contracts::scenario::profiles::{Flight, Movement, Rules, Terrain};

/// Returns a body that a constant friction makes slower than its highest speed of 540: 1875 / 3.75 is 500.
fn slow() -> Movement {
    Movement {
        speed: 540.0,
        acceleration: 1875.0,
        friction: 7.0,
        braking_friction: 1.0,
        braking_deceleration: 4650.0,
        rules: Rules {
            ground: Terrain {
                loss: 3.75,
                gain: 0.0,
            },
            air_speed: Some(0.0),
            is_free: true,
            ..Rules::default()
        },
        ..Movement::default()
    }
}

/// Returns a body whose rules let it get faster than its highest speed of 650, until friction and braking stop that at 10,000 / (4 + 1).
fn fast() -> Movement {
    Movement {
        speed: 650.0,
        acceleration: 10_000.0,
        friction: 1.0,
        braking_friction: 1.0,
        braking_deceleration: 0.0,
        rules: Rules {
            ground: Terrain {
                loss: 4.0,
                gain: 0.0,
            },
            ..slow().rules
        },
        ..Movement::default()
    }
}

/// A constant friction ends the speed below the highest one, with half the acceleration and more friction in turns. That does not need the
/// other rules, and only these are a reason.
#[test]
fn friction_ends_the_speed_early() {
    let mut movement = slow();
    assert_eq!(settle(&mut movement), [RULES]);
    assert_eq!(
        [movement.speed, movement.acceleration, movement.friction],
        [500.0, 937.5, 8.875]
    );
    assert_eq!(movement.rules, Rules::default());
    let mut without = slow();
    (without.rules.air_speed, without.rules.is_free) = (None, false);
    assert!(settle(&mut without).is_empty());
    assert_eq!(without, movement);
}

/// Under these rules, only friction and braking end the speed above the highest one, unless something cuts it there.
#[test]
fn rules_do_not_cut_the_speed() {
    let mut movement = fast();
    settle(&mut movement);
    assert_eq!(
        [movement.speed, movement.acceleration, movement.friction],
        [2000.0, 5000.0, 2.5]
    );
    let mut cut = fast();
    cut.rules.is_free = false;
    settle(&mut cut);
    assert_eq!([cut.speed, cut.acceleration], [650.0, 10_000.0]);
}

/// A body without a constant friction, without a speed or with a flight keeps its values.
#[test]
fn other_characters_stay_the_same() {
    let still = Movement {
        speed: 0.0,
        ..slow()
    };
    let mut smooth = slow();
    smooth.rules.ground.loss = 0.0;
    let flyer = Movement {
        flight: Some(Flight::default()),
        ..slow()
    };
    for mut movement in [still, smooth, flyer] {
        let speed = movement.speed;
        settle(&mut movement);
        assert_eq!([movement.speed, movement.acceleration], [speed, 1875.0]);
    }
}

/// A body that keeps its speed up or down as it lands loses that, whatever its speed is.
#[test]
fn slopes_are_a_loss() {
    let mut movement = slow();
    movement.rules = Rules {
        keeps_fall: true,
        ..Rules::default()
    };
    assert_eq!(settle(&mut movement), [SLOPES]);
}
