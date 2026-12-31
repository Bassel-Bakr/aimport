//! Puts a player whom nothing pulls down to where the body rests after the first step of a life (docs/porting-followup.md, C-021).

#[cfg(test)]
mod tests;

use contracts::scenario::Scenario;
use contracts::scenario::map::{Effect, Map};
use contracts::scenario::profiles::{Character, Hitbox, Movement};
use geometry::space::Point;
use physics::obstacles::{Capsule, Obstacles};
use simulation::zones::rest::rest;

/// Reason for a player who cannot step up any more.
pub(crate) const HANGS: &str = "the player climbs no steps, because the game would put a player without gravity onto the floor below otherwise";

/// Returns the capsule of a body with its middle at a point, which holds the head too. One that is lower than wide without its head never gets a size of its own (0x141073510), so nothing is
/// known about it here.
fn capsule(hitbox: &Hitbox, body: Point) -> Option<Capsule> {
    let is_high = hitbox.height as f32 >= hitbox.radius as f32 * 2.0;
    is_high.then(|| {
        let half = (hitbox.whole() / 2.0).max(hitbox.radius);
        Capsule::upright(
            body + Point::new(0.0, 0.0, hitbox.lift()),
            [hitbox.radius, half],
        )
    })
}

/// Tells whether a zone does something to a body as it appears, which comes before its first step.
fn is_caught(map: &Map, body: &Capsule) -> bool {
    let zones = map.zones.iter();
    let mut zones = zones.filter(|zone| !matches!(zone.effect, Effect::Hurt(_)));
    zones.any(|zone| zone.side(body.middle, body.radius, body.half).is_some())
}

/// Puts the player of each spawn point to where the body rests, if nothing pulls it down. The game still puts it on a floor that is in reach of a step, or out of one that it is in. What
/// plays the scenario takes its places from the file, so only conversions get these. What stops characters is only asked for if there is such a player.
pub(crate) fn settle(scenario: &mut Scenario, bodies: impl FnOnce() -> Obstacles) {
    let player = scenario.player.as_ref().map(|player| &player.value);
    let Some(player) = player.filter(|player| player.character.movement.floats()) else {
        return;
    };
    let Some(map) = &mut scenario.geometry else {
        return;
    };
    let obstacles = bodies();
    let Character {
        hitbox, movement, ..
    } = &player.character;
    let places = map.value.player_spawns.iter().map(|spawn| {
        let body = capsule(hitbox, spawn.position);
        let body = body.filter(|body| !is_caught(&map.value, body));
        body.map_or(spawn.position, |body| {
            spawn.position + (rest(body, movement, &obstacles) - body.middle)
        })
    });
    let places: Vec<_> = places.collect();
    for (spawn, place) in map.value.player_spawns.iter_mut().zip(places) {
        spawn.position = place;
    }
}

/// Tells whether steps would lead a player whom nothing pulls down to a floor that is farther below than what carries the body anyway. The other game leaves the body in the air there, so the new
/// player must not have any (0x142b36920).
pub(crate) fn hangs(scenario: &Scenario, player: &Character) -> bool {
    let Some(map) = &scenario.geometry else {
        return false;
    };
    let Character {
        hitbox, movement, ..
    } = player;
    if !movement.floats() {
        return false;
    }
    let obstacles = Obstacles::of(&map.value);
    let without = Movement {
        step_height: 0.0,
        ..movement.clone()
    };
    let mut spawns = map.value.player_spawns.iter();
    spawns.any(|spawn| {
        capsule(hitbox, spawn.position).is_some_and(|body| {
            let hangs = rest(body, &without, &obstacles).z == body.middle.z;
            hangs && rest(body, movement, &obstacles).z < body.middle.z
        })
    })
}
