//! A jetpack that starts and stops by its own times, and minds the floor and the ceiling.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use crate::PHYSICS;
use std::mem;

use crate::distances::draw;
use crate::heights::dice::Dice;
use contracts::scenario::profiles::Range;

/// When a jetpack starts and stops, and what it does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Jet {
    /// Time until it may start.
    pub interval: Range,
    /// Time until it may stop.
    pub duration: Range,
    /// Chance to start after each time.
    pub starts: f64,
    /// Chance to stop after each time.
    pub stops: f64,
    /// Its acceleration, of which each start draws one.
    pub force: Range,
    /// Time after each start until that is there in full. It grows evenly.
    pub ramp: f64,
    /// Highest speed up while it is on, whatever led to it.
    pub speed: f64,
    /// How much of the speed of a fall it takes away in each second.
    pub braking: f64,
    /// How close the floor has to be so that it starts at once, and the ceiling so that it stops.
    pub clearances: [f64; 2],
    /// The jump at each start, if there is one.
    pub jump: Option<Hop>,
}

/// A jump that comes with the start of a jetpack.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hop {
    /// Its speed.
    pub speed: f64,
    /// Room above the bot that it needs.
    pub room: f64,
}

/// Whether a jetpack is on. It has a timer for each, and the one for the next stop also goes on after the
/// ceiling has stopped it.
#[derive(Debug)]
pub struct Burner {
    /// Its full acceleration since its last start, if it is on.
    force: Option<f64>,
    /// When it has that.
    full: f64,
    /// When it tries to start.
    start: f64,
    /// When it tries to stop.
    stop: f64,
    /// Whether it has just started.
    is_new: bool,
}

impl Burner {
    /// Returns a jetpack that is off and waits for its first start.
    pub fn new(jet: &Jet, now: f64, dice: &mut Dice) -> Self {
        Self {
            force: None,
            full: now,
            start: now + draw(jet.interval, dice),
            stop: f64::INFINITY,
            is_new: false,
        }
    }

    /// Returns the speed up of a bot after a frame with its jetpack, before gravity changes it. The bot has
    /// some room below and above it.
    pub fn step(
        &mut self,
        jet: &Jet,
        [below, above]: [f64; 2],
        speed: f64,
        now: f64,
        dice: &mut Dice,
    ) -> f64 {
        self.switch(jet, now, dice);
        let [floor, ceiling] = jet.clearances;
        if self.force.is_none() && below < floor {
            self.turn_on(jet, now, dice);
        } else if self.force.is_some() && above < ceiling {
            self.turn_off(jet, now, dice);
        }
        let is_new = mem::take(&mut self.is_new);
        let hop = jet.jump.filter(|hop| is_new && above >= hop.room);
        let speed = hop.map_or(speed, |hop| hop.speed);
        let Some(force) = self.force else {
            return speed;
        };
        let missing = ((self.full - now) / jet.ramp.max(PHYSICS.clock.frame)).clamp(0.0, 1.0);
        let force = force * (1.0 - missing);
        let kept = 1.0 - (jet.braking * PHYSICS.clock.frame).min(1.0);
        let braked = if speed < 0.0 { speed * kept } else { speed };
        (braked + force * PHYSICS.clock.frame).min(jet.speed)
    }

    /// Does what the timers want if they are over.
    fn switch(&mut self, jet: &Jet, now: f64, dice: &mut Dice) {
        if now >= self.stop {
            self.stop = now + draw(jet.duration, dice).max(PHYSICS.clock.frame);
            if dice.roll() < jet.stops {
                self.stop = f64::INFINITY;
                self.turn_off(jet, now, dice);
            }
        }
        if now >= self.start {
            self.start = now + draw(jet.interval, dice).max(PHYSICS.clock.frame);
            if dice.roll() < jet.starts {
                self.turn_on(jet, now, dice);
            }
        }
    }

    /// Starts it.
    fn turn_on(&mut self, jet: &Jet, now: f64, dice: &mut Dice) {
        self.is_new = true;
        self.force = Some(draw(jet.force, dice));
        self.full = now + jet.ramp;
        self.start = f64::INFINITY;
        self.stop = now + draw(jet.duration, dice).max(PHYSICS.clock.frame);
    }

    /// Stops it. It waits for its next start from now on.
    fn turn_off(&mut self, jet: &Jet, now: f64, dice: &mut Dice) {
        self.force = None;
        self.start = now + draw(jet.interval, dice).max(PHYSICS.clock.frame);
    }
}

#[cfg(test)]
mod tests;
