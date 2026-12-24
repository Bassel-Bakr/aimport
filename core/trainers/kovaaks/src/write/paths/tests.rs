//! Tests for the paths of a new map.

use super::*;

/// Points on straight stretches are left out, and corners stay.
#[test]
fn only_bends_get_waypoints() {
    let side = |index: f64| {
        [
            Point::new(0.0, index * 10.0, 0.0),
            Point::new(0.0, 100.0, index * 10.0),
        ]
    };
    let mut points = Vec::new();
    for index in 0..10 {
        points.push(side(f64::from(index))[0]);
    }
    for index in 0..10 {
        points.push(side(f64::from(index))[1]);
    }
    points.push(Point::new(0.0, 50.0, 51.0));
    let found = waypoints(&points);
    let expected = [
        Point::new(0.0, 0.0, 0.0),
        Point::new(0.0, 100.0, 0.0),
        Point::new(0.0, 100.0, 90.0),
    ];
    assert_eq!(found[..3], expected);
    assert_eq!(found.len(), 4);
}

/// A point just off a straight stretch is left out.
#[test]
fn small_bends_are_left_out() {
    let points = [
        Point::new(0.0, 0.0, 0.0),
        Point::new(0.0, 50.0, 1.0),
        Point::new(0.0, 100.0, 0.0),
        Point::new(0.0, 100.0, 100.0),
    ];
    assert_eq!(waypoints(&points).len(), 3);
}
