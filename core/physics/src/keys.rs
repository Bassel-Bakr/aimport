//! When a bot holds a key about which it decides again and again, such as those for jumping and for crouching.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use crate::PHYSICS;
use crate::distances::draw;
use crate::heights::dice::Dice;
use contracts::scenario::profiles::{Held, Range};

#[cfg(test)]
mod tests;

/// Which of its two keys it is, if a bot holds them in turns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// The one for jumping.
    First,
    /// The one for crouching.
    Second,
}

/// A key that a bot holds for some of its intervals.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Key {
    /// Whether the bot holds it.
    pub is_down: bool,
    /// Whether it was down when the bot began anew with it, until the bot decides again.
    was_down: bool,
    /// When the bot decides about it again.
    until: f64,
    /// How many intervals and pauses began, if the bot holds two keys in turns.
    turns: usize,
}

impl Key {
    /// Decides again if it is time for that, and tells whether the key was up at any moment since the last frame.
    pub fn step(
        &mut self,
        place: Place,
        (interval, held): (Range, Held),
        now: f64,
        dice: &mut Dice,
    ) -> bool {
        let mut was_up = !(self.is_down || std::mem::take(&mut self.was_down));
        if now >= self.until {
            self.until = self.until.max(now - PHYSICS.clock.frame);
        }
        while now >= self.until {
            self.until += match held {
                Held::InTurns { pause } if !self.turns.is_multiple_of(2) => {
                    self.is_down = false;
                    draw(pause, dice)
                }
                _ => {
                    self.is_down = self.is_next(place, held, dice);
                    lasting(draw(interval, dice))
                }
            };
            self.turns += usize::from(matches!(held, Held::InTurns { .. }));
            was_up |= !self.is_down;
        }
        was_up
    }

    /// Tells whether the bot holds it in the interval that begins.
    fn is_next(&self, place: Place, held: Held, dice: &mut Dice) -> bool {
        match held {
            Held::ByChance(chance) => dice.roll() < chance,
            Held::InTurns { .. } => self.turns.is_multiple_of(4) == (place == Place::First),
        }
    }

    /// Lets it go, and decides anew at once. If the bot then holds it again, it was never up. A bot that holds two keys in
    /// turns goes on with the other one.
    pub fn restart(&mut self, now: f64) {
        self.was_down = std::mem::take(&mut self.is_down);
        self.until = now;
        self.turns = self.turns.next_multiple_of(2);
    }

    /// Decides about it until a time without anybody who uses it.
    pub fn idle(&mut self, place: Place, how: (Range, Held), time: f64, dice: &mut Dice) {
        while self.until < time {
            self.step(place, how, self.until, dice);
        }
    }

    /// Returns it with times that count from another moment on.
    pub fn since(self, now: f64) -> Self {
        Self {
            until: self.until - now,
            ..self
        }
    }
}

/// Returns for how long an interval lasts. The engine knows no time of 0, so such an interval never ends.
fn lasting(time: f64) -> f64 {
    if time > 0.0 {
        time.max(PHYSICS.keys.shortest)
    } else {
        f64::INFINITY
    }
}
