//! Tests of bots that bounce.

use crate::file::format::Value;
use crate::file::parts::{number, text};
use crate::jump::tries::tries;
use crate::recorded::{moving, read_bot};
use contracts::scenario::profiles::{Bot, Held, Range};

/// Returns a bot that falls and has an event with these names, this time and this chance.
fn thrown([trigger, effect]: [&'static str; 2], time: f64, chance: f64) -> Bot {
    let records = vec![
        ("GravityScale", number(1.0)),
        ("EnableEvents?", Value::Bool(true)),
        ("EventsCount", number(1.0)),
        ("EventTrigger_1", text(trigger)),
        ("EventTriggered_1", text(effect)),
        ("EventInterval_1", number(time)),
        ("EventChance_1", number(chance)),
        ("EventIsRandomized_1?", Value::Bool(true)),
        ("EventPowerMin_1", number(1200.0)),
        ("EventPowerMax_1", number(1350.0)),
    ];
    read_bot([moving(), records].concat(), Vec::new()).value
}

/// A bot that an event throws up at each landing always holds its jump key, and jumps with the powers of the event.
#[test]
fn bots_bounce_by_events() {
    for (names, time) in [
        (["ON LANDED", "JUMP"], 2.0),
        (["ON LANDED", "JUMP (IN AIR)"], 2.0),
        (["TIMER", "JUMP"], 0.01),
        (["TIMER", "JUMP"], 0.05),
    ] {
        let bot = thrown(names, time, 1.0);
        let movement = &bot.character.movement;
        assert_eq!(movement.jump_speed, Range::new(1200.0, 1350.0), "{names:?}");
        assert!(movement.keeps_jumping && bot.boost.is_none(), "{names:?}");
        let jumps = bot.patterns[0].value.jumps.expect("it jumps");
        assert_eq!(jumps.held, Held::ByChance(1.0));
    }
}

/// A bot that a timer throws up now and then, each time as fast as the event says, jumps with the time and the chance of
/// that timer.
#[test]
fn bots_jump_by_timers() {
    for (time, chance) in [(1.0, 0.1), (0.1, 1.0), (0.35, 1.0), (2.0, 0.9)] {
        let bot = thrown(["TIMER", "JUMP"], time, chance);
        let movement = &bot.character.movement;
        assert_eq!(movement.jump_speed, Range::new(1200.0, 1350.0));
        assert!(bot.boost.is_none(), "{time} {chance}");
        let [timer, share] = tries(&bot.patterns[0].value, &bot).expect("it jumps");
        let errors = [timer / time - 1.0, share / chance - 1.0];
        assert!(
            errors.iter().all(|error| error.abs() < 1e-6),
            "{time} {chance}: {timer} {share}"
        );
    }
}

/// A bot that is only thrown up at some landings, or when it jumps by itself, does not bounce.
#[test]
fn others_do_not_bounce() {
    for (names, time, chance) in [
        (["ON LANDED", "JUMP"], 2.0, 0.5),
        (["TIMER", "JUMP"], 2.0, 0.0),
        (["ON JUMP", "JUMP"], 2.0, 1.0),
    ] {
        let bot = thrown(names, time, chance);
        assert!(!bot.character.movement.keeps_jumping, "{names:?}");
        assert!(bot.patterns[0].value.jumps.is_none(), "{names:?}");
    }
}
