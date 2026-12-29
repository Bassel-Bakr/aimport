//! Bots that change their size by themselves.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::acts::Ask;
use super::reels::Reel;
use std::mem;

/// How a bot changes its size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Growth {
    /// The three sizes as multiples of its own.
    pub sizes: [f64; 3],
    /// How long each of the three changes takes: to the second size, to the third one, and back.
    pub times: [f64; 3],
    /// What follows after that.
    pub end: End,
}

/// What a bot does after it has been through all its sizes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum End {
    /// It keeps its size.
    Stays,
    /// It starts anew.
    Repeats,
    /// It goes the same way back, and then starts anew.
    Returns,
    /// It keeps its size and asks for something with a strength.
    Asks(Ask, f64),
}

impl Growth {
    /// Returns the size at a share of one of the three changes.
    fn size(&self, part: usize, share: f64) -> f64 {
        let from = self.sizes[part];
        let to = self.sizes[(part + 1) % self.sizes.len()];
        from + (to - from) * share
    }
}

/// Where a bot is on its way through its sizes (`Start_Size_TL`, `Mid_Size_TL` and `End_Size_TL` in `AB_M_BOT`).
#[derive(Debug, Clone)]
pub struct Sizes {
    /// The time lines of the three changes, of which only one runs at a time.
    reels: [Reel; 3],
    /// Which one that is.
    now: usize,
}

impl Default for Sizes {
    fn default() -> Self {
        Self {
            reels: [Reel::new(1.0); 3],
            now: 0,
        }
    }
}

impl Sizes {
    /// Begins with the first change, and returns the size for that (`InitSizeChange`, 98153).
    pub fn begin(&mut self, growth: &Growth) -> f64 {
        self.play(growth, 0)
    }

    /// Goes on for a frame, and passes on each size that the bot gets meanwhile. A change that ends lets the next one begin in the same
    /// frame, which gets the whole time of that too, but each of them only runs once. Returns what the bot asks for at the end of all.
    pub fn step(
        &mut self,
        growth: &Growth,
        frame: f64,
        mut set: impl FnMut(f64),
    ) -> Option<(Ask, f64)> {
        let mut fresh = [true; 3];
        let mut asked = None;
        while mem::take(&mut fresh[self.now]) {
            let Some(shown) = self.reels[self.now].step(frame) else {
                break;
            };
            set(growth.size(self.now, shown.share));
            let next = match (shown.ended, self.now, growth.end) {
                (Some(true), 0, _) | (Some(false), 2, End::Repeats) => self.begin(growth),
                (Some(true), part, _) => self.reverse(growth, part - 1),
                (Some(false), 2, End::Returns) => self.reverse(growth, 2),
                (Some(false), 2, End::Asks(ask, power)) => {
                    asked = Some((ask, power));
                    break;
                }
                (None, ..) | (Some(false), 2, End::Stays) => break,
                (Some(false), part, _) => self.play(growth, part + 1),
            };
            set(next);
        }
        asked
    }

    /// Begins one of the changes with its own time, and returns the size for that.
    fn play(&mut self, growth: &Growth, part: usize) -> f64 {
        self.now = part;
        self.reels[part].last(growth.times[part]);
        self.reels[part].play_from_start();
        growth.size(part, 0.0)
    }

    /// Goes back through one of the changes, as fast as last time, and returns the size for that.
    fn reverse(&mut self, growth: &Growth, part: usize) -> f64 {
        self.now = part;
        self.reels[part].reverse_from_end();
        growth.size(part, 1.0)
    }
}

#[cfg(test)]
mod tests;
