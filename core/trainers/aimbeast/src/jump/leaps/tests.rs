//! Tests for leaps.

use super::*;
use contracts::scenario::profiles::AirJumps;

/// A leap gets as high as the push: from the ground, the jump 0.2 s before has done a part of that (`AB_M_BOT`,
/// 62610-62624 and 15117), and in the air only if the bot can jump there.
#[test]
fn jumps_in_the_air_do_nothing() {
    let jumps = AirJumps {
        count: 1,
        speed: 500.0,
        turn: 0.0,
    };
    for (in_air, pause, air_jumps, expected) in [
        (true, 1.0, None, 1000.0),
        (true, 3.0, None, 917.0),
        (false, 1.0, None, 917.0),
        (true, 1.0, Some(jumps), 917.0),
    ] {
        let boost = Boost {
            speed: 1000.0,
            adds: false,
            along: None,
            in_air,
            health: 0.0,
            pause: Range::new(pause, pause),
            delay: Range::default(),
            waits: true,
            beat: None,
        };
        let movement = Movement {
            gravity: 1000.0,
            jump_speed: Range::new(500.0, 500.0),
            air_jumps,
            ..Movement::default()
        };
        assert_eq!(speed_up(&boost, &movement).round(), expected, "{pause}");
    }
}
