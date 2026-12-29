//! Reads how a bot flies at the player and kills itself.
//!
//! Such a bot has no speed of its own. One ability sends it at the player, and nothing slows it down
//! afterwards. Others may send it back once it is near, or hurt it at some distances. Or its own
//! weapon explodes as soon as it touches the player. All of that only depends on the distance, so it
//! is played along the line to the player.

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use crate::common::ability::{UNSEEN, hurts, is_along, is_used, needs_sight, step};
use crate::common::charges::Charges;
use crate::common::explosion::{damage, own_damage};
use crate::common::fuse::AT_ONCE;
use contracts::scenario::Sourced;
use contracts::scenario::profiles::{Approach, Character, Leg};
use support::settings::Settings;

/// Last part of the flight of a bot that stays at the player.
const REST: Leg = Leg {
    time: f64::INFINITY,
    speed: 0.0,
};

/// What moves a bot and hurts it.
pub(crate) struct Means<'a> {
    /// The abilities that move it.
    pub(crate) moves: Vec<Sourced<Settings<'a>>>,
    /// The abilities that shoot a weapon, each with that weapon.
    pub(crate) guns: Vec<[Sourced<Settings<'a>>; 2]>,
    /// The weapon in its hands, if it uses it.
    pub(crate) weapon: Option<Sourced<Settings<'a>>>,
    /// The abilities with which it hits the player up close.
    pub(crate) strikes: Vec<Sourced<Settings<'a>>>,
}

/// Where a flight along the line to the player begins and ends, as distances from the player.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Line {
    /// Where the bot starts.
    pub(crate) start: f64,
    /// Where it touches the player.
    pub(crate) contact: f64,
    /// Where it gets into a zone that kills it, if one is on its way.
    pub(crate) grave: Option<f64>,
}

/// How a bot flies until it dies or stays at the player.
#[derive(Debug)]
pub(crate) struct Journey {
    /// The way along the line to the player.
    pub(crate) approach: Approach,
    /// Damage that its explosions have done to the player by then.
    pub(crate) blast: f64,
    /// Whether it dies by the weapon in its hands.
    pub(crate) shoots: bool,
    /// Whether it has hit the player up close by then.
    pub(crate) strikes: bool,
}

/// A bot on its flight.
struct Course {
    /// What it has flown so far.
    approach: Approach,
    /// Its distance from the player.
    distance: f64,
    /// The distance at which it touches the player, or dies before that.
    contact: f64,
    /// Its speed towards the player.
    speed: f64,
    /// How long the ability goes on that gives it this speed.
    thrust: f64,
    /// Its speed afterwards.
    rest: f64,
    /// Its health.
    health: f64,
    /// Damage that it has done to the player.
    blast: f64,
    /// Whether some of that came from hits up close.
    strikes: bool,
}

impl Course {
    /// Returns a bot that has not moved yet.
    fn new(start: f64, contact: f64, health: f64) -> Self {
        Self {
            approach: Approach {
                start,
                legs: Vec::new(),
            },
            distance: start,
            contact,
            speed: 0.0,
            thrust: 0.0,
            rest: 0.0,
            health,
            blast: 0.0,
            strikes: false,
        }
    }

    /// Lets the bot fly for a time, and tells whether it touches the player by then.
    fn go(&mut self, time: f64) -> bool {
        let thrust = self.thrust.min(time);
        let is_there = self.glide(thrust);
        self.thrust -= thrust;
        if self.thrust <= 0.0 {
            self.speed = self.rest;
        }
        is_there || self.glide(time - thrust)
    }

    /// Lets the bot fly with its speed for a time, but not through the player. Tells whether it
    /// touches the player.
    fn glide(&mut self, time: f64) -> bool {
        let way = (self.distance - self.contact).max(0.0);
        let is_there = self.speed > 0.0 && self.speed * time >= way;
        let time = if is_there { way / self.speed } else { time };
        self.distance -= self.speed * time;
        match self.approach.legs.last_mut() {
            Some(leg) if leg.speed == self.speed => leg.time += time,
            _ if time > 0.0 => self.approach.legs.push(Leg {
                time,
                speed: self.speed,
            }),
            _ => {}
        }
        is_there
    }

