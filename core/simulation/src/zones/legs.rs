//! Bots that walk to the sides, ahead and back by rules in a file (docs/logic.md, docs/app.md).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::acts::Axis;
use super::glide::frame;
use crate::SIMULATION;
use contracts::scenario::profiles::Half;
use geometry::space::Point;
use logic::{Memory, Program, Rule};
use physics::heights::dice::Dice;
use physics::obstacles::Obstacles;
use serde::Deserialize;

/// The rules by which bots of a game walk, and the names in them that the simulation uses.
#[derive(Debug, Deserialize)]
#[serde(try_from = "Program")]
pub struct Walking {
    /// All rules.
    program: Program,
    /// What a new bot does.
    begin: Rule,
    /// What a bot does that takes another movement profile.
    change: Rule,
    /// What a bot does first in each frame, which is to look around.
    each_frame: Rule,
    /// What a bot does then, once a blink has moved it.
    turn: Rule,
    /// What a bot does that an event turns around between the two sides, and between ahead and back.
    switches: [Rule; 2],
    /// Where the length of a frame is.
    frame: usize,
    /// Where it says that the bot does not look for anything.
    is_blind: usize,
    /// Where it says that the bot keeps its distance from the player, and does not look for walls ahead and back.
    keeps_distance: usize,
    /// Where it says how far from its middle the bot begins to look.
    mark: usize,
    /// Where the way to the player is.
    player: usize,
    /// Where the ways to walls are: to the left, to the right, ahead and back.
    ways: [usize; 4],
    /// How it takes the direction of a blink.
    steer: Rule,
    /// Where that direction is: to the right and ahead.
    steered: [usize; 2],
    /// Where it says whether walls are close: to the left, to the right, ahead and back.
    close: [usize; 4],
    /// Where its next directions are: to the sides, which is less than 0 for left, and to the ends, which is less than 0 for
    /// back.
    directions: [usize; 2],
    /// Where the settings of a movement profile are.
    profile: [usize; PROFILE.len()],
}

impl TryFrom<Program> for Walking {
    type Error = String;

    fn try_from(program: Program) -> Result<Self, String> {
        let place = |name: &str| program.place(name);
        let mut profile = [0; PROFILE.len()];
        for (setting, name) in profile.iter_mut().zip(PROFILE) {
            *setting = place(name)?;
        }
        Ok(Self {
            begin: program.rule("begin")?,
            change: program.rule("change")?,
            each_frame: program.rule("frame")?,
            turn: program.rule("turn")?,
            switches: [program.rule("switch_sides")?, program.rule("switch_ends")?],
            frame: place("frame")?,
            is_blind: place("is_blind")?,
            keeps_distance: place("keeps_distance")?,
            mark: place("mark")?,
            player: place("player.way")?,
            ways: [
                place("left.way")?,
                place("right.way")?,
                place("ahead.way")?,
                place("back.way")?,
            ],
            steer: program.rule("steer")?,
            steered: [place("steer.sides")?, place("steer.ends")?],
            close: [
                place("left.is_close")?,
                place("right.is_close")?,
                place("ahead.is_close")?,
                place("back.is_close")?,
            ],
            directions: [place("sides")?, place("ends")?],
            profile,
            program,
        })
    }
}

/// The names of the settings that a movement profile has.
pub const PROFILE: [&str; 21] = [
    "alternates",
    "sides.is_forced",
    "sides.pause.chance",
    "sides.pause.min",
    "sides.pause.max",
    "ends.is_forced",
    "ends.pause.chance",
    "ends.pause.min",
    "ends.pause.max",
    "left.weight",
    "left.time.min",
    "left.time.max",
    "right.weight",
    "right.time.min",
    "right.time.max",
    "ahead.weight",
    "ahead.time.min",
    "ahead.time.max",
    "back.weight",
    "back.time.min",
    "back.time.max",
];

impl Walking {
    /// Returns the value that a name in the rules has at first. A name that they do not have is a mistake in their file.
    pub fn value(&self, name: &str) -> f64 {
        let place = self.program.place(name);
        let place = place.unwrap_or_else(|error| panic!("{error}"));
        self.program.memory().get(place)
    }

    /// Returns the legs of a bot with these settings, each with its name in the rules. A name that they do not have is a
    /// mistake in their file.
    pub fn legs(&'static self, settings: &[(&str, f64)]) -> Legs {
        let mut memory = self.program.memory();
        for (name, value) in settings {
            let place = self.program.place(name);
            memory.set(place.unwrap_or_else(|error| panic!("{error}")), *value);
        }
        memory.set(self.frame, frame());
        Legs {
            walking: self,
            memory,
            looked: None,
            seen: [SIMULATION.zones.endless; 4],
            has_begun: false,
        }
    }
}

