//! Reads the pushes up and the stops that the timers of a bot bring, and writes its stops as such
//! events (docs/porting-followup.md, C-049).
//!
//! A timer starts when the bot appears, so the first event comes after a whole interval. A stop sets
//! the speed of the bot to 0 for the time that its power gives, and then back to its own speed. A push
//! up in the air sets the speed up to its power. One that only works on the ground waits for the next
//! time of the timer after a landing.

use crate::common::events::read::Event;
use crate::common::events::read::take;
use crate::common::events::write::NewEvent;
use crate::file::files::Profile;
use contracts::model::Sourced;
use contracts::model::profiles::Boost;
use contracts::model::profiles::Bot;
use contracts::model::profiles::Freeze;
use contracts::model::profiles::Movement;
use contracts::model::profiles::Range;

/// Names of an event that pushes a bot up when its timer ends, even in the air.
const AIR_JUMP: [&str; 2] = ["TIMER", "JUMP (IN AIR)"];

/// Names of an event that pushes a bot up when its timer ends, if it is on the ground.
const JUMP: [&str; 2] = ["TIMER", "JUMP"];

/// Names of an event that stops a bot for a time when its timer ends.
const FREEZE: [&str; 2] = ["TIMER", "FREEZE"];

/// Reason for stops of random length.
const SAME_TIME: &str = "its stops all last as long as their mean";

/// Reason for a bot that stops before its first pause is over.
const EARLY: &str = "it waits for a whole pause before its first stop";

/// Takes the first event out of a list by which a timer pushes a bot that falls up, always as fast,
/// and returns that push.
pub(crate) fn boost(
    events: &mut Vec<Event>,
    bot: &Profile,
    movement: &Movement,
) -> Option<Sourced<Boost>> {
    if movement.gravity == 0.0 {
        return None;
    }
    take(events, |event| {
        let kinds = [(AIR_JUMP, true), (JUMP, false)];
        let (speed, names, in_air) = kinds.into_iter().find_map(|(names, in_air)| {
            event.power_of(names).map(|speed| (speed, names, in_air))
        })?;
        let (pause, _) = event.timed(names)?;
        let boost = Boost {
            speed,
            along: None,
            in_air,
            health: 0.0,
            pause,
            delay: if in_air {
                Range::default()
            } else {
                Range::new(0.0, pause.max)
            },
            waits: true,
        };
        Some(event.sourced(bot, boost))
    })
}

/// Takes the first event out of a list by which a timer stops a bot, and returns that stop.
pub(crate) fn freeze(events: &mut Vec<Event>, bot: &Profile) -> Option<Sourced<Freeze>> {
    take(events, |event| {
        let (pause, time) = event.timed(FREEZE)?;
        let freeze = Freeze {
            time: Range::new(time.min.max(0.0), time.max),
            pause,
            waits: true,
        };
        (time.max > 0.0).then(|| event.sourced(bot, freeze))
    })
}

/// Returns the event that stops a bot again and again, if it does.
pub(crate) fn event(bot: &Bot) -> Option<NewEvent> {
    let freeze = &bot.freeze.as_ref()?.value;
    Some(NewEvent {
        names: FREEZE,
        chance: 1.0,
        power: Some(freeze.time.mean()),
        interval: Some(freeze.pause),
    })
}

/// Says what the event cannot do like the stops of a bot.
pub(crate) fn losses(freeze: &Freeze) -> Vec<&'static str> {
    let losses = [
        (freeze.time.min < freeze.time.max, SAME_TIME),
        (!freeze.waits, EARLY),
    ];
    let losses = losses.into_iter().filter(|(is_lost, _)| *is_lost);
    losses.map(|(_, reason)| reason).collect()
}
