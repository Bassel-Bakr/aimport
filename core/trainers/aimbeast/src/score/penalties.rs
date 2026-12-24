//! Takes points from the player when a bot dies by itself at the end of its life.

use crate::common::engine::FRAME;
use crate::common::events::write::NewEvent;
use contracts::model::profiles::Character;
use contracts::model::profiles::Range;

/// Names of the event that takes points away after a time.
const LATE: [&str; 2] = ["TIMER", "POINTS PENALTY"];

/// Returns the event that takes these points away just before the life time of a bot ends.
pub(crate) fn event(character: &Character, penalty: f64) -> Option<NewEvent> {
    let life = character.life()?;
    let time = (life - FRAME).max(FRAME);
    (penalty > 0.0).then(|| NewEvent {
        names: LATE,
        chance: 1.0,
        power: Some(penalty),
        interval: Some(Range::new(time, time)),
    })
}
