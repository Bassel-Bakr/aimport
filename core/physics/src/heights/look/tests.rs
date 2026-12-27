//! Tests for look.

use super::{Look, Scales};
use crate::PHYSICS;

/// A room of 1000 cm.
const SCALES: Scales = Scales {
    room: 1000.0,
    speed: 1000.0,
    time: 20.0,
};

/// Returns a run that goes up and down between two heights, in so many steps each way.
fn zigzag([low, high]: [f64; 2], steps: usize) -> Vec<f32> {
    let heights = (0..PHYSICS.clock.length).map(|index| {
        let place = index % (2 * steps);
        let share = place.min(2 * steps - place) as f64 / steps as f64;
        (low + (high - low) * share) as f32
    });
    heights.collect()
}

/// Looks at a pattern in a room of 1000 cm.
fn look(pattern: &[f32]) -> Look {
    Look::new(pattern, [0.0, 1000.0], &SCALES)
}

/// A bot that goes up and down by 500 cm in 2 s has that speed, way and time, and is never near
/// an edge.
#[test]
fn looks_have_the_moves_of_the_pattern() {
    let found = look(&zigzag([200.0, 700.0], 10));
    for (found, expected) in found.means.iter().zip([250.0, 500.0, 2.0]) {
        assert!((found - expected).abs() < 1e-3, "{found} {expected}");
    }
    assert_eq!(found.places[..2], [0.0; 2]);
}

/// The time near the floor, near the ceiling and in the lower half is counted.
#[test]
fn looks_have_the_time_at_each_place() {
    let runs = [10.0, 400.0, 400.0, 990.0].map(|height| vec![height; PHYSICS.clock.length]);
    assert_eq!(look(&runs.concat()).places, [0.25, 0.25, 0.75]);
}

/// Small moves do not end a larger one.
#[test]
fn small_moves_do_not_count() {
    let mut pattern = zigzag([200.0, 700.0], 10);
    pattern.iter_mut().skip(5).step_by(10).for_each(|height| {
        *height -= 60.0;
    });
    assert_eq!(look(&pattern).means[2], 2.0);
}

/// The same pattern has no gap to itself, and one that is farther away has a larger one.
#[test]
fn gaps_grow_with_the_difference() {
    let source = look(&zigzag([200.0, 700.0], 10));
    let gap = |heights, steps| look(&zigzag(heights, steps)).gap(&source, &SCALES);
    assert_eq!(gap([200.0, 700.0], 10), 0.0);
    let higher = [gap([250.0, 750.0], 10), gap([400.0, 900.0], 10)];
    assert!(higher[0] > 0.0 && higher[1] > higher[0], "{higher:?}");
    let slower = [gap([200.0, 700.0], 12), gap([200.0, 700.0], 20)];
    assert!(slower[0] > 0.0 && slower[1] > slower[0], "{slower:?}");
}
