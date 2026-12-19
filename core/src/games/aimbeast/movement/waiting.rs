//! Writes and reads how a bot waits for a hit before it moves.
//!
//! The game has no setting for that, but an event can change the speed of a bot without an end.
//! So one event stops it each time that it appears, and another one gives it its whole speed at
//! each hit that does not kill it. Neither of them changes how it jumps or flies up and down.

use super::events::NewEvent;
use super::read::{Event, take};
use crate::model::profiles::Bot;

/// The event that stops a bot when it appears.
const STOP: NewEvent = NewEvent {
    names: ["ON SPAWN", "SPEED UP/DOWN"],
    chance: 1.0,
    power: Some(0.0),
};

/// The event that gives a bot its whole speed when it is hit.
const START: NewEvent = NewEvent {
    names: ["ON HIT", "SPEED UP/DOWN"],
    chance: 1.0,
    power: Some(1.0),
};

/// Reason for a bot that waits, but not with everything that it does.
const EARLY: &str = "it also jumps or flies up and down before the first hit in Aimbeast";

/// Tells whether a bot needs events because it waits and then moves.
pub(super) fn is_needed(bot: &Bot) -> bool {
    bot.waits && bot.moves_level()
}

/// Returns the events of a bot that waits and then moves. If no hit leaves it alive, it only has
/// to stop.
pub(super) fn events(bot: &Bot, can_hurt: bool) -> impl Iterator<Item = NewEvent> + use<> {
    let waits = is_needed(bot);
    let events = [(STOP, waits), (START, waits && can_hurt)];
    let events = events.into_iter().filter(|(_, is_needed)| *is_needed);
    events.map(|(event, _)| event)
}

/// Returns the reason for a bot that waits and also jumps or flies up and down.
pub(in crate::games::aimbeast) fn early_moves(bot: &Bot) -> Option<&'static str> {
    (bot.waits && bot.moves_up()).then_some(EARLY)
}

/// Takes the two events of a bot that waits out of a list, and tells whether both were there.
pub(super) fn read(events: &mut Vec<Event>) -> bool {
    let waits = [STOP, START]
        .iter()
        .all(|wanted| events.iter().any(|event| event.is_same(wanted)));
    if waits {
        for wanted in [STOP, START] {
            take(events, |event| event.is_same(&wanted).then_some(()));
        }
    }
    waits
}