    /// Lets an ability push the bot. One without a duration adds its speed to that of the bot, which keeps all of it
    /// (docs/porting-followup.md, C-031), and one with a duration below 0 ends at once (0x143051fe0).
    fn push(&mut self, ability: &Settings) {
        let speed = ability.signed("MainVelocity");
        self.thrust = ability.number("AbilityDuration").unwrap_or_default();
        if self.thrust > 0.0 {
            self.speed = speed;
            self.rest = speed * ability.number("EndVelocityFactor").unwrap_or_default();
        } else if self.thrust < 0.0 {
            self.thrust = 0.0;
            self.speed = speed * ability.signed("EndVelocityFactor");
            self.rest = self.speed;
        } else {
            self.speed += speed;
            self.rest = self.speed;
        }
    }

    /// Lets an ability hit the player if the bot uses it. It reaches everybody in a ball right in front of the
    /// bot, which is this far from the player when both touch.
    fn strike(&mut self, ability: &Settings, contact: f64, is_used: bool) {
        let number = |key| ability.number(key).unwrap_or_default();
        if is_used && self.distance <= contact + 2.0 * number("HurtboxRadius") {
            self.blast += number("HurtboxDamage");
            self.strikes = true;
        }
    }

    /// Tells whether an ability works at this distance and with this health.
    fn allows(&self, ability: &Settings, whole: f64) -> bool {
        let health = 100.0 * self.health / whole;
        let is_within = |value: f64, [min, max]: [&str; 2]| {
            let range = ability.range(min, max);
            (range.min - KOVAAKS.flight_read.rounding..=range.max + KOVAAKS.flight_read.rounding)
                .contains(&value)
        };
        is_within(health, ["AIMinSelfHealth", "AIMaxSelfHealth"])
            && is_within(self.distance, ["AIMinTargDist", "AIMaxTargDist"])
    }

    /// Ends the flight.
    fn end(self, shoots: bool) -> Journey {
        Journey {
            approach: self.approach,
            blast: self.blast,
            shoots,
            strikes: self.strikes,
        }
    }
}

/// Reads the flight of a bot with this character along a line to the player. There is none if the bot does not
/// use all of its abilities to move and shoot whatever the player does, or if it neither dies nor comes to rest.
pub(crate) fn read(
    mut means: Means,
    bot: &Settings,
    character: &Character,
    line: Line,
) -> Option<Sourced<Journey>> {
    let moves = means.moves.iter().map(|ability| &ability.value);
    let guns = means.guns.iter().map(|[ability, _]| &ability.value);
    let mut abilities = moves.clone().chain(guns);
    let movement = &character.movement;
    let glides = movement.speed == 0.0 && movement.floats() && movement.air_friction == 0.0;
    let is_sure = bot.signed("UseAbilityFrequency") >= 1.0
        && abilities.all(|ability| is_steady(ability, bot))
        && moves.clone().all(leads_to_player);
    let mut strikes = means.strikes.iter();
    if !strikes.all(|ability| is_steady(&ability.value, bot)) {
        means.strikes.clear();
    }
    if means.moves.is_empty() || character.invincible || !glides || !is_sure {
        return None;
    }
    let is_blind = means
        .moves
        .iter()
        .any(|ability| needs_sight(&ability.value, bot));
    let (flight, has_steps) = play(&means, step(bot), character, line)?;
    let weapon = means.weapon.filter(|_| flight.shoots);
    let guns = means.guns.into_iter().flatten();
    let guns = guns.chain(means.strikes);
    let parts = means.moves.into_iter().chain(guns).chain(weapon);
    Some(Sourced {
        value: flight,
        sources: parts.flat_map(|part| part.sources).collect(),
        caveats: [(has_steps, AT_ONCE), (is_blind, UNSEEN)]
            .into_iter()
            .filter_map(|(is_lost, caveat)| is_lost.then_some(caveat))
            .collect(),
    })
}

