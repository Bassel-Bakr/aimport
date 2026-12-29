//! Tests for search.

use geometry::maths::Maths;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::{Genes, Size, search};

/// A small search.
const SIZE: Size = Size {
    people: 24,
    generations: 60,
    patience: f64::INFINITY,
    reachable: 0.0,
};

/// Limits of all numbers, of which the last one is fixed.
const LIMITS: [[f64; 2]; 4] = [[0.0, 10.0], [-5.0, 5.0], [0.0, 1.0], [3.0, 3.0]];

/// Numbers to start from.
const START: Genes<4> = [9.0, -4.0, 0.1, 3.0];

/// Returns how far numbers are from the best ones, of which the third is outside its limits.
fn cost(genes: &Genes<4>) -> f64 {
    let best = [2.0, 1.0, 7.0, 0.0];
    let gaps = genes.iter().zip(best);
    gaps.map(|(gene, best)| (gene - best).whole_power(2)).sum()
}

/// The search finds the best numbers inside the limits, keeps the fixed one, and does the same
/// each time.
#[test]
fn searches_find_the_best_numbers() {
    let run = || search(&[START], &LIMITS, SIZE, |genes, _| [cost(genes); 2]);
    let found = run();
    assert_eq!(found, run());
    assert_eq!(found.len(), SIZE.people);
    for (gene, expected) in found[0].iter().zip([2.0, 1.0, 1.0, 3.0]) {
        assert!((gene - expected).abs() < 0.01, "{:?}", found[0]);
    }
    for (gene, [low, high]) in found.iter().flat_map(|genes| genes.iter().zip(LIMITS)) {
        assert!((low..=high).contains(gene), "{gene}");
    }
}

/// Without any generation, the numbers to start from are among the people.
#[test]
fn searches_begin_with_the_start() {
    let size = Size {
        generations: 0,
        ..SIZE
    };
    let found = search(&[START], &LIMITS, size, |genes, _| [cost(genes); 2]);
    assert!(found.contains(&START));
}

/// A search ends after some generations without a gain, and begins with all starts.
#[test]
fn searches_end_without_a_gain() {
    let best = [2.0, 1.0, 1.0, 3.0];
    let judged = AtomicUsize::new(0);
    let judge = |genes: &Genes<4>, _| {
        judged.fetch_add(1, Ordering::Relaxed);
        [cost(genes); 2]
    };
    let size = Size {
        patience: 5.0 / cost(&best),
        reachable: cost(&best) / 2.0,
        ..SIZE
    };
    let found = search(&[START, best], &LIMITS, size, judge);
    assert_eq!(found[0], best);
    assert_eq!(judged.into_inner(), 4 * size.people);
}

/// Somebody who is hopeless after the first part of the test never replaces a parent.
#[test]
fn hopeless_people_are_left_out() {
    let judge = |genes: &Genes<4>, highest: f64| {
        let cost = cost(genes);
        [cost, if cost > highest { f64::INFINITY } else { cost }]
    };
    let found = search(&[START], &LIMITS, SIZE, judge);
    assert!(cost(&found[0]) < 45.1, "{:?}", found[0]);
}
