//! Reads where no bot appears: around others, and in the view of the player.

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use crate::common::step::distance_to_body;
use contracts::scenario::profiles::ClearView;
use support::settings::Settings;

/// Reason for a player with the inverted rule for what is in view.
pub(crate) const INVERTED: &str =
    "new bots appear anywhere, not only where the player looks if possible";

/// Tells whether points in or out of the player's view are blocked.
pub(crate) fn blocks_view(player: &Settings) -> bool {
    let keys = ["BlockSpawnDistance", "BlockSpawnFOV"];
    keys.iter().all(|key| player.signed(key) > 0.0)
}

/// Reads the part of the player's view in which no bot appears.
pub(crate) fn clear_view(player: &Settings) -> Option<ClearView> {
    let is_clear = blocks_view(player) && !player.flag("InvertBlockedSpawn");
    is_clear.then(|| ClearView {
        angle: player.signed("BlockSpawnFOV"),
        reach: player.signed("BlockSpawnDistance"),
    })
}

/// Returns the radius around the middle of a body in which no other one like it appears. The game
/// measures from the spawn points, which are farther away from the bodies above them, and then
/// looks whether there is room for the body.
pub(crate) fn free_radius(body: &Settings) -> f64 {
    let width = body.number("MainBBRadius").unwrap_or_default();
    around(body).max(room(body, width))
}

/// Returns the radius around the middle of a player with a radius in which this body does not appear. The game treats the
/// player like any other character.
pub(crate) fn player_radius(body: &Settings, player: f64) -> f64 {
    around(body).max(room(body, player))
}

/// Returns how far the middle of another body with a radius must be so that there is room for this one, which only needs
/// some if it collides.
fn room(body: &Settings, other: f64) -> f64 {
    if body.flag("DisableCharacterCollision") {
        return 0.0;
    }
    KOVAAKS.spawn_room.own_room * body.number("MainBBRadius").unwrap_or_default() + other
}

/// Returns what the radius around a spawn point leaves at the height of the body above it.
fn around(body: &Settings) -> f64 {
    let distance = distance_to_body(body);
    (point_radius(body).powi(2) - distance.powi(2))
        .max(0.0)
        .sqrt()
}

/// Returns the radius around a spawn point in which no other body may be.
fn point_radius(body: &Settings) -> f64 {
    let own = KOVAAKS.spawn_room.own_room * body.number("MainBBRadius").unwrap_or_default();
    body.signed("BlockedSpawnRadius").max(own)
}
