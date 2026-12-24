//! Writes and reads how a bot waits for a hit before it moves, and how one that hits slow down gets
//! its speed back.
//!
//! The game has no setting for that, but an event can change the speed of a bot without an end.
//! So one event stops it each time that it appears, and another one gives it its whole speed at
//! each hit that does not kill it. Two more do the same for its flight up and down. None of them changes how
//! it jumps.
//!
//! A slow-down by the hit that kills a bot lasts into its next life, because the game does not load
//! the speed again. So an event gives a bot its whole speed each time that it appears. This rests on
//! two assumptions about parts of the game that nobody has read (docs/porting-followup.md, C-028).

use crate::common::events::write::NewEvent;
use crate::read::movement::Event;
use crate::read::movement::take;
use contracts::model::profiles::Bot;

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

/// The event that stops the flight of a bot up and down when it appears.
const HOVER: NewEvent = NewEvent {
    names: ["ON SPAWN", "SPEED UP/DOWN (FLY)"],
    ..STOP
};

/// The event that gives a bot its whole speed up and down when it is hit.
const RISE: NewEvent = NewEvent {
    names: ["ON HIT", "SPEED UP/DOWN (FLY)"],
    ..START
};

/// Most events that a bot can have.
const MOST: usize = 5;

/// Reason for a bot that waits, but not with everything that it does.
const EARLY: &str = "it also jumps or flies up and down before the first hit in Aimbeast";

/// Tells whether a bot needs events because it waits and then moves.
pub(crate) fn is_needed(bot: &Bot) -> bool {
    bot.waits && bot.moves_level()
}

/// Returns the events of a bot that waits and then moves, or that hits slow down. If no hit leaves
/// a waiting bot alive, it only has to stop.
pub(crate) fn events(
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

/// Returns the events of a bot that waits and then flies up and down, if there is a place for them next
/// to those for its level movement and some others.
pub(crate) fn flights(bot: &Bot, can_hurt: bool, others: usize) -> Vec<NewEvent> {
    let mut patterns = bot.patterns.iter().map(|pattern| &pattern.value);
    let flies = bot.character.movement.flight.is_some()
        && bot.boost.is_none()
        && patterns.all(|pattern| pattern.upward.is_some() && pattern.jumps.is_none());
    let level = if is_needed(bot) { 2 } else { 0 };
    if !bot.waits || !flies || others + level + 2 > MOST {
        return Vec::new();
    }
    let rise = can_hurt.then_some(RISE);
    [HOVER].into_iter().chain(rise).collect()
}

/// Returns the reason for a bot that waits and also jumps or flies up and down.
pub(crate) fn early_moves(bot: &Bot) -> Option<&'static str> {
    (bot.waits && bot.moves_up()).then_some(EARLY)
}

/// Takes the two events of a bot that waits out of a list, and tells whether both were there. An
/// event that only gives a bot its own speed when it appears changes nothing, so it goes, too.
pub(crate) fn read(events: &mut Vec<Event>) -> bool {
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

/// Takes the two events of a bot whose flight up and down waits out of a list, and tells whether both
/// were there.
pub(crate) fn read_flight(events: &mut Vec<Event>) -> bool {
    let waits = [HOVER, RISE]
        .iter()
        .all(|wanted| events.iter().any(|event| event.is_same(wanted)));
    if waits {
        for wanted in [HOVER, RISE] {
            take(events, |event| event.is_same(&wanted).then_some(()));
        }
    }
    waits
}
