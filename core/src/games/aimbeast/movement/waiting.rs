//! Writes and reads how a bot waits for a hit before it moves, and how one that hits slow down gets
//! its speed back.
//!
//! The game has no setting for that, but an event can change the speed of a bot without an end.
//! So one event stops it each time that it appears, and another one gives it its whole speed at
//! each hit that does not kill it. Neither of them changes how it jumps or flies up and down.
//!
//! A slow-down by the hit that kills a bot lasts into its next life, because the game does not load
//! the speed again. So an event gives a bot its whole speed each time that it appears. This rests on
//! two assumptions about parts of the game that nobody has read (docs/porting-followup.md, C-028).

use super::events::NewEvent;
use super::read::{Event, take};
use crate::model::profiles::Bot;

/// The event that stops a bot when it appears.
const STOP: NewEvent = NewEvent {
    names: ["ON SPAWN", "SPEED UP/DOWN"],
    chance: 1.0,
    power: Some(0.0),
    interval: None,
};

/// The event that gives a bot its whole speed when it is hit.
const START: NewEvent = NewEvent {
    names: ["ON HIT", "SPEED UP/DOWN"],
    chance: 1.0,
    power: Some(1.0),
    interval: None,
};

/// The event that gives a bot its whole speed when it appears.
const RESTORE: NewEvent = NewEvent {
    names: STOP.names,
    ..START
};

/// Reason for a bot that waits, but not with everything that it does.
const EARLY: &str = "it also jumps or flies up and down before the first hit in Aimbeast";

/// Tells whether a bot needs events because it waits and then moves.
pub(super) fn is_needed(bot: &Bot) -> bool {
    bot.waits && bot.moves_level()
}

/// Returns the events of a bot that waits and then moves, or that hits slow down. If no hit leaves
/// a waiting bot alive, it only has to stop.
pub(super) fn events(
    bot: &Bot,
    can_hurt: bool,
    is_slowed: bool,
) -> impl Iterator<Item = NewEvent> + use<> {
    let waits = is_needed(bot);
    let events = [
        (STOP, waits),
        (START, waits && can_hurt),
        (RESTORE, !waits && is_slowed && bot.moves_level()),
    ];
    let events = events.into_iter().filter(|(_, is_needed)| *is_needed);
    events.map(|(event, _)| event)
}

/// Returns the reason for a bot that waits and also jumps or flies up and down.
pub(in crate::games::aimbeast) fn early_moves(bot: &Bot) -> Option<&'static str> {
    (bot.waits && bot.moves_up()).then_some(EARLY)
}

/// Takes the two events of a bot that waits out of a list, and tells whether both were there. An
/// event that only gives a bot its own speed when it appears changes nothing, so it goes, too.
pub(super) fn read(events: &mut Vec<Event>) -> bool {
    take(events, |event| event.is_same(&RESTORE).then_some(()));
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
