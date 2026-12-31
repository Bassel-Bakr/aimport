//! How a value of Aimbeast goes towards another one frame by frame, in its numbers of 32 bits.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

/// How a value follows another one (`FInterpTo`, 0x141294680 in Aimbeast).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Following {
    /// Which part of the way it goes in each second. Without any, it is there at once.
    pub share: f64,
    /// The square of the last bit of a way that it goes at once (0x143bbe774).
    pub close: f64,
}

impl Following {
    /// Returns a value after a frame with a length in which it goes towards another one.
    pub fn follow(self, value: f64, goal: f64, frame: f64) -> f64 {
        let (value, goal) = (value as f32, goal as f32);
        let (share, way) = (self.share as f32, goal - value);
        if share <= 0.0 || way * way < self.close as f32 {
            return f64::from(goal);
        }
        let part = (frame as f32 * share).clamp(0.0, 1.0);
        f64::from(part * way + value)
    }
}

#[cfg(test)]
mod tests;
