//! Bots that shoot at the player (docs/porting-followup.md, C-056).

use serde::Serialize;

use crate::distances::{FRAME, draw};
use crate::heights::dice::Dice;
use crate::model::map::Obstacles;
use crate::model::profiles::{Gun, Weapon};
use crate::model::space::Point;
use crate::stage::{Living, Stage, numbers};
use crate::walls::Rule;
use crate::zones::hero::Hero;

/// Chance of a shot to hit if nobody knows it.
const USUAL: f64 = 0.35;

/// How far in centimetres a miss is off along each axis.
const MISS: [f64; 2] = [150.0, 300.0];

/// A shot of a bot, as a line.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Shot {
    /// Where it began.
    pub from: [f32; 3],
    /// Where it led.
    pub to: [f32; 3],
}

/// A bot that may shoot.
#[derive(Debug, Clone, Copy)]
struct Shooter {
    /// Its number.
    number: u64,
    /// When it shoots next, if it sees the player.
    next: f64,
}

/// How all bots shoot.
pub(crate) struct Fire<'a> {
    /// What stops their shots.
    screens: &'a Obstacles,
    /// The bots at the places of the list.
    shooters: Vec<Shooter>,
    /// The chance for everything.
    dice: Dice,
}

impl<'a> Fire<'a> {
    /// Begins without any bots, in a room with things that stop shots.
    pub fn new(screens: &'a Obstacles, count: usize) -> Self {
        let nobody = Shooter {
            number: 0,
            next: f64::INFINITY,
        };
        Self {
            screens,
            shooters: vec![nobody; count],
            dice: Dice(1),
        }
    }

    /// Lets all bots shoot that can, and returns their shots.
    pub fn step<R: Rule>(&mut self, stage: &Stage<R>, hero: &mut Hero, now: f64) -> Vec<Shot> {
        let bots = stage.slots.iter().enumerate();
        let bots = bots.filter_map(|(index, slot)| Some((index, slot.bot.as_ref()?)));
        let armed = bots.filter_map(|(index, bot)| Some((index, bot, stage.gun(bot)?)));
        let shots = armed.filter_map(|(index, bot, gun)| {
            let from = bot.actor.middle();
            self.is_due(index, bot, gun, hero.middle(), now)
                .then(|| self.shoot(gun, from, hero))
        });
        shots.collect()
    }

    /// Tells whether a bot shoots now. It has to see the player for its delay first.
    fn is_due<R>(
        &mut self,
        index: usize,
        bot: &Living<R>,
        gun: &Gun,
        player: Point,
        now: f64,
    ) -> bool
    where
        R: Rule,
    {
        let shooter = &mut self.shooters[index];
        let way = player - bot.actor.middle();
        let sees = is_open(self.screens, bot.actor.middle(), way, gun.weapon.reach);
        if shooter.number != bot.number || !sees {
            shooter.number = bot.number;
            shooter.next = f64::INFINITY;
        }
        if sees && shooter.next == f64::INFINITY {
            shooter.next = now + draw(gun.delay, &mut self.dice);
        }
        let is_due = now >= shooter.next;
        if is_due {
            shooter.next += gun.weapon.shot_interval.max(FRAME);
        }
        is_due
    }

    /// Shoots at the player.
    fn shoot(&mut self, gun: &Gun, from: Point, hero: &mut Hero) -> Shot {
        let player = hero.middle();
        let is_hit = self.dice.roll() < gun.chance.unwrap_or(USUAL);
        let to = if is_hit {
            let way = player - from;
            hero.suffer(damage(&gun.weapon, way.length()), push(gun, way, hero));
            player
        } else {
            player + Point::from([(); 3].map(|()| self.miss()))
        };
        Shot {
            from: numbers(from),
            to: numbers(to),
        }
    }

    /// Returns how far a miss is off along an axis.
    fn miss(&mut self) -> f64 {
        let far = self.dice.span(MISS);
        if self.dice.roll() < 0.5 { far } else { -far }
    }
}

/// Tells whether nothing is between a point and the end of a way, and that is in reach.
fn is_open(screens: &Obstacles, from: Point, way: Point, reach: Option<f64>) -> bool {
    let far = way.length();
    let wall = || screens.way(from, way.unit());
    far <= reach.unwrap_or(f64::INFINITY) && wall().is_none_or(|wall| wall >= far)
}

/// Returns the damage of a hit from a distance.
fn damage(weapon: &Weapon, far: f64) -> f64 {
    let full = weapon.damage.body;
    weapon.falloff.map_or(full, |falloff| {
        let span = (falloff.end - falloff.start).max(f64::EPSILON);
        let part = ((far - falloff.start) / span).clamp(0.0, 1.0);
        full + (falloff.damage - full) * part
    })
}

/// Returns the speed that a hit adds to the player.
fn push(gun: &Gun, way: Point, hero: &Hero) -> Point {
    let Some(knockback) = gun.weapon.knockback else {
        return Point::default();
    };
    let speed = if hero.stands() {
        knockback.ground
    } else {
        knockback.air
    };
    let level = Point::new(way.x, way.y, 0.0).unit() * knockback.level.mean();
    way.unit() * speed * hero.lightness() + level + Point::new(0.0, 0.0, knockback.up.mean())
}
