//! Bots that change their size by themselves.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// It keeps its size.
    Stays,
    /// It starts anew.
    Repeats,
    /// It goes the same way back, and then starts anew.
    Returns,
}

impl Growth {
    /// Returns the size after a time.
    pub fn size(&self, time: f64) -> f64 {
        let [first, middle, last] = self.sizes;
        let ways = [[first, middle], [middle, last], [last, first]];
        let mut left = self.within(time);
        for ([from, to], time) in ways.into_iter().zip(self.times) {
            if left < time {
                return from + (to - from) * left / time;
            }
            left -= time;
        }
        first
    }

    /// Returns the time in the first round at which it had the same size.
    fn within(&self, time: f64) -> f64 {
        let round = self.times.iter().sum::<f64>().max(f64::EPSILON);
        match self.end {
            End::Stays => time,
            End::Repeats => time % round,
            End::Returns => round - (time % (2.0 * round) - round).abs(),
        }
    }
}

#[cfg(test)]
mod tests;
