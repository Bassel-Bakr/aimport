//! Takes points from the player when a bot dies by itself at the end of its life.

use super::events::NewEvent;
use crate::games::aimbeast::bots::FRAME;
use crate::model::profiles::{Character, Range};

/// Names of the event that takes points away after a time.
const LATE: [&str; 2] = ["TIMER", "POINTS PENALTY"];

/// Returns the event that takes these points away just before the life time of a bot ends.
pub(super) fn event(character: &Character, penalty: f64) -> Option<NewEvent> {
    let life = character.life()?;
    let time = (life - FRAME).max(FRAME);
    (penalty > 0.0).then(|| NewEvent {
        names: LATE,
        chance: 1.0,
        power: Some(penalty),
        interval: Some(Range::new(time, time)),
    })
}
