//! What several features must know about the weapon of the player.

use contracts::scenario::Scenario;
use contracts::scenario::profiles::Weapon;

/// Shortest time between two shots.
pub(crate) const SHORTEST_INTERVAL: f64 = 0.001;

/// Speed in centimetres per second that a hit adds for each 1 in a record.
pub(crate) const PUSH: f64 = 100.0;

/// Returns the only weapon that the new player has, if it is known.
pub(crate) fn first_weapon(scenario: &Scenario) -> Option<&Weapon> {
    let player = &scenario.player.as_ref()?.value;
    Some(&player.weapons.first()?.value)
}

/// Returns how many bullets of a shot become one. Automatic weapons here only
/// shoot single ones, unless each has its own place.
pub(crate) fn merged_bullets(weapon: &Weapon) -> f64 {
    if weapon.is_automatic && weapon.aiming.places.is_empty() {
        weapon.bullets
    } else {
        1.0
    }
}
