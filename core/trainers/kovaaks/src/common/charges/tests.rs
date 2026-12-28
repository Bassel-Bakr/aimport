//! Compares the tries of a bot with what the game does.

use super::*;
use crate::file::kinds::DASH;

/// Returns how often a bot uses an ability in 10 s that tries it each 0.1 s, with a time that blocks it after each try.
fn uses(block: &str) -> usize {
    let ability = [
        ("AIReuseTimer", block),
        ("ChargesOnSpawn", "1"),
        ("ChargeTimer", "0.1"),
        ("MaxCharges", "1"),
        ("DelayAfterUse", "0"),
    ];
    let mut charges = Charges::new(&DASH.settings(ability.into_iter()));
    let tries = (1..=100).map(|index| f64::from(index) * 0.1);
    tries.filter(|time| charges.take(*time)).count()
}

/// A try blocks its ability until a timer ends that, and the timer of the game ignores a time of 0. So there is only one try then
/// (`FUN_1411da0c0` and `FUN_1431b3f30` in 3.9.10).
#[test]
fn abilities_without_a_time_are_tried_once() {
    assert_eq!(uses("0"), 1);
    assert_eq!(uses("0.95"), 10);
}
