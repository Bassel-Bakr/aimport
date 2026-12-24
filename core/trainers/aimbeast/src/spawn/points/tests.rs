//! Tests for the spawn points of the bots.

use super::*;
use contracts::model::profiles::ClearView;

/// Points last if the other bots cannot block all of any group, wherever they
/// appear.
#[test]
fn points_last() {
    let place = |x| Spawn {
        position: Point::new(x, 0.0, 0.0),
        ..Spawn::default()
    };
    let mut points = Points {
        all: [0.0, 100.0, 200.0, 300.0, 400.0, 100.0].map(place).to_vec(),
        groups: vec![1, 1, 1, 1, 1, 2],
        ..Points::default()
    };
    assert!(points.last(1, 1000.0));
    assert!(!points.last(2, 0.0));
    points.groups = vec![1; 6];
    assert!(points.last(2, 100.0));
    assert!(!points.last(3, 100.0));
    assert!(!points.last(2, 400.0));
    assert!(points.last(3, 99.0));
    assert!(!points.last(i32::MAX, 0.0));
}

/// The player sees a wider part of the points that are farther away, but only within reach.
#[test]
fn the_view_is_wider_far_away() {
    let place = |x| Spawn {
        position: Point::new(x, 0.0, 0.0),
        ..Spawn::default()
    };
    let points = Points {
        all: [100.0, 300.0, 1000.0].map(place).to_vec(),
        groups: vec![1; 3],
        ..Points::default()
    };
    for (angle, reach, radius) in [
        (45.0, 300.0, 200.0),
        (45.0, 100.0, 100.0),
        (45.0, 99.0, 0.0),
        (90.0, 300.0, f64::INFINITY),
    ] {
        let found = points.seen_radius(ClearView { angle, reach }, Point::default());
        assert!(found == radius || (found - radius).abs() < 1e-9, "{found}");
    }
}
