//! Lets a player move in the map frame by frame.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::reins::Reins;
use super::{Fate, Run, Traveler};
use crate::SIMULATION;
use contracts::SCENARIO;
use contracts::scenario::map::{Map, Spawn};
use contracts::scenario::profiles::{Character, Possession};
use geometry::space::Point;
use physics::PHYSICS;
use physics::drag::brake;

use physics::obstacles::Obstacles;
use physics::walking::Walls;

/// What a player holds during a frame.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Keys {
    /// Where the player looks, as an angle to the right of the x axis.
    pub yaw: f64,
    /// How much the keys lead ahead and to the right, from -1 to 1.
    pub ways: [f64; 2],
    /// Whether the jump key is held.
    pub jumps: bool,
}

/// Where a player begins each life.
pub struct Stand<'a> {
    /// The player there.
    traveler: Traveler<'a>,
    /// The recording that moves the player, if one does.
    possession: Option<&'a Possession>,
    /// Seed of its chances.
    seed: u64,
}

impl<'a> Stand<'a> {
    /// Returns the start of a player at a spawn point.
    pub fn new(
        character: &'a Character,
        spawn: &Spawn,
        map: &'a Map,
        obstacles: &'a Obstacles,
    ) -> Self {
        Self {
            traveler: Traveler::of_player(character, spawn, map, obstacles),
            possession: None,
            seed: 0,
        }
    }

    /// Lets a recording move the player.
    pub fn led_by(self, possession: Option<&'a Possession>, seed: u64) -> Self {
        Self {
            possession,
            seed,
            ..self
        }
    }

    /// Begins a life.
    fn life(&'a self) -> Run<'a> {
        let mut run = Run::new(&self.traveler, 0);
        run.settle();
        run
    }

    /// Begins the recording of a life after some others.
    fn reins(&self, deaths: u32) -> Option<Reins<'a>> {
        let seed = self.seed.wrapping_add(u64::from(deaths));
        self.possession
            .map(|possession| Reins::new(possession, seed))
    }
}

/// A player.
pub struct Hero<'a> {
    /// Where each life begins.
    stand: &'a Stand<'a>,
    /// The life.
    run: Run<'a>,
    /// The recording that moves the player, if one does.
    reins: Option<Reins<'a>>,
    /// When it began.
    born: f64,
    /// How often the player has died.
    pub deaths: u32,
}

impl<'a> Hero<'a> {
    /// Begins the first life.
    pub fn new(stand: &'a Stand<'a>) -> Self {
        Self {
            stand,
            run: stand.life(),
            reins: stand.reins(0),
            born: 0.0,
            deaths: 0,
        }
    }

    /// Returns where the middle of the body is.
    pub fn middle(&self) -> Point {
        self.run.middle()
    }

    /// Returns where the eyes are.
    pub fn eyes(&self) -> Point {
        self.middle() + Point::new(0.0, 0.0, self.stand.traveler.character.eye_height)
    }

    /// Returns the part of the health that is left.
    pub fn health(&self) -> f64 {
        let whole = self.stand.traveler.character.health;
        if whole > 0.0 {
            (self.run.health / whole).clamp(0.0, 1.0)
        } else {
            1.0
        }
    }

    /// Tells whether the player stands on something.
    pub fn stands(&self) -> bool {
        self.run.climb.stands
    }

    /// Returns how strongly hits push the player compared to others.
    pub fn lightness(&self) -> f64 {
        self.stand.traveler.character.knockback
    }

    /// Takes health away unless nothing can do that, and adds a speed. That only lifts it off the ground if it is faster than
    /// what gravity takes away in a frame (docs/porting-followup.md, C-009).
    pub fn suffer(&mut self, damage: f64, speed: Point) {
        if !self.stand.traveler.character.invincible {
            self.run.health -= damage;
        }
        let own = &mut self.run.body.speed;
        *own = [own[0] + speed.x, own[1] + speed.y];
        let movement = &self.stand.traveler.character.movement;
        let climb = &mut self.run.climb;
        climb.lift(movement, climb.speed + speed.z);
    }

    /// Lives for a frame.
    pub fn step(&mut self, keys: Keys, now: f64) {
        let age = now - self.born;
        let Self {
            run, stand, reins, ..
        } = self;
        let character = stand.traveler.character;
        let movement = &character.movement;
        run.look();
        let is_dead = run.suffer(age, &mut Fate::default()) && character.health > 0.0;
        if is_dead || run.climb.height < -SIMULATION.zones_hero.deepest {
            self.deaths += 1;
            self.born = now + PHYSICS.clock.frame;
            self.run = stand.life();
            self.run.climb.come_back();
            self.reins = stand.reins(self.deaths);
            return;
        }
        let obstacles = stand.traveler.obstacles;
        let ways = reins.as_mut().map_or(keys.ways, |reins| {
            reins.ways(age, run.middle(), keys.yaw, obstacles)
        });
        run.climb.hold(movement, keys.jumps, age, &mut run.dice);
        let fall = run.climb.speed - movement.gravity * SCENARIO.map.gravity * PHYSICS.clock.frame;
        run.climb
            .step(movement, None, None, run.heights, age, &mut run.dice);
        run.slip(fall);
        let (y, x) = keys.yaw.sin_cos();
        let walls = Walls {
            near: run.near.all(),
            others: &[],
            radius: character.hitbox.radius,
            reach: 0.0,
        };
        let front = [[x, y], [-y, x]];
        run.body.go(movement, ways, front, run.climb.stands, walls);
        brake(movement, &mut run.body, &mut run.climb);
    }
}

#[cfg(test)]
mod tests;
