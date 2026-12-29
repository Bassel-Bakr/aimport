//! Tests for targets that are away from their bodies.

use super::*;

/// A target that goes down, with its body or without it, is that much closer to the floor and farther from the ceiling.
#[test]
fn targets_fly_away_from_their_bodies() {
    let mut perch = Perch::new(100.0);
    perch.levels = [53.0, 603.0];
    let body = Point::new(1.0, 2.0, 3.0);
    assert_eq!(perch.middle(body, None), Point::new(1.0, 2.0, 103.0));
    assert_eq!(perch.room(body, None), [50.0, 500.0]);
    perch.raised -= 20.0;
    assert_eq!(perch.middle(body, None), Point::new(1.0, 2.0, 83.0));
    assert_eq!(perch.room(body, None), [30.0, 520.0]);
    let fallen = Point::new(1.0, 2.0, -7.0);
    assert_eq!(perch.room(fallen, None), [20.0, 530.0]);
}
