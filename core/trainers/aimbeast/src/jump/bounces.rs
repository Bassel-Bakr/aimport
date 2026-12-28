//! Reads bots that an event throws up again as soon as they land (docs/porting-followup.md, C-099).

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::common::events::read::{Event, take};
use contracts::scenario::profiles::{Held, Jumps, Movement, Range};

/// What starts an event at a landing.
const LANDED: &str = "ON LANDED";

/// Names of the events that throw a bot up from the ground.
const THROWS: [[&str; 2]; 3] = [
    [LANDED, "JUMP"],
    [LANDED, "JUMP (IN AIR)"],
    ["TIMER", "JUMP"],
];

/// Returns how fast an event throws a bot up at each landing, if it does.
fn thrown(event: &Event) -> Option<Range> {
    let powers = THROWS
        .into_iter()
        .find_map(|names| event.powers_of(names))?;
    let soon = AIMBEAST.jump_bounces.soon + AIMBEAST.common_lifts.rounding;
    let is_soon = event.trigger == LANDED || event.interval.max <= soon;
    (is_soon && event.chance == 1.0).then_some(powers)
}

/// Takes the event out of a list that throws a bot up at each landing, and adds its powers to the movement. Returns how the
/// bot holds its jump key for the same, which is always.
pub(crate) fn read(events: &mut Vec<Event>, movement: &mut Movement) -> Option<Jumps> {
    if movement.gravity <= 0.0 || movement.jetpack.is_some() {
        return None;
    }
    movement.jump_speed = take(events, thrown)?;
    movement.keeps_jumping = true;
    let time = AIMBEAST.jump_bounces.held;
    Some(Jumps {
        interval: Range::new(time, time),
        held: Held::ByChance(1.0),
    })
}
