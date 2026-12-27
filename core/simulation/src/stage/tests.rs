//! Tests for the choice of the next bot.

use super::*;

/// Returns three places like those of a scenario with a rotation of two targets and a helper above and below.
fn guarded() -> Bots {
    let mut bots = Bots {
        count: 3,
        order: Order::Random,
        ..Bots::default()
    };
    bots.add("One", 0.25, 0);
    bots.add("Other", 0.75, 0);
    bots.add("Up", 1.0, 1);
    bots.add("Down", 1.0, 2);
    bots
}

/// Each place only gets its own bots, whatever the seed is.
#[test]
fn places_keep_their_own_bots() {
    let bots = guarded();
    for seed in 0..500 {
        let mut dice = Dice(seed);
        let mut choice = Choice::new(&bots);
        for _ in 0..4 {
            assert!(choice.next(0, &mut dice) < 2, "seed {seed}");
            assert_eq!(choice.next(1, &mut dice), 2, "seed {seed}");
            assert_eq!(choice.next(2, &mut dice), 3, "seed {seed}");
        }
    }
}

/// The bots of a place appear as often as their weights there say.
#[test]
fn places_follow_the_weights() {
    let bots = guarded();
    let mut dice = Dice(1);
    let mut choice = Choice::new(&bots);
    let others = (0..10_000).filter(|_| choice.next(0, &mut dice) == 1);
    let others = others.count();
    assert!((7_300..7_700).contains(&others), "{others}");
}
