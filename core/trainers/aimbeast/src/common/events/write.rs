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

/// Triggers that go on counting for the next bot in the same place, which then does what its own event with that number says (docs/app.md, "Triggers that stay"). They
/// get the last number, where other bots have nothing.
const STAYING: [&str; 2] = ["ON DIRECTION CHANGED (F/B)", "ON DIRECTION CHANGED (U/D)"];

/// Returns the records of the events of a bot. A number without an event gets no chance, because a trigger of an earlier bot in the same place may still call it. The bot may need two for its pushes up and its jumps, two
/// to wait for a hit or one for its whole speed, and two to turn around at hits. The last one of all
/// these, which turns it around between ahead and back, is left out if there is no place for it.
pub(crate) fn records(
    mut events: Vec<NewEvent>,
    reasons: &mut Vec<&'static str>,
) -> Vec<NamedValue> {
    reasons.extend((events.len() > SLOTS.len()).then_some(TOO_MANY));
    events.truncate(SLOTS.len());
    let stays = |event: &NewEvent| STAYING.contains(&event.names[0]);
    events.sort_by_key(stays);
    let last = events.last().is_some_and(stays);
    let unused = events.len() - usize::from(last)..SLOTS.len() - usize::from(last);
    let mut records = Vec::from_iter(SLOTS[unused].iter().map(|slot| (slot[2], number(0.0))));
    if events.is_empty() {
        return records;
    }
    let count = if last { SLOTS.len() } else { events.len() };
    records.extend([
        ("EnableEvents?", Value::Bool(true)),
        ("EventsCount", number(count as f64)),
    ]);
    let end = events.pop_if(|event| stays(event));
    let slots = SLOTS.iter().zip(&events);
    for (slot, event) in slots.chain(SLOTS.last().zip(end.as_ref())) {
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
