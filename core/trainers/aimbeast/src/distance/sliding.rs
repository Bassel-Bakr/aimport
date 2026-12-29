//! Lets bots without friction push on through their distance (docs/porting-followup.md, C-038).

use crate::AIMBEAST;
use contracts::scenario::profiles::{Bot, Range, Swing};

/// Reason for a bot without friction that pushes on.
const PUSHES_ON: &str = "it also pushes ahead or back on its way through its distance, because Aimbeast would only push it half of the time outside otherwise";

/// Gives a bot that pushes on very short times of its own ahead and back, with which it always takes a direction. While it is within its distance, they
/// cancel each other out until it leaves that for the first time. Only bots that walk without friction get them. Others rest on their way back. Returns what is different then.
pub(crate) fn settle(bot: &mut Bot) -> Option<&'static str> {
    let movement = &bot.character.movement;
    let slides = movement.friction < AIMBEAST.distance_write.least_friction;
    let walks = movement.flight.is_none();
    if movement.tuning.ends.is_none() || !slides || !walks {
        return None;
    }
    let time = Range::new(
        AIMBEAST.distance_write.last_way,
        AIMBEAST.distance_write.last_way,
    );
    let swing = Swing {
        there: time,
        back: time,
        ..Swing::default()
    };
    let patterns = bot.patterns.iter_mut().map(|pattern| &mut pattern.value);
    let kept = patterns.filter(|it| it.distance.is_some() && it.forward.is_none());
    let kept = kept.map(|pattern| pattern.forward = Some(swing));
    (kept.count() > 0).then_some(PUSHES_ON)
}

#[cfg(test)]
mod tests;
