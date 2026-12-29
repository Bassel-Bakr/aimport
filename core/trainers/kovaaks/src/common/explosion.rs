//! Reads how much the explosions of a weapon hurt, also the bot that shot.

use crate::KOVAAKS;
use crate::file::text::parse_vector;
use support::settings::Settings;

#[cfg(test)]
mod tests;

/// Returns the damage of an explosion to a body with a radius whose middle is at a distance, or none if it does not
/// touch the body. One that only touches it does the damage at its edge (docs/porting-followup.md, C-029).
pub(crate) fn damage(weapon: &Settings, distance: f64, body: f64) -> Option<f64> {
    let number = |key| weapon.number(key).unwrap_or_default();
    let radius = number("Radius");
    let [center, edge] = ["DamageAtCenter", "DamageAtEdge"].map(number);
    let touches = radius > 0.0 && distance <= radius + body;
    touches.then(|| center + (edge - center) * distance.min(radius) / radius)
}

/// Returns the time between a shot and its explosion, and how far that is from the bot. Only a shot
/// without a flight explodes at once, where it hits. One with a delay below 0 never comes (0x141089360).
fn explosion(weapon: &Settings) -> Option<[f64; 2]> {
    let number = |key| weapon.number(key).unwrap_or_default();
    let wait = Some(number("DelayBeforeShot")).filter(|wait| *wait >= 0.0)?;
    if !weapon.text("Type").eq_ignore_ascii_case("Projectile") {
        return Some([
            wait,
            number("MaxHitscanRange")
                .abs()
                .min(KOVAAKS.common_explosion.room),
        ]);
    }
    let flight = number("DelayAfterSpawn");
    let speed = parse_vector(weapon.text("MuzzleVelocityMin")).x;
    let explodes = flight > 0.0 && flight <= number("MaxTravelTime");
    explodes.then_some([wait + flight, speed * flight])
}

/// Returns how long after a shot the weapon of a bot with a radius hurts the bot itself, and how much, if it does.
pub(crate) fn own_damage(weapon: &Settings, body: f64) -> Option<[f64; 2]> {
    let [delay, distance] = explosion(weapon).filter(|_| weapon.flag("Explosive"))?;
    let factor = weapon.number("SelfDamageMultiplier").unwrap_or_default();
    let hurt = damage(weapon, distance, body)? * factor;
    (hurt > 0.0).then_some([delay, hurt])
}
