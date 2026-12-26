//! Random numbers that are the same on each computer.

use contracts::scenario::profiles::Range;

/// A small generator of random numbers (splitmix64). The same seed always gives the same numbers.
#[derive(Debug, Clone)]
pub struct Dice(pub u64);

impl Dice {
    /// Returns a number from 0 up to, but without, 1.
    pub fn roll(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((mixed ^ (mixed >> 31)) >> 11) as f64 / (1_u64 << 53) as f64
    }

    /// Returns a number between two others.
    pub fn span(&mut self, [low, high]: [f64; 2]) -> f64 {
        low + (high - low) * self.roll()
    }

    /// Returns a value of a range. One with a single value uses up no number.
    pub fn within(&mut self, Range { min, max }: Range) -> f64 {
        if min < max {
            self.span([min, max])
        } else {
            max
        }
    }

    /// Returns one of the first whole numbers, of which there are so many.
    pub fn pick(&mut self, count: usize) -> usize {
        (self.roll() * count as f64) as usize
    }
}

#[cfg(test)]
mod tests;
