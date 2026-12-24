//! Random numbers that are the same on each computer.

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

    /// Returns one of the first whole numbers, of which there are so many.
    pub fn pick(&mut self, count: usize) -> usize {
        (self.roll() * count as f64) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::Dice;

    /// The numbers are those of splitmix64, stay in their range, and reach all of it.
    #[test]
    fn dice_are_fair_and_always_the_same() {
        let first = 0xE220_A839_7B1D_CDAF_u64 >> 11;
        assert_eq!(Dice(0).roll(), first as f64 / (1_u64 << 53) as f64);
        let mut dice = Dice(7);
        let rolls: Vec<_> = (0..10_000).map(|_| dice.span([2.0, 4.0])).collect();
        let mean = rolls.iter().sum::<f64>() / rolls.len() as f64;
        assert!(rolls.iter().all(|roll| (2.0..4.0).contains(roll)));
        assert!((mean - 3.0).abs() < 0.02, "{mean}");
        let picks: Vec<_> = (0..100).map(|_| dice.pick(3)).collect();
        assert!((0..3).all(|number| picks.contains(&number)));
        assert!(picks.iter().all(|pick| *pick < 3));
    }
}
