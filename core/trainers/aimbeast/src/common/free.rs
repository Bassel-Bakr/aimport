//! Tells which bots go to and fro without ever touching something (docs/porting-followup.md, C-051).

#[cfg(test)]
mod tests;

use contracts::scenario::map::Area;
use contracts::scenario::profiles::{Bot, Half, Range, Start, Swing};
use geometry::space::Point;
use physics::obstacles::{Capsule, Obstacles};

/// Tells whether a bot that flies up and down by even times, and maybe to its sides with that, has a free way between both ends from each of its places. Nothing else may turn it around.
pub(crate) fn is_free(bot: &Bot, areas: &[Area], obstacles: &Obstacles) -> bool {
    let Some(ways) = ways(bot) else {
        return false;
    };
    let hitbox = &bot.character.hitbox;
    let size = [hitbox.radius, hitbox.height / 2.0];
    let mut all = areas
        .iter()
        .flat_map(|area| ways.map(|way| (area, area.rotation.axes()[1] * -way[0], way[1])));
    all.all(|(area, aside, up)| {
        let body = Capsule::upright(area.position, size);
        let way = aside + Point::new(0.0, 0.0, up);
        obstacles.first_stop(&body, way).is_none()
    })
}

/// Tells whether a bot flies along a slope to and fro, so that both parts of its movement always turn around together.
pub(crate) fn is_slanted(bot: &Bot) -> bool {
    let is_whole = matches!(&bot.patterns[..], [pattern] if pattern.value.sideways.is_some());
    is_whole && bot.character.movement.speed > 0.0 && ways(bot).is_some()
}

/// Returns how far a bot gets to its left and up on its first way, and then on the next one, both from its start. There is nothing if its ways are not even, or if something else can change them.
fn ways(bot: &Bot) -> Option<[[f64; 2]; 2]> {
    let movement = &bot.character.movement;
    let flight = movement.flight?;
    let patterns = || bot.patterns.iter().map(|pattern| &pattern.value);
    let is_led = patterns().any(|own| {
        own.jumps.is_some()
            || own.reaction.is_some()
            || own.walls.is_some()
            || own.distance.is_some()
            || own.forward.is_some()
    });
    let first = patterns().next()?;
    let up = first.upward?;
    let is_same = |own: &Swing| [own.there, own.back] == [up.there, up.back];
    let is_even = up.there == up.back
        && up.there.min == up.there.max
        && up.pause.max == 0.0
        && patterns().all(|own| own.upward.as_ref().is_some_and(is_same))
        && patterns().all(|own| own.sideways.as_ref().is_none_or(is_same));
    if is_led || !is_even || flight.up_speed != flight.down_speed {
        return None;
    }
    let time = up.there.mean();
    let begun = up.first.map_or(time, Range::mean);
    let ends = |speed: f64, gain: f64, start: Option<Start>| {
        let side = match start?.half {
            Half::There => 1.0,
            Half::Back => -1.0,
        };
        let turn = if gain > 0.0 {
            speed * speed / gain
        } else {
            0.0
        };
        let there = speed * begun;
        let back = there - (speed * time - turn);
        Some([there, back].map(|end| side * end))
    };
    let rise = ends(flight.up_speed, flight.up_acceleration, first.first.upward)?;
    let aside = match first.sideways {
        Some(_) if movement.speed > 0.0 => ends(
            movement.speed * movement.directions.sideways,
            movement.acceleration,
            first.first.sideways,
        )?,
        _ => [0.0; 2],
    };
    Some([[aside[0], rise[0]], [aside[1], rise[1]]])
}
