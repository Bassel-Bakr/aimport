//! A jetpack of the game with its records, and how it moves a bot between the floor and the ceiling.

#[cfg(test)]
mod tests;

use contracts::SCENARIO;
use physics::PHYSICS;
use std::mem;

use crate::common::engine::pull;
use crate::common::lifts::Rhythm;
use crate::file::format::Value;
use crate::file::parts::{NamedValue, number};

use physics::heights::body::{Body, Drive};
use physics::heights::dice::Dice;
use physics::heights::pushed::{Lift, Pushed, ends};

/// Top speed of a jetpack without a limit.
pub(crate) const NO_LIMIT: f64 = 100_000.0;

/// A jump at each start of a jetpack that has no force.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Jump {
    /// Its speed.
    pub speed: f64,
    /// Distance to the ceiling below which the bot does not jump.
    pub ceiling: f64,
}

/// Settings of a jetpack of the game, and of the fall of its bot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Settings {
    /// Distance to the floor at which it starts at once.
    pub floor: f64,
    /// Distance to the ceiling at which it stops.
    pub ceiling: f64,
    /// Its lowest and highest acceleration, of which each start draws one.
    pub force: [f64; 2],
    /// Time until it tries to stop.
    pub on: [f64; 2],
    /// Time until it tries to start.
    pub off: [f64; 2],
    /// Chance to start.
    pub starts: f64,
    /// Chance to stop.
    pub stops: f64,
    /// Highest speed up while it is on.
    pub fastest: f64,
    /// Acceleration of a fall.
    pub gravity: f64,
    /// Highest speed of a fall.
    pub terminal: f64,
    /// How much of the speed of a fall it takes away in each second while it is on.
    pub braking: f64,
    /// The jump at each start, if it has no force.
    pub jump: Option<Jump>,
}

impl Settings {
    /// Takes over what a bot does with its jump key and how it falls, with two clearances.
    pub fn new(target: &Pushed, rhythm: Rhythm, [floor, ceiling]: [f64; 2]) -> Self {
        let plain = Self {
            floor,
            ceiling,
            force: [0.0; 2],
            on: ends(rhythm.duration),
            off: ends(rhythm.interval),
            starts: rhythm.starts,
            stops: rhythm.stops,
            fastest: NO_LIMIT,
            gravity: target.gravity,
            terminal: target.terminal(),
            braking: 0.0,
            jump: None,
        };
        match target.lift {
            Lift::Jetpack(jetpack) => Self {
                force: [jetpack.acceleration; 2],
                fastest: jetpack.speed,
                ..plain
            },
            Lift::Jumps { speed, .. } => Self {
                ceiling: 0.0,
                jump: Some(Jump { speed, ceiling }),
                ..plain
            },
        }
    }

    /// Returns the records of the jetpack.
    pub fn jetpack_records(&self) -> Vec<NamedValue> {
        let mut records = vec![
            ("JetpackMinFloorClearance", number(self.floor)),
            ("JetpackMinCeilingClearance", number(self.ceiling)),
            ("JetpackRandomizeForce", Value::Bool(true)),
            ("JetpackForceMin", number(self.force[0])),
            ("JetpackForceMax", number(self.force[1])),
            ("JetpackForceDurationMin", number(self.on[0])),
            ("JetpackForceDurationMax", number(self.on[1])),
            ("JetpackActivationIntervalMin", number(self.off[0])),
            ("JetpackActivationIntervalMax", number(self.off[1])),
            ("JetpackActivationChance", number(self.starts)),
            ("JetpackDeactivationChance", number(self.stops)),
            ("JetpackMaxSpeed", number(self.fastest)),
            ("JetpackFallingBrakingSpeedSpin", number(self.braking)),
        ];
        records.extend(self.jump.iter().flat_map(|jump| {
            [
                ("JumpVelocity", number(jump.speed)),
                ("MinJumpCeilingClearance", number(jump.ceiling)),
            ]
        }));
        records
    }

    /// Returns the records of the fall.
    pub fn fall_records(&self) -> Vec<NamedValue> {
        let is_limited = self.terminal < PHYSICS.heights.fastest_fall;
        vec![
            (
                "GravityScale",
                number(self.gravity / SCENARIO.map.gravity / pull()),
            ),
            ("LimitTerminalVelocity?", Value::Bool(is_limited)),
            ("TerminalVelocity", number(self.terminal)),
            ("TerminalVelocityDrag", number(0.0)),
        ]
    }

