//! Rules that are ready to run, and what they remember.

use crate::expression::Expression;
use crate::script::{Script, find};
use serde::Deserialize;

/// The rules of a file.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(try_from = "Script")]
pub struct Program {
    /// How many seconds before its time a rule may run.
    pub(crate) early: f64,
    /// The names of all places in the memory.
    pub(crate) places: Vec<String>,
    /// The names of the rules.
    pub(crate) names: Vec<String>,
    /// The names of what the rules can tell.
    pub(crate) tells: Vec<String>,
    /// What the memory is at the start.
    pub(crate) start: Box<[f64]>,
    /// The steps of the rules.
    pub(crate) rules: Box<[Box<[Step]>]>,
}

/// One of the rules of a file.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rule(pub(crate) usize);

/// Something that a rule does.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Step {
    /// Changes a place of the memory.
    Set(usize, Expression),
    /// Runs another rule.
    Go(Rule),
    /// Runs one of two lists.
    If {
        /// Whether it is the first one.
        test: Expression,
        /// The first one.
        then: Box<[Self]>,
        /// The second one.
        otherwise: Box<[Self]>,
    },
    /// Runs a rule after a time.
    Wait(Rule, Expression),
    /// Lets a rule wait no more.
    Stop(Rule),
    /// Runs those rules whose time has come, the earliest first.
    Wake(Box<[Rule]>),
    /// Tells the program something.
    Tell(usize),
}

/// What the rules remember of one bot.
#[derive(Debug, Clone, PartialEq)]
pub struct Memory {
    /// The time, the inputs, the values and the state.
    pub(crate) places: Box<[f64]>,
    /// When each rule runs that waits. It never comes for the others.
    pub(crate) waits: Box<[f64]>,
    /// What the last run told, one bit for each.
    pub(crate) told: u64,
}

impl Program {
    /// Returns where something with a name is in a memory.
    pub fn place(&self, name: &str) -> Result<usize, String> {
        find(&self.places, name).ok_or_else(|| format!("\"{name}\" is missing"))
    }

    /// Returns the rule with a name.
    pub fn rule(&self, name: &str) -> Result<Rule, String> {
        let rule = find(&self.names, name).map(Rule);
        rule.ok_or_else(|| format!("the rule \"{name}\" is missing"))
    }

    /// Returns the number of something that the rules can tell.
    pub fn tell(&self, name: &str) -> Result<usize, String> {
        find(&self.tells, name).ok_or_else(|| format!("\"{name}\" is missing in \"tells\""))
    }

    /// Returns a new memory.
    pub fn memory(&self) -> Memory {
        Memory {
            places: self.start.clone(),
            waits: vec![f64::INFINITY; self.rules.len()].into(),
            told: 0,
        }
    }
}

impl Memory {
    /// Returns what is at a place.
    pub fn get(&self, place: usize) -> f64 {
        self.places[place]
    }

    /// Changes what is at a place.
    pub fn set(&mut self, place: usize, value: f64) {
        self.places[place] = value;
    }

    /// Tells whether the last run told something.
    pub fn has_told(&self, tell: usize) -> bool {
        self.told & (1 << tell) != 0
    }
}
