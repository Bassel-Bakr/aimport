//! Tests for what brakes characters that are too fast.

use super::*;
use crate::heights::dice::Dice;
use crate::obstacles::Outline;
use crate::walking::{Drive, Walls};
use contracts::scenario::profiles::Range;

/// Something that brakes a character above 900 cm/s.
const DRAG: Drag = Drag {
    speed: 900.0,
    rate: 18.0,
};

/// Returns the speed and the way of a body that holds a key for two seconds.
fn walk(movement: &Movement) -> (f64, f64) {
    let mut body = Body::new([0.0; 2]);
    let mut climb = Climb::new(None, &mut Dice(1));
    let ahead = [[1.0, 0.0], [0.0, 1.0]];
    let near: [Outline; 0] = [];
    for _ in 0..(2.0 / PHYSICS.clock.frame).round() as usize {
        let walls = Walls {
            near: &near,
            others: &[],
            radius: 30.0,
            reach: 0.0,
        };
        body.go(movement, [1.0, 0.0], ahead, true, walls);
        brake(movement, &mut body, &mut climb);
    }
    (body.speed[0], body.place[0])
}

/// A key makes a character as fast as the drag allows, or faster if it accelerates it more than that takes.
#[test]
fn keys_and_drags_share_the_speed() {
    for (acceleration, expected) in [(3120.0, 900.0), (18_000.0, 1000.0), (90_000.0, 1040.0)] {
        let movement = Movement {
            speed: 1040.0,
            acceleration,
            gravity: 2940.0,
            drag: Some(DRAG),
            ..Movement::default()
        };
        let (speed, way) = walk(&movement);
        assert!((speed - expected).abs() < 1.0, "{acceleration}: {speed}");
        assert!(
            (top_speed(&movement) - expected).abs() < 1.0,
            "{acceleration}"
        );
        let free = Movement {
            speed: expected,
            drag: None,
            ..movement
        };
        let lost = walk(&free).1 - way;
        assert!((-1.0..60.0).contains(&lost), "{acceleration}: {lost}");
    }
}

/// One direction gets the speed that a drag allows, unless its acceleration is stronger.
#[test]
fn a_direction_gets_what_the_drag_leaves() {
    assert_eq!(reached(Some(DRAG), 1200.0, 2000.0), 900.0);
    assert_eq!(reached(Some(DRAG), 1200.0, 18_000.0), 1000.0);
    assert_eq!(reached(Some(DRAG), 600.0, 100.0), 600.0);
    assert_eq!(reached(None, 1200.0, 100.0), 1200.0);
}

/// Two directions together share the speed that a drag allows by their accelerations, and not by highest speeds that they never reach. The steps
/// make that up to 1% off.
#[test]
fn directions_share_the_speed_by_their_accelerations() {
    let way = |speed: f64, acceleration: f64, time: f64| Way {
        speed,
        acceleration,
        time,
    };
    let near = |found: [f64; 2], wanted: [f64; 2]| {
        let is_near = |index: usize| (found[index] - wanted[index]).abs() < DRAG.speed / 100.0;
        assert!([0, 1].into_iter().all(is_near), "{found:?}, not {wanted:?}");
    };
    let half = 900.0 / 2.0_f64.sqrt();
    near(
        shared(DRAG, [way(1200.0, 2000.0, 0.0), way(900.0, 2000.0, 0.0)]),
        [half; 2],
    );
    near(
        shared(DRAG, [way(1200.0, 4000.0, 0.0), way(1e5, 3000.0, 0.0)]),
        [720.0, 540.0],
    );
    near(
        shared(DRAG, [way(540.0, 4000.0, 0.0), way(1e5, 3000.0, 0.0)]),
        [540.0, 720.0],
    );
    near(
        shared(DRAG, [way(500.0, 2000.0, 1.0), way(300.0, 2000.0, 2.0)]),
        [500.0, 300.0],
    );
}

/// Returns how high a jump gets.
fn height(jump: f64, gravity: f64, drag: Option<Drag>) -> f64 {
    let movement = Movement {
        gravity,
        jump_speed: Range::new(jump, jump),
        drag,
        ..Movement::default()
    };
    let mut dice = Dice(1);
    let mut body = Body::new([0.0; 2]);
    let mut climb = Climb::new(None, &mut dice);
    (climb.speed, climb.stands) = (jump, false);
    let mut highest: f64 = 0.0;
    for _ in 0..(1.0 / PHYSICS.clock.frame) as usize {
        body.drive = Drive::none([0.0; 2]);
        climb.step(&movement, None, None, [0.0, 1e5], 0.0, &mut dice);
        brake(&movement, &mut body, &mut climb);
        highest = highest.max(climb.height);
    }
    highest
}

/// A jump that a drag brakes gets as high as the slower one that takes its place.
#[test]
fn slower_jumps_get_as_high() {
    let gravity = 2940.0;
    let slower = jump_speed(DRAG, 1500.0, gravity);
    assert!((900.0..1500.0).contains(&slower), "{slower}");
    let [braked, free] = [
        height(1500.0, gravity, Some(DRAG)),
        height(slower, gravity, None),
    ];
    assert!((braked - free).abs() < 5.0, "{braked} {free}");
    assert_eq!(jump_speed(DRAG, 800.0, 2400.0), 800.0);
}
