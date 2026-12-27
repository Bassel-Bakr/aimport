//! Tests for what the events of a bot let it do when it is played.

use super::*;
use crate::common::events::read::events;
use crate::file::format::Value;
use crate::file::parts::{number, text};
use crate::file::presets::BOT_RECORDS;
use crate::file::schema::BOT;
use crate::recorded::{NAME, file, with_files};
use contracts::scenario::profiles::Range;

/// Returns what an event of a bot with a flight system lets it do. The event has a chance, 2 to 4 s and strengths from 1 to 3.
fn played([trigger, effect]: [&'static str; 2], system: &'static str, chance: f64) -> Option<Act> {
    let records = vec![
        ("EnableEvents?", Value::Bool(true)),
        ("EventsCount", number(1.0)),
        ("EventTrigger_1", text(trigger)),
        ("EventTriggered_1", text(effect)),
        ("EventChance_1", number(chance)),
        ("EventRandomizeInterval_1?", Value::Bool(true)),
        ("EventInterval_1", number(2.0)),
        ("EventIntervalMax_1", number(4.0)),
        ("EventIsRandomized_1?", Value::Bool(true)),
        ("EventPowerMin_1", number(1.0)),
        ("EventPowerMax_1", number(3.0)),
        ("Fly System", text(system)),
    ];
    with_files(&[file(&BOT, records)], |files| {
        let bot = files.load(&BOT, &BOT_RECORDS, NAME);
        act(&events(&bot)[0], &bot)
    })
}

/// Each start of an event is heard as what it is, and the time of a timer lies between both of its times.
#[test]
fn events_start_at_their_moments() {
    let starts = [
        ("TIMER", Cue::Timer(Range::new(2.0, 4.0))),
        ("ON SPAWN", Cue::Spawn),
        ("ON HIT", Cue::Hit),
        ("ON JUMP", Cue::Jump),
        ("ON LANDED", Cue::Land),
        ("ON BLINK", Cue::Dash),
        ("ON COLLISION", Cue::Touch),
        ("ON DIRECTION CHANGED (L/R)", Cue::Aside),
        ("ON DIRECTION CHANGED (F/B)", Cue::Along),
        ("ON DIRECTION CHANGED (U/D)", Cue::Upright),
    ];
    for (name, cue) in starts {
        let act = played([name, "FREEZE"], "V1", 0.5).expect("the event is played");
        assert_eq!((act.cue, act.chance), (cue, 0.5), "{name}");
    }
    assert_eq!(played(["ON DESTROY", "FREEZE"], "V1", 0.5), None);
}

/// Each effect does what its name says with its strengths. Those that do not move a bot are not played.
#[test]
fn events_do_what_their_names_say() {
    let power = Range::new(1.0, 3.0);
    let push = |in_air| Deed::Push {
        speed: power,
        in_air,
    };
    let effects = [
        ("JUMP", Some(push(false))),
        ("JUMP (IN AIR)", Some(push(true))),
        ("FLY UP/DOWN", Some(Deed::Glide(power))),
        ("SPEED UP/DOWN", Some(Deed::Pace(power))),
        ("SPEED UP/DOWN (FLY)", Some(Deed::Lift(power))),
        ("FREEZE", Some(Deed::Stop(power))),
        ("SWITCH DIRECTION (L/R)", Some(Deed::Turn(Axis::Aside))),
        ("SWITCH DIRECTION (F/B)", Some(Deed::Turn(Axis::Along))),
        ("UPDATE HEALTH", None),
        ("POINTS BONUS", None),
    ];
    for (name, deed) in effects {
        let act = played(["TIMER", name], "V1", 1.0);
        assert_eq!(act.map(|act| act.deed), deed, "{name}");
    }
    assert_eq!(played(["TIMER", "FLY UP/DOWN"], "V2 (LMP)", 1.0), None);
}

/// A new speed for each jump belongs to how the bot jumps. If it only comes by chance, it is an act of its own.
#[test]
fn sure_speeds_of_jumps_are_no_acts() {
    let jump = |chance| played(["ON JUMP", "JUMP"], "V1", chance);
    assert_eq!(jump(1.0), None);
    let deed = Deed::Push {
        speed: Range::new(1.0, 3.0),
        in_air: true,
    };
    assert_eq!(jump(0.5).map(|act| act.deed), Some(deed));
}
