//! The looping timers after which a bot tries to stop, to crouch and to jump several times in the air, by rules in a file (docs/logic.md,
//! docs/app.md).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::legs::rules;
use crate::SIMULATION;
use logic::{Memory, Program, Rule};
use physics::heights::dice::Dice;
use serde::Deserialize;

/// The names of the settings that a pattern has, in the order of [`Trying::profile`].
const PROFILE: [&str; 15] = [
    "stops",
    "stop.timer",
    "stop.chance",
    "stop.time.min",
    "stop.time.max",
    "crouches",
    "crouch.timer",
    "crouch.chance",
    "crouch.time.min",
    "crouch.time.max",
    "jumps",
    "jumps.timer",
    "jumps.chance",
    "jumps.count.min",
    "jumps.count.max",
];

/// The names of those settings that only a movement profile has, without those that begin a timer. They stay in a bot that has none.
const MOVEMENT: [&str; 8] = [
    "stop.timer",
    "stop.chance",
    "stop.time.min",
    "stop.time.max",
    "crouch.timer",
    "crouch.chance",
    "crouch.time.min",
    "crouch.time.max",
];

/// What a bot does when one of its timers ends.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tried {
    /// Whether it stops.
    pub stops: bool,
    /// Whether it moves again after that.
    pub moves: bool,
    /// Whether it jumps, wherever it is.
    pub jumps: bool,
    /// Whether it goes down to crouch or up again from now on.
    pub bends: bool,
}

/// The rules for these timers, and the names in them that the simulation uses.
#[derive(Debug, Deserialize)]
#[serde(try_from = "Program")]
pub struct Trying {
    /// All rules.
    program: Program,
    /// What a bot does that takes a pattern.
    begin: Rule,
    /// What a bot does in each frame while it is dead.
    turn: Rule,
    /// What it does some time after something else, before the timers of a frame run.
    delays: [Rule; 3],
    /// What its timers do.
    timers: [Rule; 4],
    /// What it does after one of several jumps, once its events have answered to that (86238 to 86398 in `AB_M_BOT`).
    jumped: Rule,
    /// What ends with a life, and what begins anew with the next one.
    lives: [Rule; 2],
    /// Where the settings of its pattern are.
    profile: [usize; PROFILE.len()],
    /// Where those of them are that only a movement profile has.
    movement: [usize; MOVEMENT.len()],
    /// Where it says whether the bot tries to crouch with its pattern.
    crouches: usize,
    /// Where it says whether the bot has gone down in this life and not up again.
    is_low: usize,
    /// How the rules tell that the bot stops, moves again, jumps, and goes down or up.
    tells: [usize; 4],
}

impl TryFrom<Program> for Trying {
    type Error = String;

    fn try_from(program: Program) -> Result<Self, String> {
        let mut profile = [0; PROFILE.len()];
        for (setting, name) in profile.iter_mut().zip(PROFILE) {
            *setting = program.place(name)?;
        }
        let mut movement = [0; MOVEMENT.len()];
        for (setting, name) in movement.iter_mut().zip(MOVEMENT) {
            *setting = program.place(name)?;
        }
        Ok(Self {
            begin: program.rule("begin")?,
            turn: program.rule("turn")?,
            delays: rules(&program, ["move_again", "stand_up", "open_jumps"])?,
            timers: rules(
                &program,
                ["try_to_stop", "try_to_crouch", "try_to_jump", "jump_again"],
            )?,
            jumped: program.rule("jumped")?,
            lives: [program.rule("die")?, program.rule("appear")?],
            profile,
            movement,
            crouches: program.place("crouches")?,
            is_low: program.place("is_low")?,
            tells: [
                program.tell("stops")?,
                program.tell("moves")?,
                program.tell("jumps")?,
                program.tell("bends")?,
            ],
            program,
        })
    }
}

impl Trying {
    /// Returns the timers of a bot with these settings, each with its name in the rules. A name that they do not have is a mistake in
    /// their file.
    pub fn tries(&'static self, settings: &[(&str, f64)]) -> Tries {
        let mut memory = self.program.memory();
        for (name, value) in settings {
            let place = self.program.place(name);
            memory.set(place.unwrap_or_else(|error| panic!("{error}")), *value);
        }
        memory.keep_time(SIMULATION.play.beat);
        Tries {
            trying: self,
            memory,
        }
    }
}

