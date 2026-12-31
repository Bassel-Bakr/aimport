//! Bots that leap and blink by rules in a file (docs/logic.md, docs/app.md).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::legs::rules;
use super::marks::{Ends, Marks};
use crate::SIMULATION;
use geometry::maths::Maths;
use geometry::space::Point;
use logic::{Memory, Program, Rule};
use physics::heights::dice::Dice;
use physics::obstacles::{Capsule, Obstacles};
use serde::Deserialize;

/// The rules by which bots of a game leap and blink, and the names in them that the simulation uses.
#[derive(Debug, Deserialize)]
#[serde(try_from = "Program")]
pub struct Bursting {
    /// All rules.
    program: Program,
    /// What a bot does at each moment that matters here.
    moments: [Rule; 3],
    /// What its timers do.
    timers: [Rule; 2],
    /// What it does some time after something else, before the timers of a frame run.
    delays: [Rule; 3],
    /// Whether a blink leads up or down.
    turn: Rule,
    /// How a blink begins whose end is known.
    blink: Rule,
    /// Where it says from where the bot looks down and up, and how far.
    looks: Ends,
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
    /// Where it says whether a blink moves the bot, and how long it has done that.
    moves: [usize; 2],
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
            ],
            timers: rules(&program, ["blink_timer", "leap_timer"])?,
            delays: rules(&program, ["blink_begins", "leap_begins", "leap_goes"])?,
            turn: program.rule("turn")?,
            blink: program.rule("blink")?,
            looks: Ends::of(&program)?,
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
            moves: [place("blink.is_moving")?, place("blink.gone")?],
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
        memory.set(self.frame, SIMULATION.play.beat);
        memory.keep_time(SIMULATION.play.beat);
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
    /// The delay with a number is over.
    Delay(usize),
    /// The timer with a number is over.
    Timer(usize),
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
    pub fn turned(&self, Point { x, y, z }: Point) -> Point {
        let (sine, cosine) = self.tilt.to_radians().sine_cosine();
        Point::new(x, y * cosine - z * sine, y * sine + z * cosine) * self.way
            + Point::new(0.0, 0.0, self.lift)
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
        let [spawn, frame, hit] = bursting.moments;
        let rule = match moment {
            Moment::Spawn => spawn,
            Moment::Frame => frame,
            Moment::Hit => hit,
            Moment::Delay(number) => bursting.delays[number],
            Moment::Timer(number) => bursting.timers[number],
        };
        if matches!(moment, Moment::Timer(_)) {
            self.memory.end(rule);
        }
        if moment == Moment::Frame {
            self.go_on();
        }
        self.run(rule, now, dice);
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

    /// Adds a frame to the time of a blink that moves it, in numbers of 32 bits (`MoveComponentTo` 85257 in `AB_M_BOT`, 0x142a1cbd2 to 0x142a1cbee).
    fn go_on(&mut self) {
        let [moves, gone] = self.bursting.moves;
        if self.memory.get(moves) != 0.0 {
            let time = self.memory.get(gone) + self.memory.get(self.bursting.frame);
            self.memory.set(gone, time);
        }
    }

    /// Tells which of its delays wait.
    pub(super) fn delayed(&self) -> [bool; 3] {
        self.memory.delayed(&self.bursting.delays)
    }

    /// Lets it play in a game with frames of some seconds.
    pub fn keep_time(&mut self, beat: f64) {
        self.memory.set(self.bursting.frame, beat);
        self.memory.keep_time(beat);
    }

    /// Returns what its rules remember, which knows the clock of its timers.
    pub(super) fn memory(&mut self) -> &mut Memory {
        &mut self.memory
    }

    /// Lets a frame pass for its delays, and tells which of them are over. Those that begin while it looks around already lose the frame in which it does so.
    pub fn count_down(&mut self, frame: f64) -> [bool; 3] {
        self.memory.count_down(&self.bursting.delays, frame)
    }

    /// Forgets some of its delays, as if they had never begun.
    pub(super) fn halt(&mut self, which: [bool; 3]) {
        self.memory.halt(&self.bursting.delays, which);
    }

    /// Ends what a death ends: all of its delays and timers, and the way of a blink (`Disable Bot` 636 in `AB_M_BOT`).
    pub(super) fn die(&mut self) {
        self.memory.halt(&self.bursting.delays, [true; 3]);
        for rule in self.bursting.timers {
            self.memory.give_up(rule);
        }
        let [moves, _] = self.bursting.moves;
        self.memory.set(moves, 0.0);
    }

    /// Returns what the next life takes over from a dead bot at an age, if that goes on blinking or leaping.
    pub(super) fn left(&self, age: f64) -> Option<Self> {
        let runs = self.ends().iter().any(|end| end.is_finite()) || self.delayed().contains(&true);
        runs.then(|| {
            let mut left = self.clone();
            left.memory.pass(age);
            left
        })
    }

    /// Goes on with the timers and the delay of a leap that have begun since the last death. Its own first blink and leap begin these anew.
    pub(super) fn go_on_from(&mut self, last: &Self) {
        let [blink, leap] = self.bursting.timers;
        let [_, _, goes] = self.bursting.delays;
        for rule in [blink, leap, goes] {
            let [end] = last.memory.ends(&[rule]);
            if end.is_finite() {
                self.memory.take(&last.memory, self.bursting.frame, rule);
            }
        }
    }

    /// Returns when its timers end.
    pub fn ends(&self) -> [f64; 2] {
        self.memory.ends(&self.bursting.timers)
    }

    /// Tells its rules how large the body is now.
    pub fn measure(&mut self, marks: &Marks) {
        self.bursting.looks.measure(&mut self.memory, marks);
    }

    /// Returns how far up a blink leads that wants to lead so far up from a place, where its target is, with the direction up of its body. The body of the player can be a floor or a ceiling too
    /// (`CheckWallDistance`, 76240 in `AB_M_BOT`).
    pub fn turn(
        &mut self,
        height: f64,
        (middle, up): (Point, Point),
        (obstacles, guest): (&Obstacles, Option<Capsule>),
        dice: &mut Dice,
    ) -> f64 {
        let bursting = self.bursting;
        let marks = self.values(bursting.marks);
        for ((place, mark), way) in bursting.surfaces.iter().zip(marks).zip([-1.0, 1.0]) {
            let start = middle + up * (way * mark);
            let far = if obstacles.contains(start) {
                0.0
            } else {
                let far = obstacles
                    .way(start, up * way)
                    .unwrap_or(SIMULATION.zones.endless);
                guest
                    .and_then(|guest| guest.way(start, up * way))
                    .map_or(far, |guest| guest.min(far))
            };
            self.memory.set(*place, far);
        }
        let [before, after] = bursting.up;
        self.memory.set(before, height);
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
        let [_, gone] = bursting.moves;
        begins.then(|| {
            self.memory.set(gone, 0.0);
            self.memory.get(bursting.reach)
        })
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
