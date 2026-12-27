//! Tests for tuning.

use super::*;
use crate::AIMBEAST;
use crate::reaction::samples::{FORMULA, jumping};
use physics::heights::pushed::samples::{JUMPS, pushed, sphere};

/// Seed of runs that nothing else uses.
const OTHER_SEED: u64 = 5_000_000;

/// A search that is small enough for a test.
const PLAN: Plan = Plan {
    size: Size {
        people: 24,
        generations: 12,
        patience: f64::INFINITY,
        reachable: 0.0,
    },
    runs: 60,
};

/// The formula becomes the first genes and comes back from them, and no gene is ever outside its
/// limits.
#[test]
fn genes_stand_for_settings() {
    let bot = sphere();
    let pushed = pushed(&bot);
    let target = Target::new(&pushed, FORMULA, false).expect("it moves");
    let genes = target.genes();
    assert!((0..GENES).all(|gene| {
        (AIMBEAST.reaction_tuning.limits[gene][0]..=AIMBEAST.reaction_tuning.limits[gene][1])
            .contains(&genes[gene])
    }));
    let found = target.express(&genes);
    let pairs = [
        (found.floor, FORMULA.floor),
        (found.ceiling, FORMULA.ceiling),
        (found.force[1], 640.0),
        (found.on[0], 1.0),
        (found.on[1], 2.0),
        (found.gravity, 392.0),
        (found.braking, 0.0),
    ];
    let is_same = pairs.iter().all(|(one, two)| (one - two).abs() < 1e-9);
    assert!(is_same, "{found:?}");
}

/// Genes also stand for the speed of jumps and for their distance to the ceiling, and a search does
/// not give such a bot any force.
#[test]
fn jumps_have_genes() {
    let bot = sphere();
    let pushed = Pushed {
        lift: JUMPS,
        ..pushed(&bot)
    };
    let target = Target::new(&pushed, jumping(), false).expect("it moves");
    let found = target.express(&target.genes());
    let jump = found.jump.expect("it jumps");
    assert!((jump.speed - 850.0).abs() < 1e-9, "{jump:?}");
    assert!((jump.ceiling - 600.0).abs() < 1e-9, "{jump:?}");
    let found = target.tune(PLAN).expect("there is something better");
    assert_eq!([found.force[1], found.braking], [0.0; 2], "{found:?}");
    let costs = [found, jumping()].map(|it| target.cost(&it, 600, OTHER_SEED));
    assert!(costs[0] < 0.9 * costs[1], "{costs:?} {found:?}");
}

/// A search does the same each time, is better than the formula on runs that it has not seen, and
/// leaves the fall alone if it has to.
#[test]
fn searches_find_better_settings() {
    let bot = sphere();
    let pushed = pushed(&bot);
    for keeps_fall in [false, true] {
        let target = Target::new(&pushed, FORMULA, keeps_fall).expect("it moves");
        let found = target.tune(PLAN).expect("there is something better");
        assert_eq!(target.tune(PLAN), Some(found));
        let costs = [found, FORMULA].map(|it| target.cost(&it, 600, OTHER_SEED));
        assert!(costs[0] < 0.9 * costs[1], "{costs:?} {found:?}");
        let has_same_fall = [found.gravity, found.terminal] == [392.0, 1500.0];
        assert_eq!(has_same_fall, keeps_fall, "{found:?}");
    }
}

/// Prints how good both sizes of the search are for the sphere, and how long they take. The
/// thorough one is not worse than the usual one.
#[test]
#[ignore = "takes a minute"]
fn thorough_searches_are_not_worse() {
    let bot = sphere();
    let pushed = pushed(&bot);
    let target = Target::new(&pushed, FORMULA, false).expect("it moves");
    let cost = |settings: &Settings| target.cost(settings, 3000, OTHER_SEED);
    let same = {
        let (mut dice, mut pattern) = (Dice(AIMBEAST.reaction_tuning.source_seed + 1), Vec::new());
        (0..3000).for_each(|_| pushed.play(&mut dice, &mut pattern));
        let look = Look::new(&pattern, pushed.bounds(), &target.scales);
        look.gap(&target.look, &target.scales)
    };
    println!(
        "the same bot again {same:.4}, formula {:.4}",
        cost(&FORMULA)
    );
    let costs = [Effort::Usual, Effort::Thorough].map(|effort| {
        let start = std::time::Instant::now();
        let plan = Plan::new(effort).expect("it searches");
        let found = target.tune(plan).expect("there is something better");
        let time = start.elapsed().as_secs_f64();
        println!("{effort:?}: {:.4} in {time:.2} s, {found:?}", cost(&found));
        cost(&found)
    });
    assert!(costs[1] <= costs[0], "{costs:?}");
}
