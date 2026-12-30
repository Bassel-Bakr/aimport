//! Tests for dice.

use super::Dice;
use contracts::scenario::profiles::Range;

/// The numbers are those of splitmix64, stay in their range, and reach all of it.
#[test]
fn dice_are_fair_and_always_the_same() {
    let first = 0xE220_A839_7B1D_CDAF_u64 >> 11;
    assert_eq!(Dice(0).fine(), first as f64 / (1_u64 << 53) as f64);
    let mut dice = Dice(7);
    let rolls: Vec<_> = (0..10_000).map(|_| dice.span([2.0, 4.0])).collect();
    let mean = rolls.iter().sum::<f64>() / rolls.len() as f64;
    assert!(rolls.iter().all(|roll| (2.0..=4.0).contains(roll)));
    assert!((mean - 3.0).abs() < 0.02, "{mean}");
    let picks: Vec<_> = (0..100).map(|_| dice.pick(3)).collect();
    assert!((0..3).all(|number| picks.contains(&number)));
    assert!(picks.iter().all(|pick| *pick < 3));
}

/// A range with a single value uses up no number, so everything else stays the same.
#[test]
fn single_values_use_no_dice() {
    let mut dice = Dice(7);
    assert_eq!(dice.within(Range::new(3.0, 3.0)), 3.0);
    assert_eq!(dice.0, 7);
    let speeds: Vec<_> = (0..100)
        .map(|_| dice.within(Range::new(3.0, 5.0)))
        .collect();
    assert!(speeds.iter().all(|speed| (3.0..=5.0).contains(speed)));
    assert!(speeds.windows(2).all(|pair| pair[0] != pair[1]));
}

/// A range whose first end is the larger one has all of its values too, as `random` of the rules does it (docs/logic.md).
#[test]
fn ranges_can_go_down() {
    let values: Vec<_> = (0..1000)
        .map(|seed| {
            Dice(seed).within(Range {
                min: 3.0,
                max: -1.0,
            })
        })
        .collect();
    assert!(values.iter().all(|value| (-1.0..=3.0).contains(value)));
    assert!(values.iter().any(|value| *value > 2.5) && values.iter().any(|value| *value < -0.5));
}
