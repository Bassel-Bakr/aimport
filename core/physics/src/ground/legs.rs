//! Changes the speed of a capsule by the keys of somebody, with the rules of its body.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::Motor;
use crate::walking::Body;
use contracts::scenario::profiles::{Movement, Whole};
use geometry::space::Point;

/// Somebody who flies along its view.
#[derive(Debug, Clone, Copy)]
pub struct Soaring {
    /// How it flies.
    pub whole: Whole,
    /// Its keys ahead, to the right and up.
    pub keys: [f64; 3],
    /// These directions of its view.
    pub view: [[f64; 3]; 3],
}

/// The keys of somebody.
#[derive(Debug)]
pub struct Legs<'a> {
    /// Its body.
    pub body: &'a mut Body,
    /// How it moves.
    pub movement: &'a Movement,
    /// Its keys ahead and to the right.
    pub keys: [f64; 2],
    /// These directions.
    pub front: [[f64; 2]; 2],
    /// How it flies, if it does that along its view.
    pub soaring: Option<Soaring>,
    /// Share of its acceleration that it has in the air.
    pub control: f64,
}

impl Legs<'_> {
    /// Lets the body change its level speed.
    fn change(&mut self, speed: &mut Point, change: impl FnOnce(&mut Self)) {
        self.body.speed = [speed.x, speed.y];
        change(self);
        [speed.x, speed.y] = self.body.speed;
    }
}

impl Legs<'_> {
    /// Changes a speed on the ground with an acceleration below 0.
    pub fn turn_back(&mut self, speed: &mut Point, time: f64) {
        self.change(speed, |legs| {
            legs.body
                .turn_back(legs.movement, legs.keys, legs.front, time);
        });
    }
}

impl Motor for Legs<'_> {
    /// Changes a speed on the ground.
    fn walk(&mut self, speed: &mut Point, time: f64) {
        self.change(speed, |legs| {
            legs.body.drive(legs.movement, legs.keys, legs.front, time);
        });
    }

    /// Takes its share of its acceleration in the air for a whole fall.
    fn begin_fall(&mut self, speed: Point) -> bool {
        if !self.movement.rules.keeps_control {
            self.control = Body::boosted([speed.x, speed.y], self.control);
        }
        let has_keys = self
            .body
            .way(self.movement, self.keys, self.front)
            .is_some();
        has_keys && self.control != 0.0 && self.movement.acceleration > 0.0
    }

    /// Changes the level part of a speed in the air.
    fn fall(&mut self, speed: &mut Point, has_keys: bool, time: f64) {
        self.change(speed, |legs| {
            let way = legs.body.way(legs.movement, legs.keys, legs.front);
            let way = way.filter(|_| has_keys);
            legs.body.blow(legs.movement, legs.control, way, time);
        });
    }

    /// Changes a speed while it flies along its view.
    fn fly(&mut self, speed: &mut Point, time: f64) {
        let Some(soaring) = self.soaring else { return };
        let before = [speed.x, speed.y, speed.z];
        let (next, _) = self.body.thrust(self.movement, &soaring, before, time);
        *speed = Point::from(next);
    }
}
