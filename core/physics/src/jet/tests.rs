//! Tests for jet.

use super::*;
use crate::PHYSICS;

/// Returns how a jetpack brakes a fall by such a share of its speed in each second.
fn brake(share: f64) -> Following {
    Following { share, close: 1e-8 }
}

/// Returns a fall after a frame in which the jetpack takes six times its speed away in a second, with 32 bits (0x1412946aa to 0x1412946c2 in Aimbeast).
fn braked(speed: f32) -> f64 {
    let part = PHYSICS.clock.frame as f32 * 6.0;
    f64::from(part * -speed + speed)
}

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
        braking: brake(0.0),
        clearances: [0.0; 2],
        grounded: false,
        jump: None,
        control: None,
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

/// Returns the speed with which the movement after each frame begins, without gravity. The bot has the same speed before each frame, and some room below and
/// above it in each of them. It stands without any below.
fn speeds(jet: &Jet, count: usize, speed: f64, room: impl Fn(usize) -> [f64; 2]) -> Vec<f64> {
    let (mut dice, frame) = (Dice(1), PHYSICS.clock.frame);
    let mut burner = Burner::new(jet, 0.0, frame, &mut dice);
    let mut next = |index: usize| {
        let (room, now) = (room(index), (index + 1) as f64 * frame);
        let stands = room[0] <= 0.0;
        burner.lead(jet, frame);
        let boost = burner.push(jet, (room, stands), speed, [now, frame], &mut dice);
        let jumps = burner.wake(jet, stands, (now, frame), &mut dice) || boost.jumps;
        burner.grow(jet, frame);
        let hop = jet.jump.filter(|hop| jumps && room[1] >= hop.room);
        hop.map_or(boost.launch.unwrap_or(boost.speed), |hop| hop.speed)
    };
    (0..count).map(&mut next).collect()
}

/// Returns how much a jetpack changes the speed of a bot in each half second, always with the same room
/// below and above. The bot falls with 600 cm/s before each frame.
fn gains(jet: &Jet, room: [f64; 2]) -> Vec<f64> {
    let half = (0.5 / PHYSICS.clock.frame).round() as usize;
    let all = speeds(jet, 6 * half, -600.0, |_| room);
    all.chunks(half)
        .map(|part| part[1..].iter().map(|speed| speed + 600.0).sum())
        .collect()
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
    let speeds = speeds(&jumps, 200, 0.0, |_| [100.0, 500.0]);
    assert_eq!(speeds.iter().filter(|speed| **speed == 700.0).count(), 4);
}

/// The force of a jetpack grows evenly after each start.
#[test]
fn jets_need_time_for_their_force() {
    let slow = Jet { ramp: 0.5, ..jet() };
    let [quick, slow] = [jet(), slow].map(|jet| gains(&jet, [500.0; 2]));
    assert!((slow[2] / quick[2] - 0.55).abs() < 0.05, "{slow:?}");
    assert!((slow[3] / quick[3] - 1.0).abs() < 0.03, "{slow:?}");
}

/// A jetpack starts some time after its jump, and pushes from the next frame on. It also starts if there is no room for that.
#[test]
fn jets_start_after_a_jump() {
    for (room, first) in [(400.0, 700.0), (600.0, -600.0)] {
        let jumps = Jet {
            jump: Some(hop(room, 0.5)),
            ..jet()
        };
        let speeds = speeds(&jumps, 100, -600.0, |_| [500.0; 2]);
        assert_eq!(
            [58, 59, 60, 89].map(|index: usize| speeds[index]),
            [-600.0, first, -600.0, -600.0]
        );
        assert!(speeds[91] > -600.0);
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
    let speeds = speeds(&jumps, 160, 0.0, |index| {
        [if index < 100 { 500.0 } else { 0.0 }, 500.0]
    });
    assert_eq!(
        [59, 118, 119, 149].map(|index: usize| speeds[index]),
        [0.0, 0.0, 700.0, 0.0]
    );
    assert!(speeds[151] > 0.0);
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
        let speeds = speeds(jet, 2, speed, |_| [500.0; 2]);
        assert_eq!(
            speeds[0], speed,
            "it only gives force from the next frame on"
        );
        speeds[1]
    };
    let gain = 1200.0 * PHYSICS.clock.frame;
    assert!((after(&on, -600.0) - (gain - 600.0)).abs() < 1e-9);
    assert_eq!(after(&on, 5000.0), 1000.0);
    let brakes = Jet {
        braking: brake(6.0),
        ..on
    };
    let braked = braked(-600.0) + gain;
    assert!((after(&brakes, -600.0) - braked).abs() < 1e-9);
}

