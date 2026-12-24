//! Tells which bots survive the hits of the new weapon.

use crate::common::weapons::SHORTEST_INTERVAL;
use crate::common::weapons::merged_bullets;
use contracts::model::Scenario;
use contracts::model::profiles::Bot;
use contracts::model::profiles::Character;
use contracts::model::profiles::Weapon;

/// Real seconds that a player usually needs to aim at a new target.
const AIMING: f64 = 1.0;

/// The hits of a weapon on the bots of a scenario.
pub(crate) struct Hits<'a> {
    /// The weapon.
    pub weapon: &'a Weapon,
    /// Whether hits on the body of any bot do nothing.
    only_headshots: bool,
}

/// The shots of a weapon that hit a bot and do not kill it at once.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Shots {
    /// Time from one to the next.
    pub interval: f64,
    /// Damage of all bullets of one.
    pub damage: f64,
    /// How many hits one is in the game.
    pub hits: f64,
}

impl<'a> Hits<'a> {
    /// Takes a weapon and the bots of a scenario.
    pub fn new(weapon: &'a Weapon, model: &Scenario) -> Self {
        Self {
            weapon,
            only_headshots: model.points.only_headshots.value,
        }
    }

    /// Tells whether a bot can die within a time, if all shots hit it or because it loses its health by
    /// itself.
    pub fn may_kill(&self, bot: &Bot, time: f64) -> bool {
        let Character {
            invincible,
            health,
            regeneration,
            ..
        } = bot.character;
        let Shots {
            interval, damage, ..
        } = self.any_shots(bot);
        let loss = damage / interval - regeneration;
        !invincible && loss * time >= health
    }

    /// Returns how long a bot lives in a run with some length, if the player needs a moment to aim at it and then hits
    /// with each shot. The game has some speed, and all times are those in the game.
    pub fn life(&self, bot: &Bot, run: f64, time_scale: f64) -> f64 {
        let Shots {
            interval, damage, ..
        } = self.any_shots(bot);
        let shots = (bot.character.health / damage).ceil().max(1.0);
        if self.may_kill(bot, run) {
            let own = bot.character.life().unwrap_or(run);
            (AIMING * time_scale + (shots - 1.0) * interval)
                .min(own)
                .min(run)
        } else {
            run
        }
    }

    /// Tells whether a bot is a target that a single hit does not kill.
    pub fn is_survivor(&self, bot: &Bot) -> bool {
        !bot.is_helper && self.is_survived(bot, self.only_heads_count(bot))
    }

    /// Tells whether a bot survives a hit on the head, or one on the body.
    pub fn is_survived(&self, bot: &Bot, on_head: bool) -> bool {
        self.survives(bot, on_head, merged_bullets(self.weapon))
    }

    /// Tells whether only hits on the head of a bot count.
    pub fn only_heads_count(&self, bot: &Bot) -> bool {
        let hitbox = &bot.character.hitbox;
        hitbox.head.is_some() && (self.only_headshots || hitbox.only_headshots)
    }

    /// Returns the shots that hit a bot, if it survives one of them with all its bullets.
    pub fn shots(&self, bot: &Bot) -> Option<Shots> {
        let on_head = self.only_heads_count(bot);
        let is_survived = !bot.is_helper && self.survives(bot, on_head, self.weapon.bullets);
        is_survived.then(|| self.any_shots(bot))
    }

    /// Returns the shots that hit a bot, also if one of them kills it.
    fn any_shots(&self, bot: &Bot) -> Shots {
        let Weapon {
            bullets,
            shot_interval,
            ..
        } = *self.weapon;
        Shots {
            interval: shot_interval.max(SHORTEST_INTERVAL),
            damage: self.damage(self.only_heads_count(bot)) * bullets,
            hits: bullets / merged_bullets(self.weapon),
        }
    }

    /// Returns the damage of a bullet that hits the head, or the body.
    fn damage(&self, on_head: bool) -> f64 {
        let damage = self.weapon.damage;
        if on_head { damage.head } else { damage.body }
    }

    /// Tells whether a bot survives some bullets that hit its head, or its body.
    fn survives(&self, bot: &Bot, on_head: bool, bullets: f64) -> bool {
        bot.survives(self.damage(on_head) * bullets)
    }
}