/// The looping timers of a bot.
#[derive(Debug, Clone)]
pub struct Tries {
    /// The rules for them.
    trying: &'static Trying,
    /// What these know about it.
    memory: Memory,
}

impl Tries {
    /// Begins them with the settings of a pattern. Those that this pattern does not use go on as before.
    pub fn begin(&mut self, pattern: &Self, now: f64, dice: &mut Dice) {
        for place in &self.trying.profile {
            self.memory.set(*place, pattern.memory.get(*place));
        }
        self.run(self.trying.begin, now, dice);
    }

    /// Begins them for a bot without a movement of its own. What the movement of its last life has left goes on with the settings of that (`InitLMP` 3059 and
    /// `LoadMovementProfile` 6276 in `AB_M_BOT`).
    pub fn begin_still(&mut self, pattern: &Self, now: f64, dice: &mut Dice) {
        let places = self.trying.movement;
        let kept = places.map(|place| self.memory.get(place));
        self.begin(pattern, now, dice);
        for (place, value) in places.into_iter().zip(kept) {
            self.memory.set(place, value);
        }
    }

    /// Does what it is time for while it is dead.
    pub fn step(&mut self, now: f64, dice: &mut Dice) -> Tried {
        self.run(self.trying.turn, now, dice);
        self.tried()
    }

    /// Tells which of its delays wait.
    pub(super) fn delayed(&self) -> [bool; 3] {
        self.memory.delayed(&self.trying.delays)
    }

    /// Lets a frame pass for its delays, and tells which of them are over. Those that begin while it looks around already lose the frame in which it does so.
    pub(super) fn count_down(&mut self, frame: f64) -> [bool; 3] {
        self.memory.count_down(&self.trying.delays, frame)
    }

    /// Forgets some of its delays, as if they had never begun.
    pub(super) fn halt(&mut self, which: [bool; 3]) {
        self.memory.halt(&self.trying.delays, which);
    }

    /// Does what it has waited for with a delay.
    pub(super) fn go_on(&mut self, number: usize, now: f64, dice: &mut Dice) -> Tried {
        self.run(self.trying.delays[number], now, dice);
        self.tried()
    }

    /// Returns when its timers end.
    pub(super) fn ends(&self) -> [f64; 4] {
        self.memory.ends(&self.trying.timers)
    }

    /// Does what a timer wants that is over.
    pub(super) fn end_timer(&mut self, number: usize, now: f64, dice: &mut Dice) -> Tried {
        self.memory.end(self.trying.timers[number]);
        self.run(self.trying.timers[number], now, dice);
        self.tried()
    }

    /// Returns what the last rule wants.
    fn tried(&self) -> Tried {
        let [stops, moves, jumps, bends] = self.trying.tells.map(|tell| self.memory.has_told(tell));
        Tried {
            stops,
            moves,
            jumps,
            bends,
        }
    }

    /// Counts one of several jumps after all that has come of it.
    pub fn count(&mut self, now: f64, dice: &mut Dice) {
        self.run(self.trying.jumped, now, dice);
    }

    /// Ends what a death ends (`Disable Bot` 636 in `AB_M_BOT`).
    pub fn die(&mut self, now: f64, dice: &mut Dice) {
        self.run(self.trying.lives[0], now, dice);
    }

    /// Returns when it is time for something next.
    pub fn next(&self) -> f64 {
        self.memory.next()
    }

    /// Begins a new life after a time, of which no frame has counted a part, and in which the timers go on that have begun since its death
    /// (`Reset Bot Variables` in `AB_M_BOT`).
    pub fn appear(&mut self, [time, uncounted]: [f64; 2], dice: &mut Dice) {
        self.run(self.trying.lives[1], time, dice);
        self.memory.pass(time, uncounted);
    }

    /// Returns what its rules remember, which knows the clock of its timers.
    pub(super) fn memory(&mut self) -> &mut Memory {
        &mut self.memory
    }

    /// Tells whether the bot tries to crouch with its pattern.
    pub fn crouches(&self) -> bool {
        self.memory.get(self.trying.crouches) != 0.0
    }

    /// Tells whether the bot has gone down in this life and not up again.
    pub fn is_low(&self) -> bool {
        self.memory.get(self.trying.is_low) != 0.0
    }

    /// Runs a rule.
    fn run(&mut self, rule: Rule, now: f64, dice: &mut Dice) {
        let program = &self.trying.program;
        program.run(rule, &mut self.memory, now, &mut || dice.roll());
    }
}
