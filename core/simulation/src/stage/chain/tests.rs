//! Deaths that lead to each other by chance.

use crate::SIMULATION;
use crate::zones::acts::{Act, Acts, Ask, Cue, Deed};
use contracts::scenario::profiles::Range;
use physics::heights::dice::Dice;

/// Lets a bot die whose events for that take it away with these chances, and returns how often it dies then.
fn deaths(chances: [f64; 2], seed: u64) -> usize {
    let one = Range::new(1.0, 1.0);
    let act = |chance: f64| Act {
        cue: Cue::Death,
        chance,
        deed: Deed::Ask(Ask::Vanish, one),
        pause: one,
    };
    let mut acts = Acts::new(&chances.map(act), &mut Dice(seed), SIMULATION.play.beat);
    let (mut waiting, mut count) = (1, 0);
    while waiting > 0 {
        (waiting, count) = (waiting - 1, count + 1);
        for number in 0..chances.len() {
            acts.mourn((1, number), 0.0);
            while acts.next(0.0, true, 0.0).is_some() {}
            let is_fatal = acts.asked_after(0).is_some();
            waiting += usize::from(is_fatal && acts.dies_again(number, true));
        }
    }
    count
}

/// Returns how many of many bots die only once.
fn once(chances: [f64; 2]) -> f64 {
    let tries = 20_000;
    let count = (0..tries)
        .filter(|seed| deaths(chances, *seed) == 1)
        .count();
    count as f64 / tries as f64
}

/// Deaths that always end are as in the game. Those that need not come as often as in the ones that end: with two chances of 0.6, 4 of 9 do, and each event comes in 0.4 of
/// them. One that always comes does nothing.
#[test]
fn deaths_by_chance_end_as_in_the_game() {
    for chances in [[0.4, 0.4], [0.6, 0.6]] {
        assert!(
            (once(chances) - 0.36).abs() < 0.015,
            "{chances:?}: {}",
            once(chances)
        );
    }
    assert_eq!(once([1.0, 0.5]), 1.0);
}
