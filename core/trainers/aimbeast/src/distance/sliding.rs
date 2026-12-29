//! Lets bots without friction push on through their distance (docs/porting-followup.md, C-038).

use crate::AIMBEAST;
use contracts::scenario::profiles::{Bot, Range, Swing};

/// Gives a bot that pushes on very short times of its own ahead and back, with which it always takes a direction. While it is within its distance, they
/// cancel each other out until it leaves that for the first time. Only bots that walk without friction get them. Others rest on their way back.
pub(crate) fn settle(bot: &mut Bot) {
    let movement = &mut bot.character.movement;
    let slides = movement.friction < AIMBEAST.distance_write.least_friction;
    let walks = movement.flight.is_none();
    movement.pushes_on = movement.pushes_on.filter(|_| slides && walks);
    if movement.pushes_on.is_none() {
        return;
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
    kept.for_each(|pattern| pattern.forward = Some(swing));
}

#[cfg(test)]
mod tests;
