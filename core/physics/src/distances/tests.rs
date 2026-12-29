//! Tests for distances.

use super::walkers::Walkers;
use super::{Body, Course, Falling, Keeper, LANES, Returning, Tape, Way, Yardstick, sides};
use crate::PHYSICS;
use contracts::scenario::profiles::{Directions, Movement, Range, Swing};

/// Distances are not far from themselves, but from others. A bot that stands still cannot be compared.
#[test]
fn yardsticks_compare_distances() {
    let waves = |size: f32| -> Vec<f32> {
        let steps = 0..PHYSICS.clock.length as i32;
        steps
            .map(|step| 1500.0 + size * (step % 20 - 10).abs() as f32)
            .collect()
    };
    let distance = Range::new(1000.0, 2000.0);
    let yardstick = Yardstick::new(distance, &waves(40.0)).expect("it moves");
    let [same, near, far] = [40.0, 35.0, 5.0].map(|size| yardstick.gap(&waves(size)));
    assert_eq!(same, 0.0);
    assert!(near > 0.0 && far > 2.0 * near, "{near} {far}");
    assert!(Yardstick::new(distance, &waves(0.0)).is_none());
}

/// A body that reaches its speed of 500 in half a second.
const BODY: Body = Body {
    acceleration: 1000.0,
    friction: 8.0,
    braking: 8.0,
    deceleration: 100.0,
    speeds: [500.0, 400.0, 300.0],
    parts: [1.0, 1.0],
    falling: Falling {
        acceleration: 250.0,
        slow: 500.0,
        braking: 0.0,
    },
};

/// A bot in the air has the friction and the control there, but its speeds depend on the direction as on the ground.
#[test]
fn bodies_float() {
    let movement = |gravity| Movement {
        gravity,
        acceleration: 1000.0,
        air_control: 0.5,
        friction: 8.0,
        air_friction: 2.0,
        braking_friction: 2.0,
        braking_deceleration: 100.0,
        directions: Directions {
            sideways: 0.8,
            back: 0.4,
            back_sideways: 0.6,
            ahead_part: 0.2,
            back_part: 0.1,
        },
        ..Movement::default()
    };
    let [walks, floats] = [1.0, 0.0].map(|gravity| Body::new(&movement(gravity), 500.0, true));
    for body in [walks, floats] {
        assert_eq!(body.speeds, [500.0, 400.0, 300.0]);
        assert_eq!(body.parts, [0.2, 0.1]);
    }
    let numbers = |body: Body| {
        [
            body.acceleration,
            body.friction,
            body.braking,
            body.deceleration,
        ]
    };
    assert_eq!(numbers(walks), [1000.0, 8.0, 16.0, 100.0]);
    assert_eq!(numbers(floats), [500.0, 2.0, 4.0, 0.0]);
}

/// Moves bodies for some seconds, and returns their distance and how far they moved to the side.
fn moved(walkers: &mut Walkers, way: Way, side: i8, seconds: usize) -> [f32; 2] {
    for _ in 0..60 * seconds {
        walkers.step([way; LANES], [side; LANES], [true; LANES]);
    }
    [walkers.away[0], walkers.ways_aside[0]]
}

/// A body speeds up evenly to the speed of its way, stops without a key, and moves around the player
/// with a key to the side.
#[test]
fn bodies_move_like_in_the_engine() {
    let mut walkers = Walkers::new(&BODY, [5000.0; LANES]);
    let near = |found: f32, expected: f32| {
        assert!((found - expected).abs() < 10.0, "{found} {expected}");
    };
    near(moved(&mut walkers, Way::Ahead, 0, 1)[0], 5000.0 - 375.0);
    let stopped = moved(&mut walkers, Way::Level, 0, 2)[0];
    assert!((4540.0..4590.0).contains(&stopped), "{stopped}");
    near(moved(&mut walkers, Way::Back, 0, 2)[0], stopped + 555.0);
    let mut walkers = Walkers::new(&BODY, [5000.0; LANES]);
    let [away, aside] = moved(&mut walkers, Way::Level, 1, 2);
    near(aside, 720.0);
    assert!((5000.0..5060.0).contains(&away), "{away}");
    let mut walkers = Walkers::new(&BODY, [5000.0; LANES]);
    let [away, aside] = moved(&mut walkers, Way::Ahead, -1, 1);
    near(aside, 375.0 * 0.5_f32.sqrt());
    near(away, 5000.0 - 375.0 * 0.5_f32.sqrt() + 7.0);
}

/// The sides take turns for the whole run, with a pause after each.
#[test]
fn sides_take_turns() {
    let time = |time| Range::new(time, time);
    let swing = Swing {
        there: time(1.0),
        back: time(2.0),
        pause: time(0.5),
        ..Swing::default()
    };
    let found = sides(Some(swing), 3);
    assert_eq!(found.len(), PHYSICS.clock.frames);
    let shares = [1, -1, 0].map(|side| found.iter().filter(|it| **it == side).count() / 60);
    assert_eq!(shares, [15, 30, 15]);
    assert_eq!(sides(None, 3), vec![0; PHYSICS.clock.frames]);
}

/// The same rule gives no difference, and other times give one. A bot that never turns around has
/// nothing to compare.
#[test]
fn differences_come_from_the_rule() {
    let keeper = |time: f64, speed: f64| Keeper {
        body: Body {
            speeds: [speed; 3],
            ..BODY
        },
        distance: Range::new(1000.0, 1600.0),
        swing: Swing {
            there: Range::new(time, 2.0 * time),
            back: Range::new(time, 2.0 * time),
            ..Swing::default()
        },
        sideways: None,
    };
    let goal = keeper(0.5, 500.0);
    let course = Course::new(&goal, None, 0..8).expect("the bot turns around");
    let gap = |keeper: &Keeper| {
        let mut tape = Tape::default();
        let rule = |dice| Returning::new(keeper.distance, keeper.swing, dice);
        course.play(&mut tape, &keeper.body, 0..course.groups(), rule);
        course.gap(&tape)
    };
    assert_eq!(gap(&goal), 0.0);
    let [longer, slower] = [keeper(1.5, 500.0), keeper(0.5, 250.0)].map(|it| gap(&it));
    assert!(longer > 0.2 && slower > 0.05, "{longer} {slower}");
    assert!(Course::new(&keeper(100.0, 1.0), None, 0..8).is_none());
}
