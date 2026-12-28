//! Tests for the spawn points of the bots.

use super::*;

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

/// Bots that pass through each other meet at a point in the other game if their radius does not reach the bodies or no point is left
/// (0x141068ac0 and 0x141064600 of 3.9.16), and otherwise keep apart. Bots that block each other always do.
#[test]
fn bots_may_meet() {
    let place = |x| Spawn {
        position: Point::new(x, 0.0, 0.0),
        ..Spawn::default()
    };
    let points = Points {
        all: [0.0, 500.0, 1000.0].map(place).to_vec(),
        groups: vec![1; 3],
        ..Points::default()
    };
    for (count, room, nothing) in [
        (2, (0.0, true), true),
        (2, (0.0, false), false),
        (2, (100.0, true), false),
        (4, (100.0, true), true),
        (4, (100.0, false), false),
    ] {
        let found = blocked(&points, count, None, room, 0.0, &mut Vec::new());
        assert_eq!(found.nothing, nothing, "{count}, {room:?}");
    }
}
