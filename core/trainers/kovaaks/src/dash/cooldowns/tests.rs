//! Tests for cooldowns.

use crate::dash::cooldowns::Entry;
use crate::dash::cooldowns::order;
use crate::dash::cooldowns::play;
use contracts::model::profiles::Range;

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

/// Two profiles whose cooldowns are over just before the other one ends take turns.
#[test]
fn long_cooldowns_make_an_order() {
    let entries = [entry(1.0, 10.0, 14.0, 10.0); 2];
    assert_eq!(order(&play(&entries), 2), Some(vec![0, 1]));
    let free = [entry(1.0, 10.0, 14.0, 0.0); 2];
    assert_eq!(order(&play(&free), 2), None);
}

/// A profile with a cooldown comes less often, one without comes by its weight, and if all have
/// to wait, the cooldowns do not count.
#[test]
fn cooldowns_make_profiles_rare() {
    let other = entry(1.0, 1.0, 1.0, 0.0);
    let free = first_share(&[other, other]);
    assert!((free - 0.5).abs() < 0.02, "{free}");
    let once = first_share(&[entry(1.0, 1.0, 1.0, 0.5), other]);
    assert!((once - 1.0 / 3.0).abs() < 0.02, "{once}");
    let twice = first_share(&[entry(1.0, 1.0, 1.0, 1.5), other]);
    assert!((twice - 0.25).abs() < 0.02, "{twice}");
    let all = first_share(&[entry(3.0, 1.0, 1.0, 100.0), entry(1.0, 1.0, 1.0, 100.0)]);
    assert!((all - 0.75).abs() < 0.02, "{all}");
}

/// A profile without a weight never comes, even if all others have to wait.
#[test]
fn profiles_without_a_weight_never_come() {
    let entries = [entry(0.0, 1.0, 1.0, 0.0), entry(1.0, 1.0, 1.0, 9.0)];
    assert_eq!(first_share(&entries), 0.0);
}
