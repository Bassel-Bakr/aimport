//! Says what the events of a bot let it do in a scenario that is played (docs/app.md).

use crate::common::events::read::{Event, all, events};
use crate::file::files::Profile;
use simulation::zones::acts::{Act, Ask, Axis, Cue, Deed};

/// The name of the flight in which a bot flies up and down by its own times.
const TIMED: &str = "V2 (LMP)";

/// Tells whether a bot flies up and down by its own times. The game only knows the name in these letters there (AB_M_BOT `UpdateNextMovementUD` 101098).
pub(crate) fn has_times(bot: &Profile) -> bool {
    bot.text("Fly System") == TIMED
}

/// Tells whether a bot has that flight without its times, because its name has other small or capital letters. Events still give it a direction, and it looks for a floor and a
/// ceiling, but nothing ever moves it (AB_M_BOT 48403, 73952 and 102184, and 52072 for what begins its way).
pub(crate) fn only_turns(bot: &Profile) -> bool {
    !has_times(bot) && bot.text("Fly System").eq_ignore_ascii_case(TIMED)
}

/// The names of what starts an event that the game also knows in small letters (AB_M_BOT 88330 to 88617).
const LOOSE_TRIGGERS: [&str; 4] = ["ON HIT", "ON DESTROY", "ON JUMP", "TIMER"];

/// The names of what an event does that the game also knows in small letters (AB_M_BOT 25173 to 27174).
const LOOSE_EFFECTS: [&str; 9] = [
    "JUMP",
    "JUMP (IN AIR)",
    "DESTROY",
    "TIME BONUS",
    "TIME PENALTY",
    "END MATCH",
    "FLY UP/DOWN",
    "SPEED UP/DOWN",
    "FREEZE",
];

/// Returns what an event of a bot lets it do, if that is played like in the game. The event does not know the room that the
/// bot needs above it for a push.
pub(crate) fn act(event: &Event) -> Option<Act> {
    Some(Act {
        cue: cue(event)?,
        chance: event.chance,
        deed: deed(event)?,
        pause: event.interval,
    })
}

/// Returns what all events of a bot let it do, in the order of their numbers. The game reads all of them but only binds those that
/// count. A bot that has answered to something as another bot goes on doing what the event with the same number says now, even if
/// this does not count (AB_M_BOT 5429, `InitEvents` 88219, `Unbind All Events Bindings` 7827).
pub(crate) fn acts(bot: &Profile) -> impl Iterator<Item = Act> {
    let count = events(bot).len();
    all(bot).enumerate().map(move |(index, event)| Act {
        cue: cue(&event).filter(|_| index < count).unwrap_or(Cue::Never),
        chance: event.chance,
        deed: deed(&event).unwrap_or(Deed::Nothing),
        pause: event.interval,
    })
}

/// Returns what starts an event, if the game knows its name as it is written.
fn cue(event: &Event) -> Option<Cue> {
    if !event.is_exact[0] && !LOOSE_TRIGGERS.contains(&event.trigger.as_str()) {
        return None;
    }
    Some(match event.trigger.as_str() {
        "TIMER" => Cue::Timer(event.interval),
        "ON SPAWN" => Cue::Spawn,
        "ON DESPAWN" => Cue::Despawn,
        "ON DESTROY" => Cue::Death,
        "ON HIT" => Cue::Hit,
        "ON JUMP" => Cue::Jump,
        "ON LANDED" => Cue::Land,
        "ON BLINK" => Cue::Dash,
        "ON LEAP" => Cue::Leap,
        "ON COLLISION" => Cue::Touch,
        "ON DIRECTION CHANGED (L/R)" => Cue::Aside,
        "ON DIRECTION CHANGED (F/B)" => Cue::Along,
        "ON DIRECTION CHANGED (U/D)" => Cue::Upright,
        _ => return None,
    })
}

/// Returns what an event does, if the game knows its name as it is written.
fn deed(event: &Event) -> Option<Deed> {
    if !event.is_exact[1] && !LOOSE_EFFECTS.contains(&event.effect.as_str()) {
        return None;
    }
    let power = event.power;
    Some(match event.effect.as_str() {
        "JUMP" => Deed::Push {
            speed: power,
            in_air: false,
            room: f64::NEG_INFINITY,
        },
        "JUMP (IN AIR)" => Deed::Push {
            speed: power,
            in_air: true,
            room: f64::NEG_INFINITY,
        },
        "FLY UP/DOWN" => Deed::Glide(power),
        "SPEED UP/DOWN" => Deed::Pace(power),
        "SPEED UP/DOWN (FLY)" => Deed::Lift(power),
        "FREEZE" => Deed::Stop(power),
        "SWITCH DIRECTION (L/R)" => Deed::Turn(Axis::Aside),
        "SWITCH DIRECTION (F/B)" => Deed::Turn(Axis::Along),
        "DESTROY" => Deed::Ask(Ask::Vanish, power),
        "UPDATE HEALTH" => Deed::Ask(Ask::Mend, power),
        "TIME BONUS" => Deed::Ask(Ask::Bonus, power),
        "TIME PENALTY" => Deed::Ask(Ask::Penalty, power),
        "END MATCH" => Deed::Ask(Ask::End, power),
        "POINTS BONUS" => Deed::Ask(Ask::Points, power),
        "POINTS PENALTY" => Deed::Ask(Ask::Fine, power),
        _ => return None,
    })
}

#[cfg(test)]
mod tests;
