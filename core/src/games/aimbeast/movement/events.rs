//! Writes the events that make a bot do something.

use crate::games::aimbeast::format::Value;
use crate::games::aimbeast::parts::{NamedValue, number, text};

/// An event of a new bot.
pub(super) struct NewEvent {
    /// Names of what starts it and of what it does.
    pub names: [&'static str; 2],
    /// Chance that it does that each time.
    pub chance: f64,
    /// Its power, if it needs one.
    pub power: Option<f64>,
}

/// Returns the records of a bot for the event with a number: what starts it, what it does, its
/// chance, whether its power is random, and its lowest and highest power.
macro_rules! slot {
    ($number:literal) => {
        [
            concat!("EventTrigger_", $number),
            concat!("EventTriggered_", $number),
            concat!("EventChance_", $number),
            concat!("EventIsRandomized_", $number, "?"),
            concat!("EventPowerMin_", $number),
            concat!("EventPowerMax_", $number),
        ]
    };
}

/// Records of the events that a bot may need: two for its jumps, and two for hits.
const SLOTS: [[&str; 6]; 4] = [slot!("1"), slot!("2"), slot!("3"), slot!("4")];

/// Returns the records of all events of a bot.
pub(super) fn records(events: &[NewEvent]) -> Vec<NamedValue> {
    if events.is_empty() {
        return Vec::new();
    }
    let mut records = vec![
        ("EnableEvents?", Value::Bool(true)),
        ("EventsCount", number(events.len() as f64)),
    ];
    for ([trigger, effect, chance, is_random, min, max], event) in SLOTS.iter().zip(events) {
        records.extend([
            (*trigger, text(event.names[0])),
            (*effect, text(event.names[1])),
            (*chance, number(event.chance)),
        ]);
        if let Some(power) = event.power {
            records.extend([
                (*is_random, Value::Bool(false)),
                (*min, number(power)),
                (*max, number(power)),
            ]);
        }
    }
    records
}
