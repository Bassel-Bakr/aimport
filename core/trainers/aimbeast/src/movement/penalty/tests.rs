//! Checks for whom the penalty after jumps counts.

use super::{STEADY, settle};
use contracts::scenario::profiles::Stumble;
use simulation::samples::runner;

/// The report only names the penalty for a bot that has one, falls and moves over the ground. It is gone for all of them.
#[test]
fn penalties_count_for_bots_that_land_and_walk() {
    let penalty = Stumble {
        share: 0.1,
        time: 0.25,
    };
    for (stumble, gravity, speed, expected) in [
        (Some(penalty), 1.0, 500.0, Some(STEADY)),
        (None, 1.0, 500.0, None),
        (Some(penalty), 0.0, 500.0, None),
        (Some(penalty), 1.0, 0.0, None),
    ] {
        let mut bot = runner();
        let movement = &mut bot.character.movement;
        (movement.stumble, movement.gravity, movement.speed) = (stumble, gravity, speed);
        assert_eq!(settle(&mut bot), expected, "{stumble:?} {gravity} {speed}");
        assert_eq!(bot.character.movement.stumble, None);
    }
}
