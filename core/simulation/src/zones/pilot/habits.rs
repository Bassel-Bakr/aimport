//! What the controller of a bot can do, and how it picks the next thing (0x141037730, 0x141037a80, 0x1410a63e0 and 0x141034bd0 in
//! KovaaKs, docs/porting-followup.md, C-107).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use crate::zones::pilot::track::Track;
use physics::heights::dice::weighed;
use std::sync::Arc;

/// Something that a bot does for a while: a movement profile of KovaaKs.
#[derive(Debug, Clone, Default)]
pub struct Habit {
    /// The number of its name, which all with the same name have, with no regard to case. Those of all bots that share a controller
    /// are counted together.
    pub mark: usize,
    /// Whether it has a name.
    pub is_named: bool,
    /// Its settings with their places in the rules.
    pub settings: Vec<(usize, f64)>,
    /// Seconds that it rests after it was used.
    pub rest: f64,
    /// Whether it answers the keys of the target.
    pub answers: bool,
    /// Whether it names a recording, even if there is none with that name.
    pub names_track: bool,
    /// Its recording, if there is one.
    pub track: Option<Arc<Track>>,
}

/// How a bot picks its next habit.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Order {
    /// One after the other. It takes the next one even if that rests.
    #[default]
    InTurn,
    /// By chance, but none twice before all others were used.
    ByChance,
    /// By chance, and also the same again, but none that rests.
    WithRepeats,
}

/// All that a bot can do.
#[derive(Debug, Clone, Default)]
pub struct Repertoire {
    /// Its habits in the order of their list.
    pub habits: Vec<Habit>,
    /// What it does before it has one of them.
    pub plain: Habit,
    /// Their weights. The list can be shorter or longer than that of the habits.
    pub weights: Vec<f64>,
    /// How it picks the next one.
    pub order: Order,
}

/// What comes after a habit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    /// The one with this number.
    Habit(usize),
    /// None, but the times of the last one begin anew.
    Same,
    /// None.
    Nothing,
}

/// What comes when a bot has to stop answering the keys of its target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Other {
    /// The habit with this number.
    Habit(usize),
    /// Any other one, because all that are left answer the keys.
    Any,
    /// None.
    Nothing,
}

/// The habits of a bot while it lives.
#[derive(Debug, Clone)]
pub struct Habits {
    /// All that the bot can do.
    all: Arc<Repertoire>,
    /// All that the controller has loaded. It loads nothing for a bot that does not dodge, and keeps what the bot before it could do.
    loaded: Arc<Repertoire>,
    /// The weights with which it begins again after it used all of them. A bot of a rotation has none.
    full: Vec<f64>,
    /// The weights of those that are left to draw.
    left: Vec<f64>,
    /// How long each name still rests. That goes on when the bot turns into another one.
    rests: Vec<f64>,
    /// Whether the recording of each one that is loaded has gone over to the keys.
    broken: Vec<bool>,
    /// The number of the last one in the list.
    at: Option<usize>,
    /// The one that it has now. It keeps that until it takes another one, also when it turns into another bot.
    now: Now,
}

/// The habit that a bot has now.
#[derive(Debug, Clone, Copy, Default)]
struct Now {
    /// Its number in the list, if it is from this one.
    index: Option<usize>,
    /// The number of its name.
    mark: usize,
    /// Seconds that it rests afterwards.
    rest: f64,
    /// Whether it names a recording.
    names_track: bool,
}

/// Something that was drawn from a list without some of its entries.
struct Drawn {
    /// Its number in what is left of the list.
    left: usize,
    /// Its number in the whole list.
    whole: usize,
}

impl Habits {
    /// Begins without any of them, for a bot of a rotation or one alone. The controller has some names in all.
    pub fn new(all: Arc<Repertoire>, names: usize, rotates: bool) -> Self {
        let (mut rests, mut broken) = (Vec::new(), Vec::new());
        rests.resize(names, 0.0);
        broken.resize(all.habits.len(), false);
        Self {
            full: if rotates {
                Vec::new()
            } else {
                all.weights.clone()
            },
            left: all.weights.clone(),
            rests,
            broken,
            at: None,
            now: Now::default(),
            loaded: all.clone(),
            all,
        }
    }

    /// Turns into a bot with other habits, which are only loaded if it dodges. The names go on to rest, and the last habit stays until it
    /// takes one of the new ones.
    pub fn turn_into(&mut self, all: Arc<Repertoire>, dodges: bool) {
        self.left.clone_from(&all.weights);
        if dodges {
            self.broken.clear();
            self.broken.resize(all.habits.len(), false);
            self.at = None;
            self.now.index = None;
            self.loaded = all.clone();
        }
        self.all = all;
    }

