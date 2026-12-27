//! Tests for jet.

use super::*;
use crate::PHYSICS;

/// Returns a jetpack that is on and off for a second each, with a force of 1200 cm/s².
fn jet() -> Jet {
    let second = Range::new(1.0, 1.0);
    Jet {
        interval: second,
        duration: second,
        starts: 1.0,
        stops: 1.0,
        force: Range::new(1200.0, 1200.0),
        ramp: 0.0,
        speed: 1000.0,
        braking: 0.0,
        clearances: [0.0; 2],
        jump: None,
    }
}

/// Returns how much a jetpack changes the speed of a bot in each half second, always with the same room
/// below and above and without gravity. The bot falls with 600 cm/s before each frame.
fn gains(jet: &Jet, room: [f64; 2]) -> Vec<f64> {
    let mut dice = Dice(1);
    let mut burner = Burner::new(jet, 0.0, &mut dice);
    let mut gain = |now: f64| burner.step(jet, room, -600.0, now, &mut dice) + 600.0;
    let half = (0.5 / PHYSICS.clock.frame).round() as usize;
    let mut all = (0..6).map(|part| {
        let frames = (part * half + 1)..(part * half + half);
        frames
            .map(|frame| gain(frame as f64 * PHYSICS.clock.frame))
            .sum()
    });
    all.by_ref().collect()
}

/// A jetpack waits first, and is then on and off in turns.
#[test]
fn jets_are_on_and_off() {
    let is_on: Vec<_> = gains(&jet(), [500.0; 2])
        .iter()
        .map(|it| *it > 300.0)
        .collect();
    assert_eq!(is_on, [false, false, true, true, false, false]);
}

/// A floor that is close starts a jetpack at once, and a ceiling stops it.
#[test]
fn jets_mind_floors_and_ceilings() {
    let minds = Jet {
        clearances: [200.0, 100.0],
        ..jet()
    };
    assert!(gains(&minds, [150.0, 500.0]).iter().all(|it| *it > 300.0));
    assert!(gains(&minds, [500.0, 50.0]).iter().all(|it| *it < 50.0));
}

/// A jetpack that stops close to the floor starts again at once, with another jump.
#[test]
fn jets_jump_again_close_to_the_floor() {
    let hop = Hop {
        speed: 700.0,
        room: 0.0,
    };
    let jumps = Jet {
        clearances: [200.0, 0.0],
        force: Range::default(),
        jump: Some(hop),
        ..jet()
    };
    let mut dice = Dice(1);
    let mut burner = Burner::new(&jumps, 0.0, &mut dice);
    let mut speed = |frame: u32| {
        let now = f64::from(frame) * PHYSICS.clock.frame;
        burner.step(&jumps, [100.0, 500.0], 0.0, now, &mut dice)
    };
    let jumps = (0..200).filter(|frame| speed(*frame) == 700.0).count();
    assert_eq!(jumps, 4);
}

/// The force of a jetpack grows evenly after each start.
#[test]
fn jets_need_time_for_their_force() {
    let slow = Jet { ramp: 0.5, ..jet() };
    let [quick, slow] = [jet(), slow].map(|jet| gains(&jet, [500.0; 2]));
    assert!((slow[2] / quick[2] - 0.5).abs() < 0.05, "{slow:?}");
    assert!((slow[3] / quick[3] - 1.0).abs() < 0.03, "{slow:?}");
}

/// A jetpack brakes a fall, never makes a bot faster than it allows, and jumps when it starts.
#[test]
fn jets_brake_limit_and_jump() {
    let on = Jet {
        interval: Range::default(),
        ..jet()
    };
    let after = |jet: &Jet, speed: f64| {
        let mut dice = Dice(1);
        let mut burner = Burner::new(jet, 0.0, &mut dice);
        burner.step(jet, [500.0; 2], speed, 0.0, &mut dice)
    };
    let gain = 1200.0 * PHYSICS.clock.frame;
    assert!((after(&on, -600.0) - (gain - 600.0)).abs() < 1e-9);
    assert_eq!(after(&on, 5000.0), 1000.0);
    let brakes = Jet { braking: 6.0, ..on };
    let braked = -600.0 * (1.0 - 6.0 * PHYSICS.clock.frame) + gain;
    assert!((after(&brakes, -600.0) - braked).abs() < 1e-9);
    for (room, expected) in [(400.0, 700.0 + gain), (600.0, gain - 600.0)] {
        let hop = Hop { speed: 700.0, room };
        let jumps = Jet {
            jump: Some(hop),
            ..on
        };
        assert!((after(&jumps, -600.0) - expected).abs() < 1e-9);
    }
}
