//! Which bot of a rotation comes next (0x14102ad60 and 0x1410a63e0 in KovaaKs, docs/porting-followup.md, C-107).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use physics::heights::dice::Dice;

/// How the bots of a rotation follow each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    /// One after the other.
    InTurn,
    /// Any of them each time, by their weights.
    Any,
    /// Any of them by their weights, but each one only once until all have come.
    Rounds,
}

/// The bots of a rotation.
#[derive(Debug, Clone, PartialEq)]
pub struct Cast {
    /// How they follow each other.
    pub order: Order,
    /// How often each of them comes compared to the others. One without a name never comes by chance.
    pub weights: Vec<Option<f64>>,
}

/// Whose turn it is in a rotation.
#[derive(Debug, Clone)]
pub struct Turns {
    /// The rotation.
    cast: Cast,
    /// How often each of them can still come in this round.
    left: Vec<Option<f64>>,
    /// Whose turn it is, if the first one has already come.
    index: Option<usize>,
}

impl Turns {
    /// Returns the turns of a rotation in which nobody has come yet.
    pub fn new(cast: Cast) -> Self {
        Self {
            left: cast.weights.clone(),
            cast,
            index: None,
        }
    }

    /// Begins with somebody who is not in the rotation, after whom the second place has its turn (+0x484 of the controller, 0x141023ce0).
    pub fn skip(&mut self) {
        self.index = Some(0);
    }

    /// Returns who comes next. If the weights say nothing, the game reads something from beyond its list there, and here the same one
    /// comes again.
    pub fn next(&mut self, dice: &mut Dice) -> usize {
        let last = self.index;
        let next = match self.cast.order {
            Order::InTurn => last.map(|index| (index + 1) % self.cast.weights.len()),
            Order::Any => dice.draw(&self.cast.weights),
            Order::Rounds => self.next_in_round(dice),
        };
        let next = next.or(last).unwrap_or_default();
        self.index = Some(next);
        next
    }

    /// Takes one out of the round. A new one begins if none is left.
    fn next_in_round(&mut self, dice: &mut Dice) -> Option<usize> {
        let next = dice.draw(&self.left).or_else(|| {
            self.left.clone_from(&self.cast.weights);
            dice.draw(&self.left)
        })?;
        self.left[next] = self.left[next].map(|_| 0.0);
        Some(next)
    }
}
