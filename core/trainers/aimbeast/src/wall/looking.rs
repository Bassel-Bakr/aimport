//! How a bot of the game looks for walls and turns around at them.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

#[cfg(test)]
mod tests;

use physics::heights::dice::Dice;
use physics::obstacles::Outline;
use physics::walls::{Rule, Side, View};
use std::borrow::Borrow;

/// Time in seconds from the moment in which the bot sees a wall until it turns around, and from there
/// until it looks again.
pub(crate) const DELAY: f64 = 0.05;

/// How far a bot looks to its left and its right.
pub(crate) const SIDES: [&str; 2] = ["Left Wall Detection Range", "Right Wall Detection Range"];

/// How far it looks ahead and back.
pub(crate) const ENDS: [&str; 2] = ["Forward Wall Detection Range", "Back Wall Detection Range"];

/// The share of these ranges in which a wall turns the bot around even if its time is not over.
pub(crate) const SHARE: &str = "Wall Detection Horizontal Force Swap Threshold";

/// The rule of a bot in Aimbeast that turns around each time that a wall is close.
#[derive(Debug)]
pub(crate) struct Looking {
    /// How close a wall has to be.
    range: f64,
    /// On which sides one is.
    is_close: [bool; 2],
    /// When the bot looks again on each side.
    gates: [f64; 2],
    /// When the bot turns away from each side, if it is about to do that.
    pending: [f64; 2],
}

impl Looking {
    /// Returns the rule for a range.
    pub fn new(range: f64) -> Self {
        Self {
            range,
            is_close: [false; 2],
            gates: [0.0; 2],
            pending: [f64::INFINITY; 2],
        }
    }

    /// Returns the side to which the bot turns now because of the walls that are close.
    fn look(&mut self, now: f64) -> Option<Side> {
        let mut turn = None;
        for (index, side) in Side::ALL.into_iter().enumerate() {
            if self.is_close[index] && now >= self.gates[index] {
                self.pending[index] = now + DELAY;
                self.gates[index] = now + 2.0 * DELAY;
            }
            if now >= self.pending[index] {
                self.pending[index] = f64::INFINITY;
                turn = Some(side.opposite());
            }
        }
        turn
    }
}

impl Rule for Looking {
    const IS_PUSHED: bool = false;

    const DURING_PAUSES: bool = false;

    fn reach(&self) -> f64 {
        self.range
    }

    fn turned(&mut self, _: f64) {}

    fn allows(&self, side: Side) -> bool {
        !self.is_close[side as usize]
    }

    fn turn(&mut self, view: &View<impl Borrow<Outline>>, _: &mut Dice) -> Option<(Side, f64)> {
        self.is_close = Side::ALL.map(|side| view.gap(side, self.range).is_some());
        self.look(view.now).map(|side| (side, view.now))
    }
}
