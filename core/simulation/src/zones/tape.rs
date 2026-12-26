//! Recorded movement that a character repeats (docs/porting-followup.md, C-089).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

#[cfg(test)]
mod tests;

use contracts::scenario::profiles::{Pattern, Recording, Step};
use physics::heights::dice::Dice;
use physics::walking::Own;

/// A recording while it plays.
#[derive(Debug)]
pub(super) struct Tape<'a> {
    /// The recording.
    recording: &'a Recording,
    /// The number of the next step.
    next: usize,
    /// How many steps are left until it goes on at another place.
    left: usize,
    /// When the next step begins.
    until: f64,
}

impl<'a> Tape<'a> {
    /// Begins the recording of a pattern, if it has one.
    pub(super) fn of(pattern: Option<&'a Pattern>, now: f64) -> Option<Self> {
        let recording = pattern?.recording.as_ref()?;
        Some(Self::new(recording, now))
    }

    /// Begins a recording.
    pub(super) fn new(recording: &'a Recording, now: f64) -> Self {
        Self {
            recording,
            next: 0,
            left: 0,
            until: now,
        }
    }

    /// Gives a character its directions to the sides and ahead or back. A wall may turn it around until the next
    /// step begins, but its own times do not.
    pub(super) fn steer(&mut self, now: f64, [sides, ahead]: [&mut Own; 2], dice: &mut Dice) {
        if let Some(step) = self.step(now, dice) {
            sides.hold(step.sideways, now);
            ahead.hold(step.forward, now);
        }
        sides.until = f64::INFINITY;
        ahead.until = f64::INFINITY;
    }

    /// Returns the last step that has begun by now, if one has since the last time.
    pub(super) fn step(&mut self, now: f64, dice: &mut Dice) -> Option<Step> {
        let mut begun = None;
        while now >= self.until {
            if self.left == 0 {
                self.next = dice.pick(self.recording.places());
                self.left = self.recording.run;
            }
            let step = self.recording.steps[self.next];
            self.next += 1;
            self.left -= 1;
            self.until += step.time;
            begun = Some(step);
        }
        begun
    }
}
