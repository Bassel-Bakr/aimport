//! Tells which bots survive the hits of the new weapon.

use crate::games::aimbeast::characters::{SHORTEST_INTERVAL, merged_bullets};
use crate::model::Scenario;
use crate::model::profiles::{Bot, Weapon};

/// The hits of a weapon on the bots of a scenario.
pub(super) struct Hits<'a> {
    /// The weapon.
    pub weapon: &'a Weapon,
    /// Whether hits on the body of any bot do nothing.
    only_headshots: bool,
}

/// The shots of a weapon that hit a bot and do not kill it at once.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::games::aimbeast) struct Shots {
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

    /// Tells whether the player can hit a bot and does not kill it with a single hit.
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
        let Weapon {
            bullets,
            shot_interval,
            ..
        } = *self.weapon;
        let on_head = self.only_heads_count(bot);
        let is_survived = !bot.is_helper && self.survives(bot, on_head, bullets);
        is_survived.then(|| Shots {
            interval: shot_interval.max(SHORTEST_INTERVAL),
            damage: self.damage(on_head) * bullets,
            hits: bullets / merged_bullets(self.weapon),
        })
    }

    /// Returns the damage of a bullet that hits the head, or the body.
    fn damage(&self, on_head: bool) -> f64 {
        let damage = self.weapon.damage;
        if on_head { damage.head } else { damage.body }
    }

    /// Tells whether a bot survives some bullets that hit its head, or its body.
    fn survives(&self, bot: &Bot, on_head: bool, bullets: f64) -> bool {
        let character = &bot.character;
        character.invincible || character.health > self.damage(on_head) * bullets
    }
}
