//! Tests for leaps instead of shots that throw the player (docs/porting-followup.md, C-119).

use super::*;
use crate::spawn::samples::kind;

/// Returns a character of 250 cm who falls with 800 cm/s².
fn frog() -> Character {
    let mut character = kind("Frog", 0.0)
        .profile
        .expect("it has one")
        .value
        .character;
    character.hitbox.height = 250.0;
    character.movement.gravity = 800.0;
    character.movement.jump_speed.max = 0.0;
    character
}

/// A shot straight down is 125 cm away from the middle of the body, a quarter of its reach. So it gives three quarters of its push, which leads up. The leap gets as far as any shot at the ground ahead.
#[test]
fn leaps_get_as_far_as_shots() {
    let rocket = Rocket {
        push: [900.0, 0.0],
        reach: 500.0,
        pause: 0.8,
    };
    let leap = Leap::new(rocket, &frog()).expect("it can leap");
    assert!((leap.jump - 675.0).abs() < 1e-6 && leap.pause == 0.8);
    for ahead in [20.0, 60.0, 120.0, 250.0, 450.0] {
        let way = (ahead * ahead + 125.0 * 125.0_f64).sqrt();
        let speed = 900.0 * (1.0 - way / 500.0);
        let product = speed * speed * ahead * 125.0 / (way * way);
        assert!(leap.back * leap.up >= product - 50.0, "{ahead}");
    }
    let mut records = vec![("JumpVelocity", number(0.0))];
    leap.change(&mut records);
    let back = records.iter().find(|(name, _)| *name == "LeapDistanceMin");
    assert_eq!(
        back.map(|(_, value)| value.clone()),
        Some(number(-leap.back))
    );
    assert_eq!(
        records
            .iter()
            .filter(|(name, _)| *name == "JumpVelocity")
            .count(),
        1
    );
}

/// Without gravity, or without a push, nobody leaps.
#[test]
fn others_do_not_leap() {
    let rocket = |push: f64| Rocket {
        push: [push, 0.0],
        reach: 500.0,
        pause: 0.8,
    };
    let mut floating = frog();
    floating.movement.gravity = 0.0;
    assert_eq!(Leap::new(rocket(900.0), &floating), None);
    assert_eq!(Leap::new(rocket(0.0), &frog()), None);
}

/// Whoever can jump on their own does not jump higher because of the shots.
#[test]
fn own_jumps_stay() {
    let mut jumping = frog();
    jumping.movement.jump_speed.max = 400.0;
    let rocket = Rocket {
        push: [900.0, 0.0],
        reach: 500.0,
        pause: 0.8,
    };
    assert_eq!(
        Leap::new(rocket, &jumping).map(|leap| leap.jump),
        Some(400.0)
    );
}