    /// Plays one run of a bot that appears at a height between two bounds, and adds its heights to a
    /// pattern.
    pub(crate) fn play(
        &self,
        bounds: [f64; 2],
        start: f64,
        dice: &mut Dice,
        pattern: &mut Vec<f32>,
    ) {
        let start = start.clamp(bounds[0], bounds[1]);
        let mut body = Body::new(bounds, self.terminal, start, pattern);
        let edges = [bounds[0] + self.floor, bounds[1] - self.ceiling];
        let mut switch = Switch::new(self, dice);
        while body.time_left() > PHYSICS.heights.soon {
            switch.mind(body.height, edges, dice);
            if mem::take(&mut switch.is_new) {
                self.leave(&mut body, bounds[1]);
            }
            let drive = Drive {
                pull: -self.gravity,
                thrust: switch.force.unwrap_or(0.0),
                fastest: self.fastest,
                braking: self.braking,
            };
            let most = switch
                .time_left()
                .min(body.time_left())
                .max(PHYSICS.heights.soon);
            let time = body.advance(&drive, edges, most);
            switch.pass(time, dice);
        }
    }

    /// Lets a bot jump whose jetpack has just started, unless it is too close to the highest place.
    fn leave(&self, body: &mut Body, highest: f64) {
        let jump = self
            .jump
            .filter(|jump| highest - body.height >= jump.ceiling);
        if let Some(jump) = jump {
            body.jump(jump.speed);
        }
    }
}

/// What turns a jetpack on and off. It has a timer for each, and only a start at the floor stops the
/// one for the next start. So after the ceiling has stopped it, the other timer still ends, and may
/// make it wait once more.
struct Switch<'a> {
    /// The settings.
    settings: &'a Settings,
    /// Its acceleration since its last start, if it is on.
    force: Option<f64>,
    /// Time until it tries to start.
    start: f64,
    /// Time until it tries to stop.
    stop: f64,
    /// Whether it has just started.
    is_new: bool,
}

impl<'a> Switch<'a> {
    /// Starts with a jetpack that is off.
    fn new(settings: &'a Settings, dice: &mut Dice) -> Self {
        Self {
            settings,
            force: None,
            start: dice.span(settings.off),
            stop: f64::INFINITY,
            is_new: false,
        }
    }

    /// Returns the time until one of the timers ends.
    fn time_left(&self) -> f64 {
        self.start.min(self.stop)
    }

    /// Turns it on.
    fn turn_on(&mut self, dice: &mut Dice) {
        self.start = f64::INFINITY;
        self.stop = dice.span(self.settings.on);
        self.force = Some(dice.span(self.settings.force));
        self.is_new = true;
    }

    /// Turns it off. It waits for its next start from now on.
    fn turn_off(&mut self, dice: &mut Dice) {
        self.force = None;
        self.start = dice.span(self.settings.off);
    }

    /// Turns it off near the ceiling and on near the floor. Where both are near, it stays off, because
    /// it stops before it has lifted anything. A clearance of 0 does nothing.
    fn mind(&mut self, height: f64, [low, high]: [f64; 2], dice: &mut Dice) {
        if self.settings.ceiling > 0.0 && height > high {
            if self.force.is_some() {
                self.turn_off(dice);
            }
        } else if self.force.is_none() && self.settings.floor > 0.0 && height < low {
            self.turn_on(dice);
        }
    }

    /// Lets time pass, and does what the timers want.
    fn pass(&mut self, time: f64, dice: &mut Dice) {
        self.start -= time;
        self.stop -= time;
        let [starts, stops] = [
            self.start <= PHYSICS.heights.soon,
            self.stop <= PHYSICS.heights.soon,
        ];
        if stops {
            self.stop = f64::INFINITY;
            if dice.roll() < self.settings.stops {
                self.turn_off(dice);
            } else {
                self.stop = dice.span(self.settings.on);
            }
        } else if starts && dice.roll() < self.settings.starts {
            self.turn_on(dice);
        } else if starts {
            self.start = dice.span(self.settings.off);
        }
    }
}
