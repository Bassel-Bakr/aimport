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
    /// What a bot does in each frame.
    each_frame: Rule,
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
            has_begun: false,
        }
    }
}

/// From where a bot looks, and which way is ahead of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stand {
    /// The middle of the part of its body that looks.
    pub middle: Point,
    /// The directions ahead and to the right.
    pub front: [[f64; 2]; 2],
    /// How far its body is from the player.
    pub player: f64,
}

/// How a bot walks.
#[derive(Debug, Clone)]
pub struct Legs {
    /// The rules for that.
    walking: &'static Walking,
    /// What these know about it.
    memory: Memory,
    /// From where it looked for walls.
    looked: Option<Stand>,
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

    /// Walks for a frame of the game that ends at a moment. A new bot takes its first directions instead.
    pub fn step(&mut self, stand: Stand, obstacles: &Obstacles, now: f64, dice: &mut Dice) {
        self.look(stand, obstacles);
        if self.has_begun {
            self.run(self.walking.each_frame, now, dice);
        } else {
            self.has_begun = true;
            self.run(self.walking.begin, now, dice);
        }
    }

    /// Turns around because an event wants that.
    pub fn switch(&mut self, axis: Axis, now: f64, dice: &mut Dice) {
        self.run(self.walking.switches[axis as usize], now, dice);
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

    /// Looks for walls if it stands or looks in another way than before.
    fn look(&mut self, stand: Stand, obstacles: &Obstacles) {
        let is_known = self.looked == Some(stand);
        let is = |place: usize| self.memory.get(place) != 0.0;
        if is_known || is(self.walking.is_blind) {
            return;
        }
        let count = if is(self.walking.keeps_distance) {
            2
        } else {
            4
        };
        self.looked = Some(stand);
        self.memory.set(self.walking.player, stand.player);
        let [front, right] = stand.front;
        let opposite = |way: [f64; 2]| way.map(|part| -part);
        let directions = [opposite(right), right, front, opposite(front)];
        let mark = self.memory.get(self.walking.mark);
        for (place, [x, y]) in self.walking.ways.into_iter().zip(directions).take(count) {
            let way = Point::new(x, y, 0.0);
            let start = stand.middle + way * mark;
            let far = if obstacles.contains(start) {
                0.0
            } else {
                let far = obstacles.way(start, way);
                far.unwrap_or(SIMULATION.zones.endless)
            };
            self.memory.set(place, far);
        }
    }

    /// Runs a rule.
    fn run(&mut self, rule: Rule, now: f64, dice: &mut Dice) {
        let program = &self.walking.program;
        program.run(rule, &mut self.memory, now, &mut || dice.roll());
    }
}
