//! Reads how much the explosions of a weapon hurt, also the bot that shot.

use crate::file::text::parse_vector;
use support::settings::Settings;

/// Distance in centimetres that no room is longer than. A shot without a flight explodes somewhere
/// within it.
pub(crate) const ROOM: f64 = 5000.0;

/// Returns the damage of an explosion at a distance, or none if it does not reach that far.
pub(crate) fn damage(weapon: &Settings, distance: f64) -> Option<f64> {
    let number = |key| weapon.number(key).unwrap_or_default();
    let radius = number("Radius");
    let [center, edge] = ["DamageAtCenter", "DamageAtEdge"].map(number);
    (distance <= radius).then(|| center + (edge - center) * distance / radius)
}

/// Returns the time between a shot and its explosion, and how far that is from the bot. Only a shot
/// without a flight explodes at once, where it hits.
fn explosion(weapon: &Settings) -> Option<[f64; 2]> {
    let number = |key| weapon.number(key).unwrap_or_default();
    let wait = number("DelayBeforeShot");
    if !weapon.text("Type").eq_ignore_ascii_case("Projectile") {
        return Some([wait, number("MaxHitscanRange").min(ROOM)]);
    }
    let flight = number("DelayAfterSpawn");
    let speed = parse_vector(weapon.text("MuzzleVelocityMin")).x;
    let explodes = flight > 0.0 && flight <= number("MaxTravelTime");
    explodes.then_some([wait + flight, speed * flight])
}

/// Returns how long after a shot the weapon of a bot hurts the bot itself, and how much, if it does.
pub(crate) fn own_damage(weapon: &Settings) -> Option<[f64; 2]> {
    let [delay, distance] = explosion(weapon).filter(|_| weapon.flag("Explosive"))?;
    let factor = weapon.number("SelfDamageMultiplier").unwrap_or_default();
    let hurt = damage(weapon, distance)? * factor;
    (hurt > 0.0).then_some([delay, hurt])
}
