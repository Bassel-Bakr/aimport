//! Bots that leap and blink by rules in a file (docs/logic.md, docs/app.md).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::glide::frame;
use crate::SIMULATION;
use geometry::space::Point;
use logic::{Memory, Program, Rule};
use physics::heights::dice::Dice;
use physics::obstacles::Obstacles;
use serde::Deserialize;

/// The rules by which bots of a game leap and blink, and the names in them that the simulation uses.
#[derive(Debug, Deserialize)]
#[serde(try_from = "Program")]
pub struct Bursting {
    /// All rules.
    program: Program,
    /// What a bot does at each moment that matters here.
    moments: [Rule; 4],
    /// Whether a blink leads up or down.
    turn: Rule,
    /// How a blink begins whose end is known.
    blink: Rule,
    /// Where the length of a frame is.
    frame: usize,
    /// Where the directions are in which it goes: to the right or left, and ahead or back.
    ways: [usize; 2],
    /// Where it says whether a wall is close: to the left, to the right, ahead and back.
    close: [usize; 4],
    /// Where the distances of the lowest and the highest part of its target from its middle are.
    marks: [usize; 2],
    /// Where it says how far the floor and the ceiling are from these.
    surfaces: [usize; 2],
    /// Where the speed of a leap is: to the right, ahead and up.
    speed: [usize; 3],
    /// Where a blink wants to lead: to the right and ahead, how much it is turned, how far, and how much higher it ends.
    aim: [usize; 5],
    /// Where it says how far up the way of a blink leads, before and after the look for a floor and a ceiling.
    up: [usize; 2],
    /// Where it says which part of that way is free, and how long all of it is.
    trace: [usize; 2],
    /// Where it says how far the blink leads.
    reach: usize,
    /// Where it says which part of its way is behind it.
    part: usize,
    /// Where the direction of the last blink is: to the right and ahead.
    steer: [usize; 2],
    /// How the rules tell what the bot does: that it jumps, leaps, looks for the end of a blink, begins it, moves by it,
    /// arrives, and goes on in its direction.
    tells: [usize; 7],
}

impl TryFrom<Program> for Bursting {
    type Error = String;

    fn try_from(program: Program) -> Result<Self, String> {
        let place = |name: &str| program.place(name);
        Ok(Self {
            moments: [
                program.rule("begin")?,
                program.rule("frame")?,
                program.rule("hit")?,
                program.rule("timers")?,
            ],
            turn: program.rule("turn")?,
            blink: program.rule("blink")?,
            frame: place("frame")?,
            ways: [place("sides")?, place("ends")?],
            close: [
                place("left.is_close")?,
                place("right.is_close")?,
                place("ahead.is_close")?,
                place("back.is_close")?,
            ],
            marks: [place("down.mark")?, place("up.mark")?],
            surfaces: [place("floor.way")?, place("ceiling.way")?],
            speed: [
                place("speed.right")?,
                place("speed.ahead")?,
                place("speed.up")?,
            ],
            aim: [
                place("aim.right")?,
                place("aim.ahead")?,
                place("aim.tilt")?,
                place("aim.way")?,
                place("aim.lift")?,
            ],
            up: [place("aim.up")?, place("blink.up")?],
            trace: [place("trace.part")?, place("trace.way")?],
            reach: place("blink.reach")?,
            part: place("blink.part")?,
            steer: [place("steer.sides")?, place("steer.ends")?],
            tells: [
                program.tell("jump")?,
                program.tell("leap")?,
                program.tell("aim")?,
                program.tell("blink")?,
                program.tell("move")?,
                program.tell("arrive")?,
                program.tell("steer")?,
            ],
            program,
        })
    }
}

impl Bursting {
    /// Returns the bursts of a bot with these settings, each with its name in the rules, and with a speed for the jump before
    /// each leap. A name that the rules do not have is a mistake in their file.
    pub fn bursts(&'static self, settings: &[(&str, f64)], jump: f64) -> Bursts {
        let mut memory = self.program.memory();
        for (name, value) in settings {
            let place = self.program.place(name);
            memory.set(place.unwrap_or_else(|error| panic!("{error}")), *value);
        }
        memory.set(self.frame, frame());
        Bursts {
            bursting: self,
            memory,
            jump,
        }
    }
}

/// A moment at which a bot may begin to leap or to blink.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moment {
    /// It appears.
    Spawn,
    /// A frame of the game ends, and it has not turned away from walls yet.
    Frame,
    /// Something hits it.
    Hit,
    /// The timers of a frame run, after it turned away from walls.
    Timers,
}

/// What a bot knows about its way and about walls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sense {
    /// Where it goes: to the right, or to the left below 0, and ahead, or back below 0.
    pub ways: [f64; 2],
    /// Whether a wall is close to the left, to the right, ahead and back.
    pub close: [bool; 4],
}