/// Tells whether a bot uses an ability wherever it is and whatever the player does, except for its
/// distance and its own health.
fn is_steady(ability: &Settings, bot: &Settings) -> bool {
    let mut places = ["AIUseOnGround", "AIUseInAir"].into_iter();
    let player = ability.range("AIMinTargHealth", "AIMaxTargHealth");
    is_used(ability, bot)
        && places.all(|key| ability.flag(key))
        && !hurts(ability)
        && player.min <= 0.0
        && player.max >= 100.0
}

/// Tells whether an ability moves a bot straight to the player or back.
fn leads_to_player(ability: &Settings) -> bool {
    !is_along(ability)
        && ability.flag("MainVelocityCanGoVertical")
        && ability.signed("UpVelocity") == 0.0
}

/// Returns how much a weapon hurts the player when the bot touches the player, if that kills the bot.
fn touch(weapon: &Settings, health: f64) -> Option<f64> {
    let explodes = weapon.flag("Explosive") && weapon.flag("ExplodesOnContactWithEnemy");
    let flies = weapon.text("Type").eq_ignore_ascii_case("Projectile");
    let hurt = damage(weapon, 0.0, 0.0).filter(|_| explodes && flies)?;
    let own = hurt * weapon.number("SelfDamageMultiplier").unwrap_or_default();
    (own >= health).then_some(hurt)
}

/// Tells whether nothing hurts a bot that touches the player or moves it away from there, and whether it does
/// not shoot.
fn stays(means: &Means, character: &Character) -> bool {
    let shoots = means.weapon.is_some() || !means.guns.is_empty();
    !shoots && means.moves.len() == 1 && character.regeneration >= 0.0
}

/// Plays the flight with this time between two tries until the bot dies, or stays at the player for good. Also
/// tells whether it loses some of its health before.
fn play(means: &Means, step: f64, character: &Character, line: Line) -> Option<(Journey, bool)> {
    let grave = line.grave;
    let grave = grave.filter(|grave| (line.contact..line.start).contains(grave));
    let end = grave.unwrap_or(line.contact);
    let mut course = Course::new(line.start, end, character.health);
    let weapon = means.weapon.as_ref();
    let contact = weapon.and_then(|weapon| touch(&weapon.value, character.health));
    let moves = means.moves.iter().map(|ability| &ability.value);
    let mut moves: Vec<_> = moves.map(|all| (all, Charges::new(all))).collect();
    let guns = means
        .guns
        .iter()
        .map(|[ability, weapon]| (&ability.value, &weapon.value));
    let mut guns: Vec<_> = guns
        .map(|(all, gun)| (all, gun, Charges::new(all)))
        .collect();
    let strikes = means.strikes.iter().map(|ability| &ability.value);
    let mut strikes: Vec<_> = strikes.map(|all| (all, Charges::new(all))).collect();
    let body = character.hitbox.radius;
    let player = line.contact - body;
    let mut has_steps = false;
    let mut time = 0.0;
    while time < KOVAAKS.flight_read.longest {
        time += step;
        let is_there = course.go(step);
        if is_there && grave.is_some() {
            return Some((course.end(false), has_steps));
        }
        if let Some(hurt) = contact.filter(|_| is_there) {
            course.blast += hurt;
            return Some((course.end(true), has_steps));
        }
        if is_there {
            (course.speed, course.rest) = (0.0, 0.0);
            if stays(means, character) {
                course.approach.legs.push(REST);
                return Some((course.end(false), has_steps));
            }
        }
        course.health += character.regeneration * step;
        if course.health <= 0.0 {
            return Some((course.end(false), has_steps));
        }
        for (ability, weapon, charges) in &mut guns {
            if !course.allows(ability, character.health) || !charges.take(time) {
                continue;
            }
            course.blast += damage(weapon, course.distance, player).unwrap_or_default();
            let Some([delay, hurt]) = own_damage(weapon, body) else {
                continue;
            };
            course.health -= hurt;
            if course.health <= 0.0 {
                course.go(delay);
                return Some((course.end(false), has_steps));
            }
            has_steps = true;
        }
        for (ability, charges) in &mut strikes {
            let is_tried = course.allows(ability, character.health) && charges.take(time);
            course.strike(ability, line.contact, is_tried);
        }
        for (ability, charges) in &mut moves {
            if course.allows(ability, character.health) && charges.take(time) {
                course.push(ability);
            }
        }
    }
    None
}
