//! Takes the tilt out of spawn points (docs/porting-followup.md, C-018).
//!
//! A spawn point that looks up or down leans its bot or the player for the whole life in this game, and a body that lies flat hardly walks (0x1429f7220). In the source, the keys lead along the axes of the tilted body, of which the level part counts. So a bot that only moves to its sides keeps the direction of its right side, and anybody else the one of its front.

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use contracts::scenario::Scenario;
use contracts::scenario::map::SpawnGroup;
use contracts::scenario::profiles::{Bot, Pattern};
use geometry::space::Rotation;

/// Returns a scenario with level spawn points, or nothing if they already are. Those of bots that fly keep their tilt, because it can be the way of their flight.
pub(crate) fn settle(scenario: &Scenario) -> Option<Scenario> {
    let is_so = |name: &String, test: fn(&Bot) -> bool| {
        let mut kinds = scenario.bots.value.kinds.iter();
        let kind = kinds.find(|kind| kind.name == *name);
        let bot = kind.and_then(|kind| kind.profile.as_ref());
        bot.is_some_and(|bot| test(&bot.value))
    };
    let flies = |bot: &Bot| bot.character.movement.flight.is_some();
    let walks = |group: &&mut SpawnGroup| !group.bots.iter().any(|name| is_so(name, flies));
    let mut new = scenario.clone();
    let map = &mut new.geometry.as_mut()?.value;
    let mut is_changed = false;
    for group in map.spawn_groups.iter_mut().filter(walks) {
        let to_sides = group.bots.iter().all(|name| is_so(name, only_strafes));
        for area in &mut group.areas {
            is_changed |= stand(&mut area.rotation, to_sides);
        }
    }
    for spawn in &mut map.player_spawns {
        is_changed |= stand(&mut spawn.rotation, false);
    }
    is_changed.then_some(new)
}

/// Tells whether a bot only moves to its sides.
fn only_strafes(bot: &Bot) -> bool {
    let mut patterns = bot.patterns.iter().map(|pattern| &pattern.value);
    let is_so = |pattern: &Pattern| pattern.sideways.is_some() && pattern.forward.is_none();
    !bot.patterns.is_empty() && patterns.all(is_so)
}

/// Makes a rotation level, and tells whether it was not. Its right side or its front keeps its direction. Without a front that leads anywhere, only the right side can.
fn stand(rotation: &mut Rotation, to_sides: bool) -> bool {
    let [front, ..] = rotation.axes();
    if front.z == 0.0 {
        return false;
    }
    let is_vertical = front.z.abs() > AIMBEAST.spawn_level.vertical;
    let [_, _, yaw] = rotation.degrees();
    *rotation = if to_sides || is_vertical {
        rotation.level()
    } else {
        Rotation::from_degrees(0.0, 0.0, yaw)
    };
    true
}
