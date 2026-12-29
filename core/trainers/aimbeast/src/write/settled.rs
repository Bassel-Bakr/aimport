//! Replaces the rules of movement that this game does not have by the nearest ones that it has.

use crate::common::room::Room;
use crate::crouch::always;
use crate::distance::sliding;
use crate::flight::whole;
use crate::jump::{air, fuel};
use crate::movement::{limits, penalty, rules};
use contracts::scenario::Scenario;
use contracts::scenario::map::Map;
use contracts::scenario::profiles::{Bot, CrouchKey, Movement, Rules, Tuning};
use physics::obstacles::Obstacles;

/// Returns a scenario whose characters move by rules that this game has, or nothing if they already do.
pub(crate) fn settle(scenario: &Scenario) -> Option<Scenario> {
    let replaced = replace(scenario);
    limits::settle(replaced.as_ref().unwrap_or(scenario)).or(replaced)
}

/// Tells whether a movement has rules that this game does not have.
fn is_foreign(movement: &Movement) -> bool {
    movement.rules != Rules::default()
        || movement.stumble.is_some()
        || movement.pace > 0.0
        || movement.tuning != Tuning::default()
        || movement.crouch != CrouchKey::default()
        || movement.flight.is_some_and(|flight| flight.whole.is_some())
        || movement
            .jetpack
            .is_some_and(|jetpack| jetpack.fuel.is_some())
        || movement.jetpack.is_some_and(|jetpack| jetpack.delay > 0.0)
        || movement.air_jumps.is_some_and(|jumps| jumps.turn != 0.0)
}

/// Returns a scenario without the rules that only other games have, or nothing if there are none.
fn replace(scenario: &Scenario) -> Option<Scenario> {
    let kinds = scenario.bots.value.kinds.iter();
    let bots = kinds.filter_map(|kind| Some(&kind.profile.as_ref()?.value.character));
    let player = scenario.player.as_ref();
    let mut all = bots.chain(player.map(|player| &player.value.character));
    if !all.any(|character| is_foreign(&character.movement)) {
        return None;
    }
    let run = scenario.time_limit.value * scenario.time_scale.value;
    let mut scenario = scenario.clone();
    if let Some(player) = &mut scenario.player {
        let movement = &mut player.value.character.movement;
        player.caveats.extend(rules::settle(movement));
        movement.divide();
        (movement.stumble, movement.pace) = (None, 0.0);
        movement.crouch = CrouchKey::default();
    }
    let map = scenario.geometry.as_ref().map(|map| &map.value);
    for kind in &mut scenario.bots.value.kinds {
        let Some(bot) = &mut kind.profile else {
            continue;
        };
        let losses = settled(&mut bot.value, run, |half| heights(map?, &kind.name, half));
        bot.caveats.extend(losses);
    }
    Some(scenario)
}

/// Returns the lowest and the highest place for the middle of a bot where it appears, and the place itself, if it is known. The body reaches so far up
/// and down.
fn heights(map: &Map, name: &str, half: f64) -> Option<[f64; 3]> {
    let place = map.areas(name).first()?.position;
    let room = Room::around(&Obstacles::of(map), place, half)?;
    let lowest = room
        .ground
        .map_or(f64::NEG_INFINITY, |ground| ground + half);
    let highest = room.ceiling.map_or(f64::INFINITY, |ceiling| ceiling - half);
    Some([lowest, highest.max(lowest), place.z])
}

/// Replaces the rules of a bot in a run with this time, and returns what is lost by that. Its heights are known by half of its own one.
fn settled(
    bot: &mut Bot,
    run: f64,
    heights: impl FnOnce(f64) -> Option<[f64; 3]>,
) -> Vec<&'static str> {
    let mut losses = rules::settle(&mut bot.character.movement);
    losses.extend(whole::settle(bot));
    losses.extend(always::settle(bot));
    losses.extend(fuel::settle(bot, run, heights));
    losses.extend(air::settle(bot));
    losses.extend(penalty::settle(bot));
    losses.extend(sliding::settle(bot));
    bot.character.movement.pace = 0.0;
    losses
}