/// A start close to the floor gives force from the next frame on, and the frame in which a ceiling stops a jetpack still brakes a
/// fall, like in `Jetpack Apply Force` of the game (`AB_M_BOT.txt` L4437-4526).
#[test]
fn jets_switch_like_in_the_game() {
    let minds = Jet {
        clearances: [200.0, 100.0],
        braking: brake(6.0),
        ..jet()
    };
    let frame = PHYSICS.clock.frame;
    let braked = braked(-600.0);
    let rooms = [[150.0, 500.0], [150.0, 500.0], [500.0, 50.0], [500.0, 50.0]];
    let found = speeds(&minds, 4, -600.0, |index| rooms[index]);
    let expected = [-600.0, braked + 1200.0 * frame, braked, -600.0];
    for (found, expected) in found.iter().zip(expected) {
        assert!((found - expected).abs() < 1e-9, "{found}, {expected}");
    }
}

/// A jetpack with a brake below 0 brakes no fall (`Jetpack Braking` 0 to 34 in `AB_M_BOT`).
#[test]
fn jets_without_a_brake_do_not_brake() {
    let fall = |braking: f64| {
        let jet = Jet {
            braking: brake(braking),
            force: Range::new(0.0, 0.0),
            jump: None,
            ..jet()
        };
        speeds(&jet, 480, -500.0, |_| [1000.0; 2])
    };
    assert_eq!(fall(-3.0), fall(0.0));
    assert_ne!(fall(3.0), fall(0.0));
}

/// A jetpack that is on and tries to start again with a jump has no force until the delay after that is over, because the try takes it away (`Jetpack Current Force` 104725 before 54454 to 54523 in
/// `AB_M_BOT`). While its time line still runs, the next step of that gives it back (51066).
#[test]
fn jets_lose_their_force_with_another_jump() {
    let frame = PHYSICS.clock.frame;
    let gain = 1200.0 * frame;
    for (ramp, waits) in [(0.0, true), (100.0, false)] {
        let jet = Jet {
            ramp,
            duration: Range::new(100.0, 100.0),
            jump: Some(hop(0.0, 0.2)),
            ..jet()
        };
        let mut dice = Dice(1);
        let mut burner = Burner::new(&jet, 0.0, frame, &mut dice);
        burner.follow(&jet, 0.0, &mut dice);
        let push = |burner: &mut Burner| {
            burner.lead(&jet, frame);
            let boost = burner.push(&jet, ([500.0; 2], false), 0.0, [0.0, frame], &mut Dice(1));
            boost.launch.expect("it is on") / gain
        };
        let before = push(&mut burner);
        assert!(before > 0.0 && (!waits || before == 1.0), "{before}");
        assert!(burner.try_to_start(&jet, false, 0.0, &mut dice));
        let mut pushes = Vec::new();
        while !burner.count_down(frame) {
            pushes.push(push(&mut burner));
        }
        assert!(pushes.len() > 5, "{pushes:?}");
        assert!(
            pushes.iter().all(|push| (*push == 0.0) == waits),
            "{pushes:?}"
        );
        burner.follow(&jet, 0.0, &mut dice);
        assert!(push(&mut burner) > 0.0);
    }
}
