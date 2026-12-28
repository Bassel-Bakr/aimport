//! Checks level speeds with the formula of the function `Update Movement Speed` of the game: the root of the square of the whole
//! speed less that of the speed up or down.

use super::*;
use crate::file::format::Value;
use crate::file::parts::{number, text};
use crate::recorded::{moving, read_bot};
use contracts::scenario::profiles::Range;

/// Returns a swing with fixed times.
fn swing(there: f64, back: f64, pause: f64) -> Swing {
    let [there, back, pause] = [there, back, pause].map(|time| Range::new(time, time));
    Swing {
        there,
        back,
        pause,
        ..Swing::default()
    }
}

/// The mean counts each speed as long as the bot has it. A flight that is faster than the whole speed leaves nothing.
#[test]
fn means_follow_the_times() {
    for (speeds, times, expected) in [
        ([300.0, 300.0], [1.0, 1.0, 0.0], 400.0),
        ([300.0, 400.0], [1.0, 3.0, 0.0], 325.0),
        ([300.0, 300.0], [1.0, 1.0, 1.0], 450.0),
        ([300.0, 300.0], [1.0, 0.0, 1.0], 400.0),
        ([600.0, 600.0], [1.0, 1.0, 0.0], 0.0),
        ([300.0, 300.0], [0.0, 0.0, 0.0], 500.0),
    ] {
        let [there, back, pause] = times;
        let found = mean(500.0, speeds, &swing(there, back, pause));
        assert!((found - expected).abs() < 1e-9, "{times:?}: {found}");
    }
}

/// Only bots with the switch and their own times for flights lose speed on the level, and say so.
#[test]
fn only_the_switch_takes_speed() {
    for (system, switch, expected) in [
        ("V2 (LMP)", true, 270.0),
        ("V2 (LMP)", false, 450.0),
        ("DISABLED", true, 450.0),
    ] {
        let records = [
            moving(),
            vec![
                ("Fly System", text(system)),
                ("FlyNormalizeMovementSpeed", Value::Bool(switch)),
                ("MovementSpeed", number(450.0)),
                ("FlyUpSpeed", number(360.0)),
                ("FlyDownSpeed", number(360.0)),
            ],
        ];
        let bot = read_bot(records.concat(), Vec::new());
        let speed = bot.value.character.movement.speed;
        assert!(
            (speed - expected).abs() < 1e-6,
            "{system}, {switch}: {speed}"
        );
        assert_eq!(
            bot.caveats.contains(&MEAN),
            expected < 450.0,
            "{system}, {switch}"
        );
    }
}
