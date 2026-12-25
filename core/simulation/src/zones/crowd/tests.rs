//! Tests for bodies that block each other.

use super::*;
use crate::samples::runner;
use physics::walking::distance;

/// Returns how far a ball with a radius of 50 cm can get to the one at the origin along the x axis, from a height.
fn reach(height: f64) -> Option<f64> {
    let hitbox = runner().character.hitbox;
    let other = Blocker::new(&hitbox, Point::new(500.0, 0.0, height));
    let wall = Blocker::new(&hitbox, Point::default()).wall_for(&other)?;
    Some(500.0 - distance(&[wall], [500.0, 0.0]).0 + 50.0)
}

/// Two balls stop each other where they touch, and one that is high enough passes above.
#[test]
fn balls_block_each_other() {
    assert_eq!(reach(0.0), Some(100.0));
    assert!((reach(60.0).expect("they touch") - 80.0).abs() < 1e-9);
    assert_eq!(reach(100.0), None);
}

/// Bodies that are in each other do not block each other.
#[test]
fn bodies_get_out_of_each_other() {
    let hitbox = runner().character.hitbox;
    let [one, other] = [0.0, 60.0].map(|x| Blocker::new(&hitbox, Point::new(x, 0.0, 0.0)));
    assert_eq!(one.wall_for(&other), None);
}
