//! Tests for cooldowns.

use crate::movement::cooldowns::{Entry, draw, play};
use contracts::scenario::profiles::Range;
use physics::heights::dice::Dice;

/// Builds a movement profile that lasts from one time to another.
fn entry(weight: f64, min: f64, max: f64, cooldown: f64) -> Entry {
    Entry {
        weight,
        time: Range::new(min, max),
        cooldown,
    }
}

/// Returns the share of the changes to the first of several movement profiles.
fn first_share(entries: &[Entry]) -> f64 {
    let changes = play(entries);
    changes.iter().filter(|it| **it == 0).count() as f64 / changes.len() as f64
}

/// The game takes the place in the list of the profiles without a cooldown from the list of all. So the first of two comes
/// again and again, although it has one.
#[test]
fn the_first_of_two_with_cooldowns_repeats() {
    let changes = play(&[entry(1.0, 10.0, 14.0, 10.0); 2]);
    assert!(changes[1..].iter().all(|change| *change == 0));
}

/// The last profile with a cooldown comes less often, all without come by their weights, and if all have to wait, the
/// cooldowns do not count.
#[test]
fn cooldowns_make_profiles_rare() {
    let other = entry(1.0, 1.0, 1.0, 0.0);
    let free = first_share(&[other, other]);
    assert!((free - 0.5).abs() < 0.02, "{free}");
    let once = 1.0 - first_share(&[other, entry(1.0, 1.0, 1.0, 0.5)]);
    assert!((once - 1.0 / 3.0).abs() < 0.02, "{once}");
    let twice = 1.0 - first_share(&[other, entry(1.0, 1.0, 1.0, 1.5)]);
    assert!((twice - 0.25).abs() < 0.02, "{twice}");
    let mut dice = Dice(1);
    let both = [entry(3.0, 1.0, 1.0, 9.0), entry(1.0, 1.0, 1.0, 9.0)];
    let mut waiting = || draw(&both, &[1.0; 2], &mut dice);
    let all = (0..10_000).filter(|_| waiting() == Some(0)).count();
    assert!(all.abs_diff(7500) < 200, "{all}");
}

/// A bot keeps its profile if only those without a weight don't have to wait. Such a one still comes in place of one that
/// follows it.
#[test]
fn profiles_without_a_weight_can_come() {
    let keeps = [entry(0.0, 1.0, 1.0, 0.0), entry(1.0, 1.0, 1.0, 9.0)];
    assert_eq!(first_share(&keeps), 0.0);
    let (none, other) = (entry(0.0, 1.0, 1.0, 0.0), entry(1.0, 1.0, 1.0, 9.5));
    let changes = play(&[other, none, other]);
    assert!(changes.contains(&1));
}
