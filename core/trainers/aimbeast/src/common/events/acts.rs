//! Says what the events of a bot let it do in a scenario that is played (docs/app.md).

use crate::common::events::read::Event;
use crate::file::files::Profile;
use simulation::zones::acts::{Act, Axis, Cue, Deed};

/// Tells whether a bot flies up and down by its own times.
pub(crate) fn has_times(bot: &Profile) -> bool {
    bot.text("Fly System").eq_ignore_ascii_case("V2 (LMP)")
}

/// Returns what an event of a bot lets it do, if that is played like in the game. The event does not know the room that the
/// bot needs above it for a push.
pub(crate) fn act(event: &Event) -> Option<Act> {
    let cue = match event.trigger.as_str() {
        "TIMER" => Cue::Timer(event.interval),
        "ON SPAWN" => Cue::Spawn,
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
    };
    let power = event.power;
    let deed = match event.effect.as_str() {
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
        _ => return None,
    };
    let chance = event.chance;
    Some(Act { cue, chance, deed })
}

#[cfg(test)]
mod tests;
