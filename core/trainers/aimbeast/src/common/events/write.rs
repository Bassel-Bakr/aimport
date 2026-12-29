//! Writes the events that make a bot do something.

use crate::file::format::Value;
use crate::file::parts::{NamedValue, number, text};
use contracts::scenario::profiles::{Bot, Range};

/// An event of a new bot.
pub(crate) struct NewEvent {
    /// Names of what starts it and of what it does.
    pub names: [&'static str; 2],
    /// Chance that it does that each time.
    pub chance: f64,
    /// Its lowest and highest power, if it needs one. Each time draws its own.
    pub power: Option<Range>,
    /// Time from one to the next, if a timer starts it.
    pub interval: Option<Range>,
}

/// Returns the records of a bot for the event with a number: what starts it, what it does, its
/// chance, whether its power is random, its lowest and highest power, whether the time of its timer is
/// random, and the ends of that.
macro_rules! slot {
    ($number:literal) => {
        [
            concat!("EventTrigger_", $number),
            concat!("EventTriggered_", $number),
            concat!("EventChance_", $number),
            concat!("EventIsRandomized_", $number, "?"),
            concat!("EventPowerMin_", $number),
            concat!("EventPowerMax_", $number),
            concat!("EventRandomizeInterval_", $number, "?"),
            concat!("EventInterval_", $number),
            concat!("EventIntervalMax_", $number),
        ]
    };
}

/// Records of all events that a bot can have.
pub(crate) const SLOTS: [[&str; 9]; 5] =
    [slot!("1"), slot!("2"), slot!("3"), slot!("4"), slot!("5")];

/// Reason for a bot that needs one more event than it can have.
const TOO_MANY: &str = "hits do not turn it around between ahead and back, because an Aimbeast \
                        bot has at most 5 events";

/// Returns the records of the events of a bot. It may need two for its pushes up and its jumps, two
/// to wait for a hit or one for its whole speed, and two to turn around at hits. The last one of all
/// these, which turns it around between ahead and back, is left out if there is no place for it.
pub(crate) fn records(
    mut events: Vec<NewEvent>,
    reasons: &mut Vec<&'static str>,
) -> Vec<NamedValue> {
    if events.is_empty() {
        return Vec::new();
    }
    reasons.extend((events.len() > SLOTS.len()).then_some(TOO_MANY));
    events.truncate(SLOTS.len());
    let mut records = vec![
        ("EnableEvents?", Value::Bool(true)),
        ("EventsCount", number(events.len() as f64)),
    ];
    for (slot, event) in SLOTS.iter().zip(&events) {
        let [
            trigger,
            effect,
            chance,
            is_random,
            weakest,
            strongest,
            times @ ..,
        ] = slot;
        records.extend([
            (*trigger, text(event.names[0])),
            (*effect, text(event.names[1])),
            (*chance, number(event.chance)),
        ]);
        if let Some(Range { min, max }) = event.power {
            records.extend([
                (*is_random, Value::Bool(min < max)),
                (*weakest, number(min)),
                (*strongest, number(max)),
            ]);
        }
        if let Some(Range { min, max }) = event.interval {
            let [varies, shortest, longest] = times;
            records.extend([
                (*varies, Value::Bool(min < max)),
                (*shortest, number(min)),
                (*longest, number(max)),
            ]);
        }
    }
    records
}

/// Tells whether a bot needs events because it waits and then moves.
pub(crate) fn must_wait(bot: &Bot) -> bool {
    bot.waits && bot.moves_level()
}