/// How a bot leaps and blinks.
#[derive(Debug, Clone)]
pub struct Bursts {
    /// The rules for that.
    bursting: &'static Bursting,
    /// What these know about it.
    memory: Memory,
    /// Its speed up when it jumps before a leap.
    pub jump: f64,
}

/// What a bot does now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Burst {
    /// Whether it jumps.
    pub jumps: bool,
    /// The speed that it gets instead of its own, if it leaps: to the right, ahead and up.
    pub leap: Option<[f64; 3]>,
    /// Where it wants to blink, if it does.
    pub aim: Option<Aim>,
    /// Which part of its blink is behind it, if it is on its way.
    pub part: Option<f64>,
    /// Whether its blink ends.
    pub arrives: bool,
    /// The direction in which it goes on after that, if it takes the one of the blink: to the right and ahead.
    pub steer: Option<[f64; 2]>,
}

/// Where a bot wants to blink.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aim {
    /// The direction to the right and ahead.
    pub level: [f64; 2],
    /// How much that is turned around the first axis of the map, in degrees.
    pub tilt: f64,
    /// How far it leads.
    pub way: f64,
    /// How much higher it ends.
    pub lift: f64,
}

impl Aim {
    /// Returns the way of the blink, with its direction on the map.
    pub fn turned(&self, [x, y]: [f64; 2]) -> Point {
        let (sine, cosine) = self.tilt.to_radians().sin_cos();
        Point::new(x, y * cosine, y * sine) * self.way + Point::new(0.0, 0.0, self.lift)
    }
}

impl Bursts {
    /// Does what it is time for at a moment.
    pub fn step(&mut self, moment: Moment, sense: Sense, now: f64, dice: &mut Dice) -> Burst {
        let bursting = self.bursting;
        for (place, way) in bursting.ways.iter().zip(sense.ways) {
            self.memory.set(*place, way);
        }
        for (place, is_close) in bursting.close.iter().zip(sense.close) {
            self.memory.set(*place, f64::from(u8::from(is_close)));
        }
        self.run(bursting.moments[moment as usize], now, dice);
        let [jump, leap, aim, _, moves, arrive, steer] = bursting.tells;
        let has = |tell: usize| self.memory.has_told(tell);
        Burst {
            jumps: has(jump),
            leap: has(leap).then(|| self.values(bursting.speed)),
            aim: has(aim).then(|| {
                let [right, ahead, tilt, way, lift] = self.values(bursting.aim);
                Aim {
                    level: [right, ahead],
                    tilt,
                    way,
                    lift,
                }
            }),
            part: has(moves).then(|| self.memory.get(bursting.part)),
            arrives: has(arrive),
            steer: has(steer).then(|| self.values(bursting.steer)),
        }
    }

    /// Returns how far up a blink leads that wants to lead so far up from a place, where its target is.
    pub fn turn(&mut self, up: f64, middle: Point, obstacles: &Obstacles, dice: &mut Dice) -> f64 {
        let bursting = self.bursting;
        let marks = self.values(bursting.marks);
        for ((place, mark), way) in bursting.surfaces.iter().zip(marks).zip([-1.0, 1.0]) {
            let start = middle + Point::new(0.0, 0.0, way * mark);
            let far = if obstacles.contains(start) {
                0.0
            } else {
                let far = obstacles.way(start, Point::new(0.0, 0.0, way));
                far.unwrap_or(SIMULATION.zones.endless)
            };
            self.memory.set(*place, far);
        }
        let [before, after] = bursting.up;
        self.memory.set(before, up);
        self.run(bursting.turn, 0.0, dice);
        self.memory.get(after)
    }

    /// Begins a blink on a way of which only a part is free. Returns how far it leads, unless another one is still on its way.
    pub fn blink(&mut self, part: f64, way: f64, now: f64, dice: &mut Dice) -> Option<f64> {
        let bursting = self.bursting;
        for (place, value) in bursting.trace.iter().zip([part, way]) {
            self.memory.set(*place, value);
        }
        self.run(bursting.blink, now, dice);
        let [_, _, _, begins, ..] = bursting.tells;
        let begins = self.memory.has_told(begins);
        begins.then(|| self.memory.get(bursting.reach))
    }

    /// Returns what is at some places.
    fn values<const COUNT: usize>(&self, places: [usize; COUNT]) -> [f64; COUNT] {
        places.map(|place| self.memory.get(place))
    }

    /// Runs a rule at a moment.
    fn run(&mut self, rule: Rule, now: f64, dice: &mut Dice) {
        let program = &self.bursting.program;
        program.run(rule, &mut self.memory, now, &mut || dice.roll());
    }
}

#[cfg(test)]
mod tests;
