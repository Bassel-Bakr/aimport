//! Bots that fly up and down by rules in a file (docs/logic.md, docs/app.md).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::glide::frame;
use crate::SIMULATION;
use geometry::space::Point;
use logic::{Memory, Program, Rule};
use physics::heights::dice::Dice;
use physics::obstacles::Obstacles;
use serde::Deserialize;

/// The rules by which bots of a game fly, and the names in them that the simulation uses.
#[derive(Debug, Deserialize)]
#[serde(try_from = "Program")]
pub struct Flying {
    /// All rules.
    program: Program,
    /// What a new bot does.
    begin: Rule,
    /// What a bot does in each frame.
    each_frame: Rule,
    /// What a bot does that an event sends up or down.
    send: Rule,
    /// Where the length of a frame is.
    frame: usize,
    /// Where the height of the middle of the bot is.
    height: usize,
    /// Where the heights of the floor and of the ceiling are.
    surfaces: [usize; 2],
    /// Where it says how far below and above its middle the bot looks for them.
    marks: [usize; 2],
    /// Where the factor for its speed is.
    lift: usize,
    /// Where the way is on which an event sends it.
    asked: usize,
    /// Where its next height is.
    place: usize,
    /// Where its direction is: above 0 for up, below for down, and 0 for a rest.
    direction: usize,
    /// Where the part of its whole speed is that its flight takes.
    drain: usize,
    /// How the rules tell that it has another direction.
    turned: usize,
}

impl TryFrom<Program> for Flying {
    type Error = String;

    fn try_from(program: Program) -> Result<Self, String> {
        Ok(Self {
            begin: program.rule("begin")?,
            each_frame: program.rule("frame")?,
            send: program.rule("send")?,
            frame: program.place("frame")?,
            height: program.place("height")?,
            surfaces: [
                program.place("floor.height")?,
                program.place("ceiling.height")?,
            ],
            marks: [program.place("down.mark")?, program.place("up.mark")?],
            lift: program.place("lift")?,
            asked: program.place("asked")?,
            place: program.place("place")?,
            direction: program.place("direction")?,
            drain: program.place("drain")?,
            turned: program.tell("turned")?,
            program,
        })
    }
}

impl Flying {
    /// Returns the wings of a bot with these settings, each with its name in the rules. A name that they do not have is a
    /// mistake in their file.
    pub fn wings(&'static self, settings: &[(&str, f64)]) -> Wings {
        let mut memory = self.program.memory();
        for (name, value) in settings {
            let place = self.program.place(name);
            memory.set(place.unwrap_or_else(|error| panic!("{error}")), *value);
        }
        memory.set(self.frame, frame());
        Wings {
            flying: self,
            memory,
            looked: None,
        }
    }
}

/// How a bot flies up and down.
#[derive(Debug, Clone)]
pub struct Wings {
    /// The rules for that.
    flying: &'static Flying,
    /// What these know about it.
    memory: Memory,
    /// Where it was when it looked for the floor and the ceiling.
    looked: Option<[f64; 2]>,
}

/// What a bot did in a frame of the game.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flown {
    /// The height of its middle.
    pub height: f64,
    /// Whether it has another direction now.
    pub has_turned: bool,
}

impl Wings {
    /// Begins to fly.
    pub fn begin(&mut self, now: f64, dice: &mut Dice) {
        self.run(self.flying.begin, now, dice);
    }

    /// Looks for the floor and the ceiling around the middle of the bot, if it has moved far enough. One that is around the
    /// place from which it looks is just there, and moves with that place, so the bot looks again each time.
    pub fn look(&mut self, obstacles: &Obstacles, middle: Point) {
        let Flying {
            surfaces, marks, ..
        } = self.flying;
        let [down, up] = marks.map(|place| self.memory.get(place));
        let starts = [middle.z - down, middle.z + up];
        let [floor, ceiling] = surfaces.map(|place| self.memory.get(place));
        let is_between = floor < starts[0] && starts[1] < ceiling;
        let is_near = self
            .looked
            .is_some_and(|[x, y]| (middle.x - x).hypot(middle.y - y) < SIMULATION.zones.pace);
        if is_near && is_between {
            return;
        }
        self.looked = Some([middle.x, middle.y]);
        for ((place, start), way) in surfaces.iter().zip(starts).zip([-1.0, 1.0]) {
            let start = Point::new(middle.x, middle.y, start);
            let far = if obstacles.contains(start) {
                self.looked = None;
                0.0
            } else {
                let far = obstacles.way(start, Point::new(0.0, 0.0, way));
                far.unwrap_or(SIMULATION.zones.endless)
            };
            self.memory.set(*place, start.z + way * far);
        }
    }

    /// Flies for a frame of the game that ends at a moment, with a factor for the speed.
    pub fn step(&mut self, height: f64, lift: f64, now: f64, dice: &mut Dice) -> Flown {
        let flying = self.flying;
        self.memory.set(flying.height, height);
        self.memory.set(flying.place, height);
        self.memory.set(flying.lift, lift);
        self.run(flying.each_frame, now, dice);
        Flown {
            height: self.memory.get(flying.place),
            has_turned: self.memory.has_told(flying.turned),
        }
    }

    /// Takes a way up or down that an event gives the bot. Tells whether that is another direction.
    pub fn send(&mut self, way: f64, now: f64, dice: &mut Dice) -> bool {
        self.memory.set(self.flying.asked, way);
        self.run(self.flying.send, now, dice);
        self.memory.has_told(self.flying.turned)
    }

    /// Returns the direction that the bot chose: above 0 for up, below for down, and 0 for a rest.
    pub fn direction(&self) -> f64 {
        self.memory.get(self.flying.direction)
    }

    /// Returns which part of a whole speed the flight leaves for the way to the sides, ahead and back.
    pub fn level(&self, whole: f64) -> f64 {
        level(whole, self.memory.get(self.flying.drain))
    }

    /// Runs a rule.
    fn run(&mut self, rule: Rule, now: f64, dice: &mut Dice) {
        let program = &self.flying.program;
        program.run(rule, &mut self.memory, now, &mut || dice.roll());
    }
}

/// Returns how fast a bot is on the level if its whole speed is limited and it flies up or down this fast.
pub fn level(whole: f64, flown: f64) -> f64 {
    if flown == 0.0 {
        return whole;
    }
    (whole * whole - flown * flown).max(0.0).sqrt()
}

#[cfg(test)]
mod tests;
