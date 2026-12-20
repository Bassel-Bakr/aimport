//! Reads after which time a bot kills itself with the weapon of an ability.
//!
//! A bot tries its abilities in even steps, as in [`super::dashes`]. A use of this one pulls the
//! trigger for a moment, and the weapon shoots once its last shot is long enough ago. What it shoots
//! explodes near the bot and also hurts itself. Authors give targets a short life that way.

use super::dashes::{hurts, is_limited, is_used, step};
use super::profiles::{ROUNDING, SHORTEST_TRY, vector};
use crate::model::Sourced;
use crate::model::profiles::Character;
use crate::settings::Settings;

/// Time in seconds for which a use pulls the trigger.
const HELD: f64 = 0.1;

/// Time in seconds after a spawn in which nobody hits a bot.
const UNSEEN: f64 = 0.15;

/// Distance in centimetres that no room is longer than. A shot without a flight explodes somewhere
/// within it.
const ROOM: f64 = 5000.0;

/// Tries after which a bot counts as one that never kills itself.
const TRIES: u32 = 100_000;

/// Reason for a bot that hurts itself more than once while the player can hit it.
pub(super) const AT_ONCE: &str =
    "it keeps its health until it dies, instead of losing some of it in steps";

/// How a bot kills itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Fuse {
    /// Time from its spawn to its death.
    pub life: f64,
    /// Its health once the player can hit it.
    pub health: f64,
    /// Damage that its explosions have done to the player by then.
    pub blast: f64,
}

/// The charges of an ability, while a bot tries to use it.
pub(super) struct Charges {
    /// Time for which each try blocks the next ones.
    block: f64,
    /// Time after a use in which there is no other one.
    rest: f64,
    /// Time until another charge is there.
    recharge: f64,
    /// Most charges that it can have.
    most: f64,
    /// Charges after the last try.
    charges: f64,
    /// Time of the last try that was not blocked.
    tried: f64,
    /// Time of the last use.
    used: f64,
}

impl Charges {
    /// Returns the charges that an ability has after a spawn.
    pub fn new(ability: &Settings) -> Self {
        let number = |key| ability.number(key).unwrap_or_default();
        Self {
            block: number("AIReuseTimer"),
            rest: number("DelayAfterUse"),
            recharge: number("ChargeTimer").max(SHORTEST_TRY),
            most: number("MaxCharges"),
            charges: number("ChargesOnSpawn"),
            tried: f64::NEG_INFINITY,
            used: f64::NEG_INFINITY,
        }
    }

    /// Tries to use the ability at a time, and tells whether that works.
    pub fn take(&mut self, time: f64) -> bool {
        let is_over = |start: f64, length: f64| time > start + length + ROUNDING;
        if !is_over(self.tried, self.block) {
            return false;
        }
        let gain = (time - self.tried.max(0.0) - ROUNDING) / self.recharge;
        self.charges = (self.charges + gain).min(self.most);
        self.tried = time;
        let is_ready = self.charges >= 1.0 && is_over(self.used, self.rest);
        if is_ready {
            self.charges -= 1.0;
            self.used = time;
        }
        is_ready
    }
}

/// The weapon of an ability, while a bot tries to use it.
struct Gun {
    /// The charges of the ability.
    charges: Charges,
    /// Time between two shots.
    pause: f64,
    /// Time from which the weapon shoots again.
    loaded: f64,
}

impl Gun {
    /// Returns the weapon of an ability as it is after a spawn.
    fn new(ability: &Settings, weapon: &Settings) -> Self {
        Self {
            charges: Charges::new(ability),
            pause: weapon.number("TimeBetweenShots").unwrap_or_default(),
            loaded: 0.0,
        }
    }

    /// Tries to use the ability at a time, and returns when that makes the weapon shoot.
    fn shoot(&mut self, time: f64) -> Option<f64> {
        if !self.charges.take(time) {
            return None;
        }
        let shot = self.loaded.max(time);
        (shot <= time + HELD + ROUNDING).then(|| {
            self.loaded = shot + self.pause;
            shot
        })
    }
}

/// Returns the damage of an explosion at a distance, or none if it does not reach that far.
pub(super) fn damage(weapon: &Settings, distance: f64) -> Option<f64> {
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
    let speed = vector(weapon.text("MuzzleVelocityMin")).x;
    let explodes = flight > 0.0 && flight <= number("MaxTravelTime");
    explodes.then_some([wait + flight, speed * flight])
}

/// Returns how long after a shot the weapon of a bot hurts the bot itself, and how much, if it does.
pub(super) fn own_damage(weapon: &Settings) -> Option<[f64; 2]> {
    let [delay, distance] = explosion(weapon).filter(|_| weapon.flag("Explosive"))?;
    let factor = weapon.number("SelfDamageMultiplier").unwrap_or_default();
    let hurt = damage(weapon, distance)? * factor;
    (hurt > 0.0).then_some([delay, hurt])
}

/// Reads how a bot with this character kills itself with its only ability with a weapon. Nothing else
/// may change its health, and it must use the ability whatever the player does.
pub(super) fn read(
    guns: Vec<[Sourced<Settings>; 2]>,
    bot: &Settings,
    character: &Character,
) -> Option<Sourced<Fuse>> {
    let [[ability, weapon]] = <[_; 1]>::try_from(guns).ok()?;
    let places = ["AIUseOnGround", "AIUseInAir"];
    let is_steady = bot.signed("UseAbilityFrequency") >= 1.0
        && is_used(&ability.value, bot)
        && places.iter().all(|key| ability.value.flag(key))
        && !is_limited(&ability.value)
        && !hurts(&ability.value);
    let is_same = character.regeneration == 0.0 && !character.invincible;
    if !is_steady || !is_same {
        return None;
    }
    let (fuse, has_steps) = burn(&ability.value, &weapon.value, bot, character.health)?;
    Some(Sourced {
        value: fuse,
        sources: [ability.sources, weapon.sources].concat(),
        caveats: Vec::from_iter(has_steps.then_some(AT_ONCE)),
    })
}

/// Returns how a bot with so much health kills itself, and whether it hurts itself more than once
/// while the player can hit it.
fn burn(
    ability: &Settings,
    weapon: &Settings,
    bot: &Settings,
    health: f64,
) -> Option<(Fuse, bool)> {
    let [delay, hurt] = own_damage(weapon)?;
    let count = (health / hurt).ceil().max(1.0) as usize;
    let mut gun = Gun::new(ability, weapon);
    let step = step(bot);
    let shots = (1..=TRIES).filter_map(|number| gun.shoot(f64::from(number) * step));
    let ends: Vec<_> = shots.take(count).map(|shot| shot + delay).collect();
    let life = *ends.last().filter(|_| ends.len() == count)?;
    let early = ends[..count - 1]
        .iter()
        .filter(|end| **end <= UNSEEN)
        .count();
    let blast = damage(weapon, ROOM).unwrap_or_default();
    let fuse = Fuse {
        life,
        health: health - hurt * early as f64,
        blast: blast * count as f64,
    };
    Some((fuse, early + 1 < count))
}
