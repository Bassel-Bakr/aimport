//! Reads after which time a bot kills itself with the weapon of an ability.
//!
//! A bot tries its abilities in even steps, as in [`super::dashes`]. A use of this one pulls the
//! trigger for a moment, and the weapon shoots once its last shot is long enough ago. What it shoots
//! explodes near the bot and also hurts itself. Authors give targets a short life that way. Some take
//! a movement ability instead, which only takes some health away at each use
//! (docs/porting-followup.md, C-048).

use crate::dash::read::hurts;
use crate::dash::read::is_limited;
use crate::dash::read::is_used;
use crate::dash::read::pause;
use crate::dash::read::step;
use crate::dash::read::wait;
use crate::read::profiles::ROUNDING;
use crate::read::profiles::SHORTEST_TRY;
use crate::read::profiles::vector;
use contracts::model::Sourced;
use contracts::model::profiles::Character;
use support::settings::Settings;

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
pub(crate) const AT_ONCE: &str =
    "it keeps its health until it dies, instead of losing some of it in steps";

/// Reason for a bot that only uses an ability by a chance.
const MEAN_LIFE: &str = "it dies after its mean life time, not after a random one";

/// How a bot kills itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Fuse {
    /// Time from its spawn to its death.
    pub life: f64,
    /// Its health once the player can hit it.
    pub health: f64,
    /// Damage that its explosions have done to the player by then.
    pub blast: f64,
}

/// The charges of an ability, while a bot tries to use it.
pub(crate) struct Charges {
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
    let speed = vector(weapon.text("MuzzleVelocityMin")).x;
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

/// Reads how a bot with this character kills itself with its only ability with a weapon. Nothing else
/// may change its health, and it must use the ability whatever the player does.
pub(crate) fn read(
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

/// Reads how a bot with this character kills itself with a movement ability that only takes health
/// away. Nothing else may change its health, and it must use the ability whatever the player does.
pub(crate) fn drain(
    abilities: &[Sourced<Settings>],
    bot: &Settings,
    character: &Character,
) -> Option<Sourced<Fuse>> {
    if character.regeneration != 0.0 || character.invincible {
        return None;
    }
    let ability = abilities.iter().find(|it| is_drain(&it.value, bot))?;
    let hurt = -ability.value.signed("HealthRestore");
    let count = (character.health / hurt).ceil().max(1.0) as usize;
    let is_steady = bot.signed("UseAbilityFrequency") >= 1.0;
    let ends = if is_steady {
        steady_uses(&ability.value, bot, count)
    } else {
        mean_uses(&ability.value, bot, count)
    };
    let (fuse, has_steps) = fuse(&ends, count, character.health, hurt, 0.0)?;
    let caveats = [(has_steps, AT_ONCE), (!is_steady, MEAN_LIFE)];
    let caveats = caveats
        .into_iter()
        .filter_map(|(is_lost, it)| is_lost.then_some(it));
    Some(Sourced {
        value: fuse,
        sources: ability.sources.clone(),
        caveats: caveats.collect(),
    })
}

/// Tells whether a movement ability only takes health away, and whether a bot with these settings
/// uses it whatever the player does.
fn is_drain(ability: &Settings, bot: &Settings) -> bool {
    let places = ["AIUseOnGround", "AIUseInAir"];
    let still = ["MainVelocity", "UpVelocity"].map(|key| ability.signed(key) == 0.0);
    still == [true; 2]
        && ability.signed("HealthRestore") < 0.0
        && is_used(ability, bot)
        && places.iter().all(|key| ability.flag(key))
        && !is_limited(ability)
        && !hurts(ability)
}

/// Returns the times of the first uses of an ability by a bot that always wants to use it.
fn steady_uses(ability: &Settings, bot: &Settings, count: usize) -> Vec<f64> {
    let mut charges = Charges::new(ability);
    let step = step(bot);
    let tries = (1..=TRIES).map(|number| f64::from(number) * step);
    tries
        .filter(|time| charges.take(*time))
        .take(count)
        .collect()
}

/// Returns the mean times of the first uses of an ability by a bot that only wants to use it by a
/// chance.
fn mean_uses(ability: &Settings, bot: &Settings, count: usize) -> Vec<f64> {
    let step = step(bot);
    let pause = pause(ability, bot).mean();
    let first = if ability.signed("ChargesOnSpawn") >= 1.0 {
        step + wait(bot, step)
    } else {
        pause
    };
    (0..count)
        .map(|number| first + number as f64 * pause)
        .collect()
}

/// Returns how a bot with so much health kills itself, if it is hurt that much at these times, and
/// whether it is hurt more than once while the player can hit it. Each time also hurts the player.
fn fuse(ends: &[f64], count: usize, health: f64, hurt: f64, blast: f64) -> Option<(Fuse, bool)> {
    let life = *ends.last().filter(|_| ends.len() == count)?;
    let early = ends[..count - 1]
        .iter()
        .filter(|end| **end <= UNSEEN)
        .count();
    let fuse = Fuse {
        life,
        health: health - hurt * early as f64,
        blast: blast * count as f64,
    };
    Some((fuse, early + 1 < count))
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
    let blast = damage(weapon, ROOM).unwrap_or_default();
    fuse(&ends, count, health, hurt, blast)
}
