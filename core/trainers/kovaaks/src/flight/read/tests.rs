//! Compares pushes with what the game does.

use super::*;
use crate::file::kinds::DASH;

/// A push without a duration adds to the speed that the bot has and ignores `EndVelocityFactor`. One with a duration sets the speed,
/// and multiplies it at its end (`FUN_1411df9f0` and `FUN_1411debe0` in 3.9.10).
#[test]
fn pushes_add_to_the_speed_like_in_the_game() {
    let mut course = Course::new(10_000.0, 0.0, 100.0);
    for (speed, duration, during, after) in [
        ("500", "0", 500.0, 500.0),
        ("300", "0", 800.0, 800.0),
        ("-1000", "0", -200.0, -200.0),
        ("400", "0.5", 400.0, 100.0),
        ("50", "0", 150.0, 150.0),
    ] {
        let ability = [
            ("MainVelocity", speed),
            ("AbilityDuration", duration),
            ("EndVelocityFactor", "0.25"),
        ];
        course.push(&DASH.settings(ability.into_iter()));
        assert_eq!(course.speed, during, "{speed} {duration}");
        course.go(1.0);
        assert_eq!(course.speed, after, "{speed} {duration}");
    }
}
