//! Random numbers that are the same on each computer.

use crate::PHYSICS;
use contracts::scenario::profiles::Range;

/// Returns the first of some weights at which a share of their sum, which was drawn from 0 to 1, is used up. KovaaKs reckons that in numbers
/// of 32 bits, so rounding can leave a rest after the last weight, and then this is none of them (0x1410a63e0 and 0x141068ac0).
pub fn weighed(weights: impl Iterator<Item = f64> + Clone, share: f64) -> Option<usize> {
    let most = PHYSICS.heights_dice.most;
    let weights = weights.map(|weight| weight as f32);
    let sum: f32 = weights.clone().sum();
    let mut left = (share * most).round() as f32 * (1.0 / most) as f32 * sum;
    let mut weights = weights;
    weights.position(|weight| {
        left -= weight;
        left <= 0.0
    })
}

/// Returns a small number that is not below 0 without its decimals, as `floor` does, which would be a call.
#[inline]
fn whole(number: f64) -> f64 {
    f64::from(number as u32)
}

/// A small generator of random numbers (splitmix64). The same seed always gives the same numbers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dice(pub u64);

impl Dice {
    /// Returns a number from 0 to 1 like both games draw it, which is one of 32,768 and can be both 0 and 1.
    pub fn roll(&mut self) -> f64 {
        let most = PHYSICS.heights_dice.most;
        whole(self.fine() * (most + 1.0)) / most
    }

    /// Returns a number from 0 up to, but without, 1, for what no game draws with `rand`, such as the seed of other dice and what the engine
    /// draws with numbers of its own.
    pub fn fine(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((mixed ^ (mixed >> 31)) >> 11) as f64 / (1_u64 << 53) as f64
    }

    /// Returns a number between two others.
    pub fn span(&mut self, [low, high]: [f64; 2]) -> f64 {
        low + (high - low) * self.roll()
    }

    /// Returns a number between two others for a search of ours, so out of more numbers than a game knows.
    pub fn between(&mut self, [low, high]: [f64; 2]) -> f64 {
        low + (high - low) * self.fine()
    }

    /// Returns a value of a range, whose first end can also be the larger one. One with a single value uses up no number.
    pub fn within(&mut self, Range { min, max }: Range) -> f64 {
        if min == max {
            max
        } else {
            self.span([min, max])
        }
    }

    /// Tells whether something with a chance happens. Nothing does without a chance, and a chance of 1 always does (`RandomBoolWithWeight`, 0x142d40860 in
    /// Aimbeast).
    pub fn chance(&mut self, weight: f64) -> bool {
        weight > 0.0 && self.roll() <= weight
    }

    /// Returns how often something with a chance really happens then, because its number is one of 32,768.
    pub fn odds(weight: f64) -> f64 {
        let most = PHYSICS.heights_dice.most;
        if weight > 0.0 {
            ((weight * most).floor() + 1.0).min(most + 1.0) / (most + 1.0)
        } else {
            0.0
        }
    }

    /// Returns a number from 0 to another one, which can be below 0, in numbers of 32 bits (`RandomFloatInRange` 0x1431a8ee0 of Aimbeast).
    pub fn up_to(&mut self, total: f32) -> f32 {
        let most = PHYSICS.heights_dice.most as f32;
        (self.roll() as f32 * most).round() * total * (1.0 / most)
    }

    /// Returns the number of the first of some weights above 0 whose range has the draw, with both of its ends. There is none if the draw is beyond all of them,
    /// because small numbers round it up (`GetRandomPortalID` in `Teleporter` and `InRange_FloatFloat` 0x143199880 of Aimbeast).
    pub fn weigh(&mut self, weights: impl Iterator<Item = f64> + Clone) -> Option<usize> {
        let drawn = self.up_to(
            weights
                .clone()
                .fold(0.0_f32, |sum, weight| sum + weight as f32),
        );
        let mut end = 0.0_f32;
        let mut ends = weights.map(|weight| {
            end += weight as f32;
            end
        });
        ends.position(|end| drawn <= end)
    }

    /// Returns one of the first whole numbers, of which there are so many. If the draw is 1, that is the last one (0x1431a92f0 and 0x1431a9490 in
    /// Aimbeast, 0x141038ae0 in KovaaKs).
    pub fn pick(&mut self, count: usize) -> usize {
        ((self.roll() * count as f64) as usize).min(count.saturating_sub(1))
    }

    /// Draws one by the weights of those that have one. None is drawn if all of these together are 0 (0x1410a63e0).
    pub fn draw(&mut self, weights: &[Option<f64>]) -> Option<usize> {
        let all = || {
            weights
                .iter()
                .enumerate()
                .filter_map(|(index, weight)| Some((index, (*weight)?)))
        };
        let sum: f64 = all().map(|(_, weight)| weight).sum();
        if sum == 0.0 {
            return None;
        }
        let drawn = weighed(all().map(|(_, weight)| weight), self.roll())?;
        all().nth(drawn).map(|(index, _)| index)
    }
}

#[cfg(test)]
mod tests;
