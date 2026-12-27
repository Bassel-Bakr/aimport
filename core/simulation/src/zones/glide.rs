//! Targets that fly away from their bodies, one way up or down at a time (docs/app.md).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use crate::SIMULATION;
use physics::PHYSICS;
use physics::heights::dice::Dice;
use std::mem;

/// How the target of a bot flies a way up or down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glider {
    /// Its mean speed on a way, unless it is as fast as the bot.
    pub speed: Option<f64>,
    /// Its shortest way.
    pub shortest: f64,
    /// How fast it is at the start and at the end of a way, as parts of its mean speed.
    pub ends: [f64; 2],
    /// Whether it ends each way before it begins another one.
    pub is_whole: bool,
    /// How close a floor and a ceiling have to be to turn it around.
    pub ranges: [f64; 2],
}

/// Returns the length of a frame of the game, of which there are several in one of the simulation.
pub fn frame() -> f64 {
    PHYSICS.clock.frame / SIMULATION.zones_glide.steps as f64
}

impl Glider {
    /// Returns which part of a way is behind it after a part of the time for that.
    fn part(&self, time: f64) -> f64 {
        let [first, last] = self.ends;
        let time = time.min(1.0);
        let rest = 1.0 - time;
        time * time * (3.0 - 2.0 * time) + time * rest * (first * rest - last * time)
    }
}

/// A way that a target flies.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Leg {
    /// How far it goes up, or down if that is negative.
    way: f64,
    /// How long it takes. It never ends if nothing moves the target.
    time: f64,
    /// How long ago it began.
    past: f64,
    /// How far the target is on it.
    flown: f64,
}

/// Where a target is on its ways.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Glide {
    /// How far its last way went up, or down if that is negative.
    last: f64,
    /// Its way now.
    leg: Option<Leg>,
}

impl Glide {
    /// Begins a way, unless the target has to end another one first. The bot has a speed.
    pub fn begin(&mut self, glider: &Glider, way: f64, speed: f64) {
        if glider.is_whole && self.leg.is_some() {
            return;
        }
        let way = if way.abs() > glider.shortest {
            way
        } else if way > 0.0 {
            glider.shortest
        } else {
            -glider.shortest
        };
        self.start(glider, way, speed);
    }

    /// Begins a way.
    fn start(&mut self, glider: &Glider, way: f64, speed: f64) {
        let time = way.abs() / glider.speed.unwrap_or(speed);
        self.last = way;
        self.leg = Some(Leg {
            way,
            time: if time > 0.0 { time } else { f64::INFINITY },
            past: 0.0,
            flown: 0.0,
        });
    }

    /// Moves the target for a frame of the game, and returns how far up that is. It knows how far it is from the floor and
    /// from the ceiling. If one of them is too close, it turns around, and begins a way of another length.
    pub fn step(
        &mut self,
        glider: &Glider,
        [down, up]: [f64; 2],
        speed: f64,
        dice: &mut Dice,
    ) -> f64 {
        let is_close = [down < glider.ranges[0], up < glider.ranges[1]];
        if is_close != [false; 2] {
            let turns = is_close[usize::from(self.last > 0.0)];
            let factor = dice.span(SIMULATION.zones_glide.renewed);
            let way = if turns { -self.last } else { self.last };
            self.start(glider, way * factor, speed);
        }
        let Some(leg) = &mut self.leg else {
            return 0.0;
        };
        leg.past += frame();
        let flown = leg.way * glider.part(leg.past / leg.time);
        let gain = flown - mem::replace(&mut leg.flown, flown);
        if leg.past >= leg.time {
            self.leg = None;
        }
        gain
    }
}

#[cfg(test)]
mod tests;
