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

/// Returns bots of a rotation that appear in rounds at two places, with weights like "VT PatStrafe Advanced".
fn rounds() -> Bots {
    let mut bots = Bots {
        count: 2,
        order: Order::Rounds,
        ..Bots::default()
    };
    for (name, weight) in [("A", 0.3), ("B", 0.3), ("C", 1.0), ("D", 1.0)] {
        bots.add(name, weight, 0);
        bots.add(name, weight, 1);
    }
    bots
}

/// Each place brings each bot once before one comes back, as in `FUN_14102ad60` of KovaaKs 3.9.16.
#[test]
fn places_have_rounds_of_their_own() {
    let bots = rounds();
    for seed in 0..500 {
        let mut dice = Dice(seed);
        let mut choice = Choice::new(&bots);
        for round in 0..5 {
            let mut seen = [[false; 4]; 2];
            for turn in 0..8 {
                let place = turn % 2;
                let kind = choice.next(place, &mut dice);
                assert!(!seen[place][kind], "seed {seed}, round {round}");
                seen[place][kind] = true;
            }
        }
    }
}

/// Places that are alike share one round, as in Aimbeast.
#[test]
fn places_share_a_round() {
    let mut bots = rounds();
    bots.kinds.iter_mut().for_each(|kind| kind.places.clear());
    let mut dice = Dice(1);
    let mut choice = Choice::new(&bots);
    for _ in 0..100 {
        let mut round = [0, 1, 0, 1].map(|place| choice.next(place, &mut dice));
        round.sort_unstable();
        assert_eq!(round, [0, 1, 2, 3]);
    }
}

/// The first bot of a round is drawn by its weight, each next one by its weight among those that are left.
#[test]
fn weights_order_a_round() {
    let bots = rounds();
    let mut dice = Dice(1);
    let mut choice = Choice::new(&bots);
    let firsts = (0..20_000).filter(|_| {
        let round = [(); 4].map(|()| choice.next(0, &mut dice));
        round[0] == 0
    });
    let share = firsts.count() as f64 / 20_000.0;
    assert!((share - 0.3 / 2.6).abs() < 0.01, "{share}");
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

/// A bot reads the same file again after a try to let it appear has failed, and then the switch counts that this file set the first time (`Respawn Bot At Location & Initiate`
/// 661 and 2669 in AB_M_BOT). Without a file, nothing about it changes.
#[test]
fn failed_tries_let_the_same_file_count() {
    let mut slot = Slot::<physics::walls::Turning>::default();
    assert!(slot.bulk.begin(Some(0)));
    slot.bulk.switch = true;
    assert!(!slot.bulk.begin(Some(0)) && !slot.bulk.is_solid);
    slot.fail(0, Some(0));
    assert!(slot.bulk.begin(Some(0)) && slot.bulk.is_solid);
    slot.bulk.switch = false;
    assert!(!slot.bulk.begin(None) && slot.bulk.is_solid);
    assert!(slot.bulk.begin(Some(0)) && !slot.bulk.is_solid);
}
