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
        grounded: false,
        jump: None,
    }
}

/// Returns a jump that needs some room and comes some time before the start of a jetpack.
fn hop(room: f64, delay: f64) -> Hop {
    Hop {
        speed: 700.0,
        room,
        in_air: true,
        delay: Range::new(delay, delay),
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

/// A jetpack that stops close to the floor starts again right after another jump.
#[test]
fn jets_jump_again_close_to_the_floor() {
    let jumps = Jet {
        clearances: [200.0, 0.0],
        force: Range::default(),
        jump: Some(hop(0.0, 0.0)),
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

/// A jetpack starts some time after its jump. It also starts if there is no room for that.
#[test]
fn jets_start_after_a_jump() {
    for (room, first) in [(400.0, 700.0), (600.0, -600.0)] {
        let jumps = Jet {
            jump: Some(hop(room, 0.5)),
            ..jet()
        };
        let mut dice = Dice(1);
        let mut burner = Burner::new(&jumps, 0.0, &mut dice);
        let mut speed = |now: f64| burner.step(&jumps, [500.0; 2], -600.0, now, &mut dice);
        assert_eq!([0.9, 1.0, 1.4].map(&mut speed), [-600.0, first, -600.0]);
        assert!(speed(1.5) > -600.0);
    }
}

/// A jetpack whose jump needs the ground does not start in the air, but waits anew there.
#[test]
fn jets_wait_for_the_ground() {
    let jumps = Jet {
        jump: Some(Hop {
            in_air: false,
            ..hop(0.0, 0.5)
        }),
        ..jet()
    };
    let mut dice = Dice(1);
    let mut burner = Burner::new(&jumps, 0.0, &mut dice);
    let mut speed = |below, now| burner.step(&jumps, [below, 500.0], 0.0, now, &mut dice);
    assert_eq!([1.0, 1.9].map(|now| speed(500.0, now)), [0.0; 2]);
    assert_eq!([2.0, 2.4].map(|now| speed(0.0, now)), [700.0, 0.0]);
    assert!(speed(500.0, 2.5) > 0.0);
}

/// A jetpack can start whenever the bot stands. A time of 0 never ends.
#[test]
fn jets_start_on_the_ground() {
    let never = Jet {
        interval: Range::default(),
        ..jet()
    };
    let grounded = Jet {
        grounded: true,
        ..never
    };
    assert!(gains(&never, [0.0, 500.0]).iter().all(|it| *it == 0.0));
    assert!(gains(&grounded, [1.0, 500.0]).iter().all(|it| *it == 0.0));
    assert!(gains(&grounded, [0.0, 500.0]).iter().all(|it| *it > 300.0));
}

/// A jetpack brakes a fall, and never makes a bot faster than it allows.
#[test]
fn jets_brake_and_limit() {
    let on = Jet {
        clearances: [600.0, 0.0],
        ..jet()
    };
    let after = |jet: &Jet, speed: f64| {
        let mut dice = Dice(1);
        let mut burner = Burner::new(jet, 0.0, &mut dice);
        let started = burner.step(jet, [500.0; 2], speed, 0.0, &mut dice);
        assert_eq!(started, speed, "it only gives force from the next frame on");
        burner.step(jet, [500.0; 2], speed, 0.0, &mut dice)
    };
    let gain = 1200.0 * PHYSICS.clock.frame;
    assert!((after(&on, -600.0) - (gain - 600.0)).abs() < 1e-9);
    assert_eq!(after(&on, 5000.0), 1000.0);
    let brakes = Jet { braking: 6.0, ..on };
    let braked = -600.0 * (1.0 - 6.0 * PHYSICS.clock.frame) + gain;
    assert!((after(&brakes, -600.0) - braked).abs() < 1e-9);
}

/// A start close to the floor gives force from the next frame on, and the frame in which a ceiling stops a jetpack still brakes a
/// fall, like in `Jetpack Apply Force` of the game (`AB_M_BOT.txt` L4437-4526).
#[test]
fn jets_switch_like_in_the_game() {
    let minds = Jet {
        clearances: [200.0, 100.0],
        braking: 6.0,
        ..jet()
    };
    let mut dice = Dice(1);
    let mut burner = Burner::new(&minds, 0.0, &mut dice);
    let frame = PHYSICS.clock.frame;
    let braked = -600.0 * (1.0 - 6.0 * frame);
    for (index, (room, expected)) in [
        ([150.0, 500.0], -600.0),
        ([150.0, 500.0], braked + 1200.0 * frame),
        ([500.0, 50.0], braked),
        ([500.0, 50.0], -600.0),
    ]
    .into_iter()
    .enumerate()
    {
        let now = index as f64 * frame;
        let found = burner.step(&minds, room, -600.0, now, &mut dice);
        assert!((found - expected).abs() < 1e-9, "{index}: {found}");
    }
}
