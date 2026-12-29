//! Tests for the search for turns at walls.

use super::*;

/// Returns a choice with a range, and with its own times or others.
fn choice(range: f64, has_times: bool) -> Choice {
    Choice {
        gait: 0,
        ranges: [range, 0.0],
        sideways: has_times.then(Swing::default),
    }
}

/// The smallest gap decides. Within what chance does, the own times and then the range that is nearest to a touch come first.
#[test]
fn ties_go_to_the_rules_of_the_source() {
    let choices = [
        choice(60.0, false),
        choice(10.0, true),
        choice(10.0, false),
        choice(0.0, false),
    ];
    let none = f64::INFINITY;
    for (gaps, chance, touch, expected) in [
        ([0.27, 0.5, 1.3, 1.4], 0.01, 10.0, Some(0)),
        ([0.27, 0.27, 0.28, 0.9], 0.02, 10.0, Some(2)),
        ([0.27, 0.27, 0.9, 0.9], 0.02, 10.0, Some(0)),
        ([0.27, 0.27, 0.28, 0.28], 0.02, 0.0, Some(3)),
        ([none, none, none, 0.4], none, 10.0, Some(3)),
        ([none; 4], 0.02, 10.0, None),
    ] {
        let found = nearest(&choices, &gaps, chance, touch);
        assert_eq!(
            found,
            expected.map(|index: usize| choices[index]),
            "{gaps:?}"
        );
    }
}

/// After a few runs, only the best choice goes on and the one that wins a tie with it. If all others are worse by more than chance, nobody has to play more.
#[test]
fn only_the_best_choices_go_on() {
    let choices = [
        choice(60.0, false),
        choice(10.0, true),
        choice(10.0, false),
        choice(0.0, false),
    ];
    let none = f64::INFINITY;
    for (gaps, spread, expected) in [
        ([0.2, 0.3, 0.4, 0.5], 0.05, &[0][..]),
        ([0.2, 0.3, 0.4, 0.5], 0.15, &[0, 1]),
        ([0.2, 0.3, 0.4, 0.5], 0.25, &[0, 2]),
        ([0.5, 0.3, 0.2, 0.25], 0.15, &[2, 3]),
        ([none; 4], 0.15, &[]),
    ] {
        let left = finalists(&choices, &gaps, spread, 10.0);
        assert_eq!(left, expected, "{gaps:?} {spread}");
    }
}
