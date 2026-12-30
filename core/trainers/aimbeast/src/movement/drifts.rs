//! Lets bots fly straight on that nothing steers or slows down in the air (docs/porting-followup.md, C-042).
//!
//! In their own game, such a bot walks in the first frame of its life, wherever it is, and so it gets the speed that its acceleration gives it in that
//! frame. From then on, its keys do nothing. Here, no bot walks in the air, so it needs its control there and keeps its first direction instead.

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::common::room::Room;
use contracts::scenario::Scenario;
use contracts::scenario::map::Map;
use contracts::scenario::profiles::{Bot, Movement, Range, Swing};
use physics::PHYSICS;
use physics::obstacles::Obstacles;

/// Reason for a bot that flies straight on.
const STRAIGHT: &str = "it only gets its speed as it appears and then flies straight on. Here it holds one key for that, which a wall lets it change";

/// Returns a scenario whose bots hold the key of their first direction if nothing else moves them in the air, or nothing if there are none.
pub(crate) fn settle(scenario: &Scenario) -> Option<Scenario> {
    let map = &scenario.geometry.as_ref()?.value;
    let mut new = scenario.clone();
    let mut is_changed = false;
    for kind in &mut new.bots.value.kinds {
        let bot = kind.profile.as_mut();
        let Some(bot) =
            bot.filter(|bot| is_loose(&bot.value) && is_in_air(map, &kind.name, &bot.value))
        else {
            continue;
        };
        hold(&mut bot.value);
        bot.caveats.push(STRAIGHT);
        is_changed = true;
    }
    is_changed.then_some(new)
}

/// Tells whether nothing but its first frame moves a bot in the air, and nothing stops it there.
fn is_loose(bot: &Bot) -> bool {
    let Movement {
        air_control,
        air_friction,
        gravity,
        flight,
        jetpack,
        first_step,
        ..
    } = &bot.character.movement;
    let floats = *gravity == 0.0 && flight.is_none() && jetpack.is_none();
    let steps = first_step.is_some() && bot.moves_level();
    floats && steps && *air_control == 0.0 && *air_friction == 0.0
}

/// Tells whether a bot always appears above no floor that it could walk on.
fn is_in_air(map: &Map, name: &str, bot: &Bot) -> bool {
    let half = bot.character.hitbox.height / 2.0;
    let obstacles = Obstacles::of(map);
    let [_, above] = PHYSICS.walking.above_floor;
    let floats = |z: f64, ground: Option<f64>| ground.is_none_or(|top| z - half - top > above);
    map.areas(name).iter().all(|area| {
        let room = Room::around(&obstacles, area.position, half);
        room.is_some_and(|room| floats(area.position.z, room.ground))
    })
}

/// Lets a bot hold the key of its first direction for a whole run, along where it looked as it appeared.
fn hold(bot: &mut Bot) {
    let held = AIMBEAST.movement_drifts.held;
    let movement = &mut bot.character.movement;
    movement.speed = movement
        .speed
        .min(movement.acceleration * movement.first_step.unwrap_or_default());
    movement.air_control = 1.0;
    bot.keeps_view = true;
    let endless = |swing: Swing| Swing {
        there: Range::new(held, held),
        back: Range::new(held, held),
        ..swing
    };
    for pattern in &mut bot.patterns {
        let pattern = &mut pattern.value;
        pattern.sideways = pattern.sideways.map(endless);
        pattern.forward = pattern.forward.map(endless);
        (pattern.distance, pattern.mate_distance) = (None, None);
    }
}
