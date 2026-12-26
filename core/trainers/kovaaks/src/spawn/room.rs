//! Reads where no bot appears: around others, and in the view of the player.

#[cfg(test)]
mod tests;

use crate::common::step::distance_to_body;
use contracts::scenario::profiles::ClearView;
use support::settings::Settings;

/// Share of its radius that a body keeps away from others in any case.
const OWN_ROOM: f64 = 1.5;

/// Share of its radius that a body with collisions keeps between its middle and that of another one as wide.
const ROOM_BETWEEN: f64 = OWN_ROOM + 1.0;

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
    let distance = distance_to_body(body);
    let around = (point_radius(body).powi(2) - distance.powi(2))
        .max(0.0)
        .sqrt();
    if body.flag("DisableCharacterCollision") {
        return around;
    }
    around.max(ROOM_BETWEEN * body.number("MainBBRadius").unwrap_or_default())
}

/// Returns the radius around a spawn point in which no other body may be.
fn point_radius(body: &Settings) -> f64 {
    let own = OWN_ROOM * body.number("MainBBRadius").unwrap_or_default();
    body.signed("BlockedSpawnRadius").max(own)
}
