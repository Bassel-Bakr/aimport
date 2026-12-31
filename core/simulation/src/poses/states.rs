//! States that each have a pose, such as standing and running, and the soft changes between them (`StateMachine`).

use super::easing::{Easing, Fade, single};
use super::mixing;
use crate::SIMULATION;
use crate::arena::skins::Bone;

/// A way out of a state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Exit {
    /// The number of the state that it leads to.
    pub to: usize,
    /// How many seconds the change takes.
    pub length: f64,
    /// The shape of the change.
    pub easing: Easing,
}

/// A change between two states.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Change {
    /// The number of the state that it comes from.
    from: usize,
    /// The number of the state that it goes to.
    to: usize,
    /// How many seconds it takes.
    length: f64,
    /// How many seconds have passed.
    passed: f64,
    /// Its shape.
    easing: Easing,
    /// Tells when it is over.
    fade: Fade,
    /// How much there is of the new state.
    share: f64,
    /// Whether it still goes on.
    is_on: bool,
}

/// Which state a model is in, and which ones it still comes from. Several changes can go on at once.
#[derive(Debug, Clone, PartialEq)]
pub struct Machine {
    /// The ways out of each state, in the order in which the game asks for them.
    exits: Vec<Vec<Exit>>,
    /// How many changes can begin in a frame.
    most: usize,
    /// Whether the changes of the first frame are over at once.
    skips_first: bool,
    /// The state that it goes to.
    now: usize,
    /// The changes that go on, from the oldest one on.
    changes: Vec<Change>,
    /// Whether it has not had a frame yet.
    is_new: bool,
}

impl Machine {
    /// Builds one that begins in some state.
    pub fn new(exits: Vec<Vec<Exit>>, first: usize, most: usize, skips_first: bool) -> Self {
        Self {
            exits,
            most,
            skips_first,
            now: first,
            changes: Vec::new(),
            is_new: true,
        }
    }

    /// Lets some time pass (0x142a65530). The first closure tells whether a way out of a state is open, by the numbers of both. The second one
    /// hears of each state that begins anew because nothing was left of it.
    pub fn step(
        &mut self,
        time: f64,
        is_open: impl Fn(usize, usize) -> bool,
        mut begins: impl FnMut(usize),
    ) {
        for _ in 0..self.most {
            let state = self.now;
            let exits = self.exits[state].iter().enumerate();
            let Some((_, &exit)) = exits.into_iter().find(|&(index, _)| is_open(state, index))
            else {
                break;
            };
            if self.weight(exit.to) <= 0.0 {
                begins(exit.to);
            }
            self.turn_to(exit);
        }
        if std::mem::take(&mut self.is_new) && self.skips_first {
            self.changes.clear();
        }
        for change in &mut self.changes {
            change.step(time);
        }
        let over = self.changes.iter().rposition(|change| !change.is_on);
        self.changes.drain(..over.map_or(0, |last| last + 1));
    }

    /// Starts a change. It is shorter if there is still something of the new state.
    fn turn_to(&mut self, exit: Exit) {
        let length = left(1.0 - self.weight(exit.to), exit.easing) * exit.length;
        let length = single(length);
        self.changes.extend([Change {
            from: self.now,
            to: exit.to,
            length,
            passed: 0.0,
            easing: exit.easing,
            fade: Fade::new(exit.easing, [0.0, 1.0], 0.0, length),
            share: 0.0,
            is_on: true,
        }]);
        self.now = exit.to;
    }

    /// Begins anew in some state.
    pub fn restart(&mut self, first: usize) {
        self.now = first;
        self.changes.clear();
        self.is_new = true;
    }

    /// Tells whether the pose needs a state, or whether a change that goes on does (0x142a65530).
    pub fn needs(&self, state: usize) -> bool {
        let mut changes = self.changes.iter();
        self.now == state || changes.any(|change| [change.from, change.to].contains(&state))
    }

    /// Returns how much of the pose comes from a state (0x142a54b90).
    pub fn weight(&self, state: usize) -> f64 {
        let is = |other: usize| f64::from(u8::from(other == state));
        let first = self.changes.first().map_or(self.now, |change| change.from);
        let weight = self.changes.iter().fold(is(first), |weight, change| {
            weight * (1.0 - change.share) + is(change.to) * change.share
        });
        weight.clamp(0.0, 1.0)
    }

    /// Returns the state that it goes to.
    pub fn now(&self) -> usize {
        self.now
    }

    /// Mixes the poses of the states (0x142a506c0 and 0x142a4e490).
    pub fn mix(&self, states: &[Vec<Bone>], pose: &mut Vec<Bone>) {
        let first = self.changes.first().map_or(self.now, |change| change.from);
        pose.clear();
        pose.extend(states[first].iter().copied());
        for change in &self.changes {
            mixing::lean(pose, &states[change.to], change.share);
        }
        if !self.changes.is_empty() {
            mixing::tidy(pose);
        }
    }
}

impl Change {
    /// Lets some time pass (0x142a63b10).
    fn step(&mut self, time: f64) {
        if !self.is_on {
            return;
        }
        self.passed = single(time + self.passed);
        self.fade.step(time);
        let far = if self.length > 0.0 {
            single(self.passed / self.length)
        } else {
            1.0
        };
        self.share = self.easing.at(far);
        self.is_on = !self.fade.is_over();
    }
}

/// Returns which part of its time a change needs if some part of the way is missing (0x142a65530).
fn left(missing: f64, easing: Easing) -> f64 {
    if easing != Easing::Cubic {
        return missing.clamp(0.0, 1.0);
    }
    let [first, second, third] = SIMULATION.poses.shortened;
    ((third * missing + second) * missing + first) * missing
}
