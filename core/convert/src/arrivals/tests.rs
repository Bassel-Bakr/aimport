//! Tests for bots that get to their single distance (docs/porting-followup.md, C-038).

use super::*;
use contracts::scenario::profiles::Range;

/// Returns a pattern that keeps a distance.
fn pattern(min: f64, max: f64) -> Pattern {
    Pattern {
        distance: Some(Range::new(min, max)),
        ..Pattern::default()
    }
}

/// A bot arrives if it was nearer and then farther away, or the other way around.
#[test]
fn bots_arrive_from_both_sides() {
    let single = pattern(2000.0, 2000.0);
    assert!(arrives(&single, &[vec![1500.0, 1900.0, 2010.0]]));
    assert!(arrives(&single, &[vec![2500.0, 2100.0, 1995.0]]));
    assert!(!arrives(&single, &[vec![1500.0, 1900.0, 1990.0]]));
    assert!(!arrives(&single, &[vec![2500.0, 2100.0]]));
}

/// Two bots on both sides of the distance do not get there.
#[test]
fn each_life_counts_alone() {
    let lives = [vec![1500.0, 1600.0], vec![2500.0, 2400.0]];
    assert!(!arrives(&pattern(2000.0, 2000.0), &lives));
}

/// A distance with room is no single one, and one of 0 is none.
#[test]
fn only_single_distances_count() {
    let way = [vec![500.0, 3000.0]];
    assert!(!arrives(&pattern(1000.0, 2000.0), &way));
    assert!(!arrives(&pattern(0.0, 0.0), &way));
}
