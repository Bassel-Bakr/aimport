//! Tests for dice.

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
