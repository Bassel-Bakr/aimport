//! Tests for the choice of the next bot.

use super::*;
use crate::samples::{map, runner};
use crate::zones::actor::{Height, Manner};
use contracts::scenario::profiles::{Bot, Pattern};
use contracts::scenario::{BotKind, Sourced};
use physics::obstacles::Obstacles;
use physics::walls::Turning;
use std::sync::Arc;

/// Returns the manner of a bot that has no habits.
fn plain(_: &Bot, _: Option<&Pattern>) -> Manner<Turning> {
    Manner {
        growth: None,
        acts: Arc::default(),
        glider: None,
        hops: None,
        is_raised: false,
        turns: Turning::pair(None, 1000.0),
        height: Height::Stopped,
        wings: None,
        legs: None,
        bursts: None,
        sweep: None,
    }
}

/// Lets bots that find the player late live with these teams for three frames, the last of them after the first bot has lost the
/// one that it keeps to. Returns the numbers of those after each frame, from 1 in the order of the bots.
fn followed(teams: &[Option<i32>], seed: u64) -> [Vec<Option<u64>>; 4] {
    let kinds = teams.iter().map(|team| {
        let mut bot = runner();
        bot.finds_late = true;
        bot.team = *team;
        BotKind {
            name: "Bot".to_owned(),
            weight: 1.0,
            places: Vec::new(),
            profile: Some(Sourced::unsourced(bot)),
        }
    });
    let bots = Bots {
        count: teams.len() as i32,
        kinds: kinds.collect(),
        ..Bots::default()
    };
    let map = map(&[]);
    let obstacles = Obstacles::of(&map);
    let roles = bots.kinds.iter();
    let roles = roles.map(|kind| Role::new(kind, &[], &map, &obstacles));
    let roles: Vec<_> = roles.collect();
    let mut stage = Stage::new(&bots, &roles, &plain, seed, true);
    stage.fill(0.0);
    let frame = |stage: &mut Stage<'_, Turning>, number: f64| {
        stage.step(number * PHYSICS.clock.frame, None);
        let living = stage.slots.iter().map(|slot| slot.bot.as_ref());
        living.map(|bot| bot.and_then(|bot| bot.mate)).collect()
    };
    let first: Vec<_> = frame(&mut stage, 1.0);
    let second = frame(&mut stage, 2.0);
    if let Some(mate) = first[0] {
        stage.slots[mate as usize - 1].bot = None;
    }
    let third = frame(&mut stage, 3.0);
    let fourth = frame(&mut stage, 4.0);
    [first, second, third, fourth]
}

/// A bot without a target takes another one of its team, keeps it while that lives, has none in the frame that notices its death, and
/// takes the next one in the frame after that. That is the order in the tick of the bots in KovaaKs (`FUN_141038ae0` of 3.9.16).
#[test]
fn lost_bots_keep_to_others_of_their_team() {
    for seed in 0..50 {
        let [first, second, third, fourth] = followed(&[Some(2), Some(2), Some(1), Some(2)], seed);
        let mate = first[0].expect("there are two others");
        assert!([2, 4].contains(&mate), "seed {seed}: {mate}");
        assert_eq!(first[2], None, "seed {seed}");
        assert_eq!(first, second, "seed {seed}");
        assert_eq!(third[0], None, "seed {seed}");
        assert_eq!(fourth[0], Some(6 - mate), "seed {seed}");
    }
    let [alone, ..] = followed(&[None, None], 1);
    assert_eq!(alone, [None, None]);
}

/// All others of a team have the same chance, like in the game, which draws a number below their count.
#[test]
fn others_of_a_team_have_the_same_chance() {
    let first = (0..3000).map(|seed| followed(&[Some(1); 4], seed)[0][0]);
    let mut counts = [0; 5];
    first.for_each(|mate| counts[mate.expect("there are others") as usize] += 1);
    assert_eq!(counts[..2], [0, 0]);
    assert!(
        counts[2..].iter().all(|count| (900..1100).contains(count)),
        "{counts:?}"
    );
}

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
