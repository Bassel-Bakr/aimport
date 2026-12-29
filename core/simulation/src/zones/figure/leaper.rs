//! The legs of a character of KovaaKs, which cannot stand on others and jumps off them (0x142aedc30).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::super::crowd::Blocker;
use crate::SIMULATION;
use geometry::maths::Maths;
use geometry::space::Point;
use physics::ground::{Legs, Motor};
use physics::heights::dice::Dice;
use std::f64::consts::TAU;

/// A character that moves among others.
#[derive(Debug)]
pub(super) struct Leaper<'a> {
    /// What its keys do.
    pub legs: Legs<'a>,
    /// The speed of its next jump.
    pub leap: f64,
    /// Its random numbers.
    pub dice: &'a mut Dice,
    /// All bodies of others that it cannot move through, in the order of their numbers.
    pub bodies: &'a [Blocker],
}

impl Motor for Leaper<'_> {
    /// Changes its speed on the ground.
    fn walk(&mut self, speed: &mut Point, time: f64) {
        self.legs.walk(speed, time);
    }

    /// Takes its share of its acceleration in the air for a whole fall.
    fn begin_fall(&mut self, speed: Point) -> bool {
        self.legs.begin_fall(speed)
    }

    /// Changes the level part of its speed in the air. Without its keys it only loses their acceleration: what the ground, the air and friction
    /// do still follows their direction (0x141041340).
    fn fall(&mut self, speed: &mut Point, has_keys: bool, time: f64) {
        let control = self.legs.control;
        self.legs.control = if has_keys { control } else { 0.0 };
        self.legs.fall(speed, true, time);
        self.legs.control = control;
    }

    /// Changes its speed while it flies along its view.
    fn fly(&mut self, speed: &mut Point, time: f64) {
        self.legs.fly(speed, time);
    }

    /// Gets a part of its highest speed in a random direction, but no more than that at all if its level part is faster, and a part of the
    /// speed of its next jump up (0x142b39f20, 0x142b37a70 and 0x142b387f0). The speed of the very part on which it stood comes on top, with that by which it
    /// turns under its feet (0x142b460f0, 0x141043d50 and 0x142b37fb0).
    fn leave(&mut self, speed: Point, other: usize, [_, feet]: [Point; 2]) -> Option<Point> {
        let [share, lean, jump] = SIMULATION.zones_figure.leaving;
        let most = self.legs.body.most(self.legs.movement) * share;
        let (y, x) = (self.dice.fine() * TAU).sine_cosine();
        let next = speed + Point::new(x, y, lean).unit() * most;
        let next = if next.x.hypotenuse(next.y) > most {
            next.unit() * most
        } else {
            next
        };
        let taken = self
            .bodies
            .get(other)
            .map_or(Point::default(), |body| body.speed_at(feet));
        Some(Point::new(next.x, next.y, self.leap * jump) + taken)
    }
}
