//! Reads after which time a bot kills itself with the weapon of an ability.
//!
//! A bot tries its abilities in even steps, as in [`crate::common::ability`]. A use of this one pulls the
//! trigger for a moment, and the weapon shoots once its last shot is long enough ago. What it shoots
//! explodes near the bot and also hurts itself. Authors give targets a short life that way. Some take
//! a movement ability instead, which only takes some health away at each use
//! (docs/porting-followup.md, C-048).

use crate::KOVAAKS;
use crate::common::ability::{
    hurts, is_limited, is_used, is_used_once, lost_tries, pause, step, wait,
};
use crate::common::charges::Charges;
use crate::common::explosion::{damage, own_damage};
use crate::common::fuse::{AT_ONCE, Fuse};
use crate::weapon::hits::shot_pause;
use contracts::scenario::Sourced;
use contracts::scenario::profiles::Character;
use support::settings::Settings;

/// Reason for a bot that only uses an ability by a chance.
const MEAN_LIFE: &str = "it dies after its mean life time, not after a random one";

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
            pause: shot_pause(weapon),
            loaded: 0.0,
        }
    }

    /// Tries to use the ability at a time, and returns when that makes the weapon shoot.
    fn shoot(&mut self, time: f64) -> Option<f64> {
        if !self.charges.take(time) {
            return None;
        }
        let shot = self.loaded.max(time);
        (shot <= time + KOVAAKS.weapon_fuses.held + KOVAAKS.common_ability.rounding).then(|| {
            self.loaded = shot + self.pause;
            shot
        })
    }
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
    let (fuse, has_steps) = burn(&ability.value, &weapon.value, bot, character)?;
    let lost = lost_tries(&ability.value, bot);
    let caveats = has_steps.then_some(AT_ONCE).into_iter().chain(lost);
    Some(Sourced {
        value: fuse,
        caveats: caveats.collect(),
        sources: [ability.sources, weapon.sources].concat(),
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
    } else if count > 1 && is_used_once(&ability.value) {
        Vec::new()
    } else {
        mean_uses(&ability.value, bot, count)
    };
    let (fuse, has_steps) = fuse(&ends, count, character.health, hurt, 0.0)?;
    let caveats = [(has_steps, AT_ONCE), (!is_steady, MEAN_LIFE)];
    let caveats = caveats
        .into_iter()
        .filter_map(|(is_lost, it)| is_lost.then_some(it))
        .chain(lost_tries(&ability.value, bot));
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
    let tries = (1..=KOVAAKS.weapon_fuses.tries).map(|number| f64::from(number) * step);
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
        .filter(|end| **end <= KOVAAKS.weapon_fuses.unseen)
        .count();
    let fuse = Fuse {
        life,
        health: health - hurt * early as f64,
        blast: blast * count as f64,
    };
    Some((fuse, early + 1 < count))
}

/// Returns how a bot with this character kills itself, and whether it hurts itself more than once
/// while the player can hit it.
fn burn(
    ability: &Settings,
    weapon: &Settings,
    bot: &Settings,
    character: &Character,
) -> Option<(Fuse, bool)> {
    let health = character.health;
    let [delay, hurt] = own_damage(weapon, character.hitbox.radius)?;
    let count = (health / hurt).ceil().max(1.0) as usize;
    let mut gun = Gun::new(ability, weapon);
    let step = step(bot);
    let shots =
        (1..=KOVAAKS.weapon_fuses.tries).filter_map(|number| gun.shoot(f64::from(number) * step));
    let ends: Vec<_> = shots.take(count).map(|shot| shot + delay).collect();
    let blast = damage(weapon, KOVAAKS.common_explosion.room, 0.0).unwrap_or_default();
    fuse(&ends, count, health, hurt, blast)
}