    /// Returns one of them, or what the bot does before it has one.
    pub fn get(&self, index: Option<usize>) -> &Habit {
        index.map_or(&self.all.plain, |index| &self.loaded.habits[index])
    }

    /// Returns the number of the last one in the list.
    pub fn at(&self) -> Option<usize> {
        self.at
    }

    /// Returns the number of the last one if the list of the bot is that long.
    pub fn again(&self) -> Option<usize> {
        self.at.filter(|at| *at < self.all.habits.len())
    }

    /// Tells whether the habit that it has now names a recording.
    pub fn names_track(&self) -> bool {
        self.now.names_track
    }

    /// Returns the recording of the habit that it has now, and whether that has gone over to the keys.
    pub fn track(&self) -> Option<(Arc<Track>, bool)> {
        let index = self.now.index?;
        let track = self.loaded.habits[index].track.clone()?;
        Some((track, self.broken[index]))
    }

    /// Lets the recording of the habit that it has now go over to the keys, for as long as the bot stays the same one.
    pub fn break_track(&mut self) {
        if let Some(index) = self.now.index {
            self.broken[index] = true;
        }
    }

    /// Lets time pass.
    pub fn pass(&mut self, time: f64) {
        for rest in &mut self.rests {
            *rest = (*rest - time).max(0.0);
        }
    }

    /// Lets the habit that it has now rest from here on, if it does that at all.
    pub fn rest(&mut self) {
        if self.now.rest > 0.0 {
            self.rests[self.now.mark] = self.now.rest;
        }
    }

    /// Tells whether one rests.
    fn is_resting(&self, index: usize) -> bool {
        self.rests[self.all.habits[index].mark] > 0.0
    }

    /// Draws one with a name by weights. With rests, those that rest are left out, unless all of them do.
    fn drawn(
        &self,
        rests: bool,
        weight: impl Fn(usize) -> f64,
        roll: &mut impl FnMut() -> f64,
    ) -> Option<Drawn> {
        let habits = &self.all.habits;
        let rests = rests && !(0..habits.len()).all(|index| self.is_resting(index));
        let left = || {
            let left = (0..habits.len()).filter(|index| !rests || !self.is_resting(*index));
            left.enumerate()
                .filter(|(_, whole)| *whole < self.left.len())
        };
        let named = || left().filter(|(_, whole)| habits[*whole].is_named);
        let sum: f64 = named().map(|(_, whole)| weight(whole)).sum();
        if sum == 0.0 {
            return None;
        }
        let drawn = weighed(named().map(|(_, whole)| weight(whole)), roll())?;
        named()
            .nth(drawn)
            .map(|(left, whole)| Drawn { left, whole })
    }

    /// Picks what comes next.
    pub fn next(&mut self, roll: &mut impl FnMut() -> f64) -> Next {
        let count = self.all.habits.len();
        if self.left.is_empty() {
            return Next::Nothing;
        }
        self.rest();
        match self.all.order {
            Order::InTurn if count == 0 => Next::Same,
            Order::InTurn => {
                let next = self.at.map_or(0, |at| (at + 1) % count);
                self.at = Some(next);
                Next::Habit(next)
            }
            Order::ByChance => {
                if !self.left.iter().any(|weight| *weight > 0.0) {
                    self.left.clone_from(&self.full);
                }
                let Some(drawn) = self.drawn(false, |index| self.left[index], roll) else {
                    return Next::Nothing;
                };
                self.left[drawn.whole] = 0.0;
                Next::Habit(drawn.whole)
            }
            Order::WithRepeats => {
                let drawn = self.drawn(true, |index| self.left[index], roll);
                drawn.map_or(Next::Same, |drawn| Next::Habit(drawn.left))
            }
        }
    }

    /// Picks one with a name that does not answer the keys of the target.
    pub fn other(&mut self, roll: &mut impl FnMut() -> f64) -> Other {
        if self.left.is_empty() {
            return Other::Nothing;
        }
        self.rest();
        let weight = |index: usize| {
            let habit = &self.loaded.habits[index];
            if habit.is_named && !habit.answers {
                self.left[index]
            } else {
                0.0
            }
        };
        let drawn = self.drawn(true, weight, roll);
        drawn.map_or(Other::Any, |drawn| Other::Habit(drawn.whole))
    }

    /// Takes the first one that is loaded with the name of one of the list. Tells whether that is another one than the last one.
    pub fn change(&mut self, index: usize) -> bool {
        let mark = self.all.habits[index].mark;
        let found = self.loaded.habits.iter().position(|it| it.mark == mark);
        let is_other = self.at.is_some() && self.at != found;
        self.at = found;
        if let Some(index) = found {
            let habit = &self.loaded.habits[index];
            self.now = Now {
                index: Some(index),
                mark: habit.mark,
                rest: habit.rest,
                names_track: habit.names_track,
            };
        }
        is_other
    }
}