/// From where a bot looks, and which way is ahead of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stand {
    /// The middle of the part of its body that looks, when its body was last moved.
    pub middle: Point,
    /// How far away from there it is now.
    pub moved: [f64; 2],
    /// The directions ahead and to the right.
    pub front: [[f64; 2]; 2],
    /// How far its body is from the player now.
    pub player: f64,
}

/// How a bot walks.
#[derive(Debug, Clone)]
pub struct Legs {
    /// The rules for that.
    walking: &'static Walking,
    /// What these know about it.
    memory: Memory,
    /// From where and in which directions it looked for walls.
    looked: Option<(Point, [[f64; 2]; 2])>,
    /// How far the walls are from there: to the left, to the right, ahead and back.
    seen: [f64; 4],
    /// Whether it has taken its first directions.
    has_begun: bool,
}

impl Legs {
    /// Takes the settings of another movement profile.
    pub fn change(&mut self, other: &Self, now: f64, dice: &mut Dice) {
        for place in &self.walking.profile {
            self.memory.set(*place, other.memory.get(*place));
        }
        self.run(self.walking.change, now, dice);
    }

    /// Looks around at the end of a frame of the game. A new bot takes its first directions instead.
    pub fn step(&mut self, stand: Stand, obstacles: &Obstacles, now: f64, dice: &mut Dice) {
        self.look(stand, obstacles);
        if self.has_begun {
            self.run(self.walking.each_frame, now, dice);
        } else {
            self.has_begun = true;
            self.run(self.walking.begin, now, dice);
        }
    }

    /// Turns away from what it saw, and takes the directions that it is time for.
    pub fn turn(&mut self, now: f64, dice: &mut Dice) {
        self.run(self.walking.turn, now, dice);
    }

    /// Turns around because an event wants that.
    pub fn switch(&mut self, axis: Axis, now: f64, dice: &mut Dice) {
        self.run(self.walking.switches[axis as usize], now, dice);
    }

    /// Takes the direction of a blink: to the right and ahead.
    pub fn steer(&mut self, ways: [f64; 2], now: f64, dice: &mut Dice) {
        for (place, way) in self.walking.steered.iter().zip(ways) {
            self.memory.set(*place, way);
        }
        self.run(self.walking.steer, now, dice);
    }

    /// Returns where it goes: to the left or back to the right, and ahead or back.
    pub fn halves(&self) -> [Option<Half>; 2] {
        let [sides, ends] = self.walking.directions.map(|place| self.memory.get(place));
        let half = |way: f64| {
            let half = if way > 0.0 { Half::There } else { Half::Back };
            (way != 0.0).then_some(half)
        };
        [half(-sides), half(ends)]
    }

    /// Tells whether a wall is close to the left, to the right, ahead and back.
    pub fn close(&self) -> [bool; 4] {
        self.walking
            .close
            .map(|place| self.memory.get(place) != 0.0)
    }

    /// Tells its rules how far the player and the walls are.
    fn look(&mut self, stand: Stand, obstacles: &Obstacles) {
        let is = |place: usize| self.memory.get(place) != 0.0;
        if is(self.walking.is_blind) {
            return;
        }
        let count = if is(self.walking.keeps_distance) {
            2
        } else {
            4
        };
        self.memory.set(self.walking.player, stand.player);
        let [front, right] = stand.front;
        let opposite = |way: [f64; 2]| way.map(|part| -part);
        let directions = [opposite(right), right, front, opposite(front)];
        let place = (stand.middle, stand.front);
        if self.looked != Some(place) {
            self.looked = Some(place);
            self.search(stand.middle, &directions[..count], obstacles);
        }
        let ways = self.walking.ways.into_iter().zip(self.seen);
        for ((place, seen), [x, y]) in ways.zip(directions).take(count) {
            let nearer = x * stand.moved[0] + y * stand.moved[1];
            self.memory.set(place, (seen - nearer).max(0.0));
        }
    }

    /// Looks for walls in some directions.
    fn search(&mut self, middle: Point, directions: &[[f64; 2]], obstacles: &Obstacles) {
        let mark = self.memory.get(self.walking.mark);
        for (seen, [x, y]) in self.seen.iter_mut().zip(directions) {
            let way = Point::new(*x, *y, 0.0);
            let start = middle + way * mark;
            *seen = if obstacles.contains(start) {
                0.0
            } else {
                let far = obstacles.way(start, way);
                far.unwrap_or(SIMULATION.zones.endless)
            };
        }
    }

    /// Runs a rule.
    fn run(&mut self, rule: Rule, now: f64, dice: &mut Dice) {
        let program = &self.walking.program;
        program.run(rule, &mut self.memory, now, &mut || dice.roll());
    }
}
