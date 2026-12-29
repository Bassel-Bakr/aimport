//! Tests of bots that bounce.

use crate::file::format::Value;
use crate::file::parts::{NamedValue, number, text};
use crate::recorded::{moving, read_bot};
use contracts::scenario::profiles::{Bot, Held, Range};

/// Returns a bot that falls and has an event with these names, this time and this chance.
fn thrown(names: [&'static str; 2], time: f64, chance: f64) -> Bot {
    with_profile(names, time, chance, Vec::new())
}

/// Returns such a bot whose movement profile has some records.
fn with_profile(
    [trigger, effect]: [&'static str; 2],
    time: f64,
    chance: f64,
    profile: Vec<NamedValue>,
) -> Bot {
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
    read_bot([moving(), records].concat(), profile).value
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

/// The own jumps of a bot never come again once an event throws it up at each landing. With a timer, both may come.
#[test]
fn only_events_at_landings_replace_own_jumps() {
    for (names, throws) in [
        (["ON LANDED", "JUMP (IN AIR)"], true),
        (["TIMER", "JUMP"], false),
    ] {
        let profile = vec![
            ("CanJump?", Value::Bool(true)),
            ("JumpTimer", number(0.5)),
            ("JumpChance", number(0.5)),
            ("JumpMaxCount", Value::Int(3)),
        ];
        let bot = with_profile(names, 0.01, 1.0, profile);
        let movement = &bot.character.movement;
        assert_eq!(
            movement.jump_speed == Range::new(1200.0, 1350.0),
            throws,
            "{names:?}"
        );
        assert_eq!(movement.air_jumps.is_none(), throws, "{names:?}");
        assert_eq!(movement.keeps_jumping, throws, "{names:?}");
    }
}

/// A bot that a timer throws up now and then, each time as fast as the event says, jumps itself with these
/// powers. How often it does so is up to `counts`.
#[test]
fn bots_jump_by_timers() {
    for (time, chance) in [(1.0, 0.1), (0.1, 1.0), (0.35, 1.0), (2.0, 0.9)] {
        let bot = thrown(["TIMER", "JUMP"], time, chance);
        let movement = &bot.character.movement;
        assert_eq!(movement.jump_speed, Range::new(1200.0, 1350.0));
        assert!(bot.boost.is_none(), "{time} {chance}");
        assert!(bot.patterns[0].value.jumps.is_some(), "{time} {chance}");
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

/// Returns a bot that falls slowly, with two timers that each throw it up always as fast: the names of their effects and their times.
fn thrown_twice(timers: [(&'static str, f64); 2]) -> Bot {
    let [(first, first_time), (second, second_time)] = timers;
    let records = vec![
        ("GravityScale", number(0.05)),
        ("EnableEvents?", Value::Bool(true)),
        ("EventsCount", number(2.0)),
        ("EventTrigger_1", text("TIMER")),
        ("EventTriggered_1", text(first)),
        ("EventInterval_1", number(first_time)),
        ("EventChance_1", number(1.0)),
        ("EventPowerMin_1", number(200.0)),
        ("EventRandomizeInterval_1?", Value::Bool(false)),
        ("EventIsRandomized_1?", Value::Bool(false)),
        ("EventTrigger_2", text("TIMER")),
        ("EventTriggered_2", text(second)),
        ("EventInterval_2", number(second_time)),
        ("EventChance_2", number(1.0)),
        ("EventPowerMin_2", number(200.0)),
        ("EventRandomizeInterval_2?", Value::Bool(false)),
        ("EventIsRandomized_2?", Value::Bool(false)),
    ];
    read_bot([moving(), records].concat(), Vec::new()).value
}

/// A bot with a timer for the ground and another one for the air jumps for the first one and pushes itself up for the second one,
/// whichever comes first in the file.
#[test]
fn bots_keep_both_timers() {
    let timers = [("JUMP", 0.01), ("JUMP (IN AIR)", 0.5)];
    for timers in [timers, [timers[1], timers[0]]] {
        let bot = thrown_twice(timers);
        let boost = bot.boost.as_ref().expect("it pushes itself up").value;
        assert!(boost.in_air && boost.speed == 200.0, "{timers:?}");
        assert_eq!(boost.pause, Range::new(0.5, 0.5), "{timers:?}");
        let movement = &bot.character.movement;
        assert_eq!(movement.jump_speed, Range::new(200.0, 200.0), "{timers:?}");
        let jumps = bot.patterns[0].value.jumps.expect("it jumps");
        assert_eq!(jumps.held, Held::ByChance(1.0), "{timers:?}");
    }
}
