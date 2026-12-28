//! The targets of somebody who shoots, without their places and movement.

use super::perfect::Aim;
use crate::SIMULATION;
use crate::stage::Choice;
use contracts::scenario::Scenario;
use contracts::scenario::profiles::{Bot, Weapon};
use physics::heights::dice::Dice;

/// A bot that is there.
#[derive(Debug, Clone, Copy)]
struct Target<'a> {
    /// The bot.
    bot: &'a Bot,
    /// Its health that is left.
    health: f64,
    /// When it appeared.
    born: f64,
}

/// A place in the list of the bots that are there at the same time.
struct Slot<'a> {
    /// The bot, if there is one.
    target: Option<Target<'a>>,
    /// When the next one appears.
    next: f64,
    /// How many are still to come, if that is limited.
    lives: Option<f64>,
}

/// What a shot did.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Strike {
    /// Whether it hit the head.
    pub is_head: bool,
    /// Its damage, as far as it gives points.
    pub damage: f64,
    /// Seconds that the bot was alive, if it died.
    pub age: Option<f64>,
}

/// All bots that somebody can shoot at. All times are those of the game.
pub(super) struct Gallery<'a> {
    /// The scenario.
    scenario: &'a Scenario,
    /// The places of the list.
    slots: Vec<Slot<'a>>,
    /// Which one appears next.
    choice: Choice<'a>,
    /// The chance for that.
    dice: Dice,
}

impl<'a> Gallery<'a> {
    /// Returns the bots of a scenario before the first one appears.
    pub fn new(scenario: &'a Scenario) -> Self {
        let bots = &scenario.bots.value;
        let lives = &scenario.bot_lives.value;
        let slots = (0..bots.count.max(1) as usize).map(|index| Slot {
            target: None,
            next: 0.0,
            lives: lives.get(index).copied().filter(|lives| *lives > 0.0),
        });
        Self {
            scenario,
            slots: slots.collect(),
            choice: Choice::new(bots),
            dice: Dice(SIMULATION.score_gallery.seed),
        }
    }

    /// Lets all bots appear for which it is time.
    pub fn fill(&mut self, now: f64) {
        let is_together = self.scenario.bots.value.together;
        if is_together && self.next().is_none_or(|next| next > now) {
            return;
        }
        for index in 0..self.slots.len() {
            let slot = &self.slots[index];
            if slot.target.is_none() && slot.next <= now && slot.lives != Some(0.0) {
                let target = self.choose(index).map(|bot| Target {
                    bot,
                    health: bot.character.health,
                    born: now,
                });
                let slot = &mut self.slots[index];
                slot.next = if target.is_some() { now } else { f64::INFINITY };
                slot.target = target;
            }
        }
    }

    /// Chooses the next target for a place of the list. Bots that are none, such as those that only wait for a time, are
    /// skipped as if they were gone at once.
    fn choose(&mut self, index: usize) -> Option<&'a Bot> {
        let kinds = &self.scenario.bots.value.kinds;
        (0..SIMULATION.score_gallery.tries).find_map(|_| {
            let kind = self.choice.next(index, &mut self.dice);
            let bot = &kinds[kind].profile.as_ref()?.value;
            (bot.scores && !bot.is_helper).then_some(bot)
        })
    }

    /// Returns when the next bot appears, if one does. Those that only come together wait for each other.
    pub fn next(&self) -> Option<f64> {
        let is_together = self.scenario.bots.value.together;
        if is_together && self.slots.iter().any(|slot| slot.target.is_some()) {
            return None;
        }
        let coming = self.slots.iter();
        let coming = coming.filter(|slot| slot.target.is_none() && slot.lives != Some(0.0));
        let times = coming.map(|slot| slot.next).filter(|next| next.is_finite());
        if is_together {
            times.reduce(f64::max)
        } else {
            times.reduce(f64::min)
        }
    }

    /// Returns the place of the bot that dies after the fewest shots.
    pub fn aim(&self, weapon: &Weapon, aim: Aim) -> Option<usize> {
        let slots = self.slots.iter().enumerate();
        let there = slots.filter_map(|(index, slot)| Some((index, slot.target.as_ref()?)));
        let shots = there.map(|(index, target)| (index, target.shots(weapon, aim)));
        let least = shots.min_by(|(_, one), (_, other)| one.total_cmp(other));
        least.map(|(index, _)| index)
    }

    /// Returns the damage of a shot at the bot at a place of the list.
    pub fn damage(&self, index: usize, weapon: &Weapon, aim: Aim) -> f64 {
        let target = self.slots[index].target.as_ref();
        target.map_or(0.0, |target| target.damage(weapon, aim))
    }

    /// Shoots at the bot at a place of the list.
    pub fn shoot(&mut self, index: usize, weapon: &Weapon, aim: Aim, now: f64) -> Strike {
        let is_capped = self.scenario.points.capped_damage.value;
        let slot = &mut self.slots[index];
        let Some(target) = &mut slot.target else {
            return Strike::default();
        };
        let bot = target.bot;
        let full = target.damage(weapon, aim);
        let left = target.health;
        let counted = if is_capped {
            target.capped(weapon, aim)
        } else {
            full
        };
        let is_mortal = !bot.character.invincible;
        let is_dead = is_mortal && full > 0.0 && left <= full;
        let age = now - target.born;
        target.health -= if is_mortal { full } else { 0.0 };
        if is_dead {
            slot.target = None;
            slot.next = now + bot.respawn_delay.min;
            slot.lives = slot.lives.map(|lives| (lives - 1.0).max(0.0));
        }
        Strike {
            is_head: aim == Aim::Head && bot.character.hitbox.head.is_some(),
            damage: counted,
            age: is_dead.then_some(age),
        }
    }
}

impl Target<'_> {
    /// Returns the damage of a shot with all bullets.
    fn damage(&self, weapon: &Weapon, aim: Aim) -> f64 {
        self.damage_of_one(weapon, aim) * weapon.bullets
    }

    /// Returns the damage of a shot that gives points if only the health that is left does. Bullets that hit at once
    /// all count up to the health before the shot, and projectiles up to the health after each of them. Nothing takes
    /// health from an invincible bot (docs/porting-followup.md, C-069).
    fn capped(&self, weapon: &Weapon, aim: Aim) -> f64 {
        let one = self.damage_of_one(weapon, aim);
        if weapon.projectile.is_none() {
            return one.min(self.health) * weapon.bullets;
        }
        let taken = if self.bot.character.invincible {
            0.0
        } else {
            one
        };
        let hits = (1..=weapon.bullets as u32).map(f64::from);
        let counted = hits.map(|hit| one.min((self.health - hit * taken).max(0.0)));
        counted.sum()
    }

    /// Returns the damage of one bullet.
    fn damage_of_one(&self, weapon: &Weapon, aim: Aim) -> f64 {
        let hitbox = &self.bot.character.hitbox;
        match aim {
            Aim::Head if hitbox.head.is_some() => weapon.damage.head,
            _ if hitbox.only_headshots => 0.0,
            _ => weapon.damage.body,
        }
    }

    /// Returns how many shots it takes until it dies.
    fn shots(&self, weapon: &Weapon, aim: Aim) -> f64 {
        let damage = self.damage(weapon, aim);
        if self.bot.character.invincible || damage <= 0.0 {
            f64::INFINITY
        } else {
            (self.health / damage).ceil()
        }
    }
}
