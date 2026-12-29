//! How Aimbeast draws one of several things by their weights.

use super::dice::Dice;

/// The ranges in which a drawn number chooses each of several things (`Get Random Weight` in `AI_Spawner_Manager` and `GetRandomWeight` in `Container`). The
/// game keeps where each one ends by where it begins. So one with a weight of 0 gets the range of the next one, and all later ones move up. One below 0
/// makes the next range begin earlier, and the sum smaller.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lots {
    /// The sum of all weights.
    total: f32,
    /// Where each range begins and ends, in the order in which the game has first noted their begins.
    ranges: Vec<[f32; 2]>,
}

impl Lots {
    /// Returns the ranges for some weights. A single weight does not count, and chance always chooses the first thing then.
    pub fn new(weights: &[f32]) -> Self {
        if weights.len() < 2 {
            return Self::default();
        }
        let mut ranges: Vec<[f32; 2]> = Vec::new();
        for weight in weights {
            let begin = ranges.last().map_or(0.0, |[_, end]| *end);
            let end = begin + weight;
            match ranges.iter_mut().find(|[other, _]| *other == begin) {
                Some(range) => range[1] = end,
                None => ranges.push([begin, end]),
            }
        }
        Self {
            total: weights.iter().sum(),
            ranges,
        }
    }

    /// Returns the number of the first thing whose range has a number, with both of its ends.
    fn at(&self, drawn: f32) -> Option<usize> {
        self.ranges
            .iter()
            .position(|[begin, end]| *begin <= drawn && drawn <= *end)
    }

    /// Returns the number that a draw chooses. There is none if the draw is in no range, because some weights are below 0 or small numbers round it up. The game
    /// then keeps the answer that it had there before (0x14150d89b to 0x14150d8e9).
    pub fn draw(&self, dice: &mut Dice) -> Option<usize> {
        let drawn = dice.up_to(self.total);
        if self.ranges.is_empty() {
            Some(0)
        } else {
            self.at(drawn)
        }
    }

    /// Returns how much of all numbers that can be drawn chooses each of so many things. If only one number can be, that is 1 for the thing that it chooses.
    pub fn shares(&self, count: usize) -> Vec<f64> {
        let mut shares = vec![0.0; count];
        if self.ranges.is_empty() || self.total == 0.0 {
            let only = if self.ranges.is_empty() {
                Some(0)
            } else {
                self.at(0.0)
            };
            only.and_then(|only| shares.get_mut(only))
                .into_iter()
                .for_each(|share| *share = 1.0);
            return shares;
        }
        let (least, most) = (self.total.min(0.0), self.total.max(0.0));
        let mut ends: Vec<f32> = self
            .ranges
            .iter()
            .flatten()
            .copied()
            .filter(|end| least < *end && *end < most)
            .collect();
        ends.extend([least, most]);
        ends.sort_by(f32::total_cmp);
        for pair in ends.windows(2) {
            let drawn = f32::midpoint(pair[0], pair[1]);
            if let Some(share) = self.at(drawn).and_then(|thing| shares.get_mut(thing)) {
                *share += f64::from(pair[1] - pair[0]);
            }
        }
        shares
    }
}
