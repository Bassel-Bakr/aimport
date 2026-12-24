//! Tests for rules.

use crate::file::kinds::CHARACTER;
use crate::movement::read as movements;
use crate::movement::rules::RULES;
use contracts::scenario::profiles::Movement;

/// Returns how a character with these settings moves, and whether its rules have a reason.
fn read(settings: &[(&'static str, &'static str)]) -> (Movement, bool) {
    let settings = CHARACTER.settings(settings.iter().copied());
    let has_reason = settings.losses().contains(&RULES);
    (movements::read(&settings), has_reason)
}

/// Settings of a body in TRACKHEAD VALORANT REGEN.
const SLOW: [(&str, &str); 7] = [
    ("MaxSpeed", "540"),
    ("Acceleration", "1875"),
    ("Friction", "7"),
    ("BrakingFrictionFactor", "1"),
    ("BrakingDeceleration", "4650"),
    ("ContinuousGroundFriction", "3.75"),
    ("EnableQuakeMovement", "true"),
];

/// A constant friction ends the speed below the highest one, with half the acceleration and more
/// friction in turns. That does not need the rules of another game.
#[test]
fn friction_ends_the_speed_early() {
    let (movement, has_reason) = read(&SLOW);
    assert_eq!(movement.speed, 500.0);
    assert_eq!(movement.acceleration, 937.5);
    assert_eq!(movement.friction, 8.875);
    assert!(has_reason);
    let (without, has_reason) = read(&SLOW[..6]);
    assert_eq!(without, movement);
    assert!(!has_reason);
}

/// Under the rules of another game, only friction and braking end the speed above the highest
/// one, unless a setting cuts it there.
#[test]
fn rules_do_not_cut_the_speed() {
    let fast = [
        ("MaxSpeed", "650"),
        ("Acceleration", "10000"),
        ("Friction", "1"),
        ("BrakingFrictionFactor", "1"),
        ("BrakingDeceleration", "0"),
        ("ContinuousGroundFriction", "4"),
        ("EnableQuakeMovement", "true"),
    ];
    let (movement, _) = read(&fast);
    assert_eq!(movement.speed, 2000.0);
    assert_eq!(movement.acceleration, 5000.0);
    assert_eq!(movement.friction, 2.5);
    for cut in [
        &fast[..6],
        &[&fast[..], &[("ClampVelocityToInputSpeed", "true")]].concat(),
    ] {
        let (movement, _) = read(cut);
        assert_eq!([movement.speed, movement.acceleration], [650.0, 10_000.0]);
    }
}

/// A character without a constant friction or without a speed keeps its values, and so does one
/// whose speed nothing ends.
#[test]
fn other_characters_stay_the_same() {
    for (key, value, speed) in [
        ("MaxSpeed", "0", 0.0),
        ("ContinuousGroundFriction", "0", 540.0),
        ("IsFlyer", "true", 540.0),
    ] {
        let mut settings = SLOW.to_vec();
        settings.retain(|(other, _)| *other != key);
        settings.push((key, value));
        let (movement, _) = read(&settings);
        assert_eq!(movement.speed, speed, "{key}");
        assert_eq!(movement.acceleration, 1875.0, "{key}");
    }
}
