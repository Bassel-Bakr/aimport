//! Tests for the imitation of friction in the air.

use crate::common::steering::LEAST;
use crate::common::steering::Steering;
use crate::common::steering::gain;
use crate::common::steering::matching_friction;
use contracts::model::profiles::Movement;
use physics::heights::pushed::samples::sphere;

/// Time of a step in seconds.
const STEP: f64 = 0.0001;

/// Returns where a character is after a second, and the mean of its speeds without their signs. It
/// turns around from full speed at first, as in both games: friction turns the speed to the key, and
/// then the key accelerates.
fn turn(speed: f64, acceleration: f64, friction: f64) -> [f64; 2] {
    let steps = (1.0 / STEP) as usize;
    let (mut now, mut place, mut sum) = (-speed, 0.0, 0.0);
    for _ in 0..steps {
        now += (now.abs() - now) * friction * STEP;
        now = (now + acceleration * STEP).min(speed);
        place += now * STEP;
        sum += now.abs() * STEP;
    }
    [place, sum]
}

/// Without friction nothing changes, and more friction needs more acceleration.
#[test]
fn more_friction_needs_more_acceleration() {
    let found = [0.0, 1e-7, 0.1, 0.5, 1.0, 3.0].map(gain);
    assert_eq!(found[..2], [1.0; 2]);
    assert!(
        found[1..].is_sorted_by(|one, other| one < other),
        "{found:?}"
    );
    assert!((found[4] - 1.4233).abs() < 1e-3, "{found:?}");
}

/// A stronger acceleration brings a turn closer to that with friction: less than half of the way is
/// missing afterwards.
#[test]
fn turns_are_like_with_friction() {
    for friction in [0.3, 1.0, 4.0] {
        let [speed, acceleration] = [800.0, 3000.0];
        let [goal, _] = turn(speed, acceleration, friction);
        let [before, _] = turn(speed, acceleration, 0.0);
        let stronger = acceleration * gain(friction * speed / acceleration);
        let [after, _] = turn(speed, stronger, 0.0);
        let ways = [goal, before, after];
        assert!(
            (after - goal).abs() < 0.5 * (before - goal).abs(),
            "{friction}: {ways:?}"
        );
    }
}

/// Less friction on the ground makes up for the stronger acceleration there, as far as it can.
#[test]
fn turns_on_the_ground_stay_the_same() {
    let movement = Movement {
        speed: 800.0,
        acceleration: 3000.0,
        friction: 4.0,
        ..Movement::default()
    };
    let friction = matching_friction(&movement, 3600.0);
    assert!((1.0..4.0).contains(&friction), "{friction}");
    let [goal, same, other] = [(3000.0, 4.0), (3600.0, 4.0), (3600.0, friction)]
        .map(|(acceleration, friction)| turn(800.0, acceleration, friction));
    for index in [0, 1] {
        let [before, after] = [same, other].map(|it| (it[index] - goal[index]).abs());
        assert!(after < 0.6 * before, "{goal:?} {same:?} {other:?}");
    }
    let least = matching_friction(&movement, 90_000.0);
    assert!((least - 4.0 * LEAST).abs() < 1e-9, "{least}");
    let smooth = Movement {
        friction: 0.0,
        ..movement
    };
    assert_eq!(matching_friction(&smooth, 3600.0), 0.0);
}

/// A stronger control in the air first takes what is left of it, and then the whole acceleration grows.
/// On the ground, less friction makes up for that.
#[test]
fn control_in_the_air_can_be_stronger() {
    let mut bot = sphere();
    let movement = &mut bot.character.movement;
    movement.speed = 800.0;
    movement.acceleration = 3000.0;
    movement.friction = 4.0;
    movement.air_control = 0.5;
    movement.air_friction = 0.0;
    let found = [1.0, 2.0, 4.0].map(|strength| Steering::of_bot(&bot, strength));
    assert_eq!(found.map(|it| it.air_control), [0.5, 1.0, 1.0]);
    assert_eq!(found.map(|it| it.acceleration), [3000.0, 3000.0, 6000.0]);
    assert!(found[2].friction < found[1].friction);
    let applied = found[2].applied(&bot.character.movement);
    assert_eq!((applied.acceleration, applied.bounces), (6000.0, false));
}

/// A player only gets more control in the air, and no more than the whole.
#[test]
fn players_walk_as_before() {
    let movement = Movement {
        speed: 800.0,
        acceleration: 3000.0,
        air_control: 0.5,
        air_friction: 1.0,
        ..Movement::default()
    };
    let found = Steering::player_control(&movement);
    assert!((0.6..0.8).contains(&found), "{found}");
    let full = Movement {
        air_control: 1.0,
        ..movement.clone()
    };
    assert_eq!(Steering::player_control(&full), 1.0);
    let plain = Movement {
        air_friction: 0.0,
        ..movement
    };
    assert_eq!(Steering::player_control(&plain), 0.5);
}
