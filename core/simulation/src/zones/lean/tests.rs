//! Tests of how far bodies look up or down.

use super::*;

/// Tells whether two directions are the same.
fn is_at(way: Point, [x, y, z]: [f64; 3]) {
    assert!((way - Point::new(x, y, z)).length() < 1e-9, "{way:?}");
}

/// A body that leans keeps its angle while it turns to the sides, and its keys ahead lose what leads up.
#[test]
fn bodies_lean_the_way_they_turn_to() {
    let lean = Lean::of(Rotation::from_degrees(0.0, 30.0, 45.0));
    let half = 0.75_f64.sqrt();
    is_at(lean.ahead([0.0, 1.0]), [0.0, half, 0.5]);
    is_at(lean.up([0.0, 1.0]), [0.0, -0.5, half]);
    let (keys, press) = lean.pressed([1.0, 0.0]);
    assert!(
        (keys[0] - half).abs() < 1e-9 && (press - half).abs() < 1e-9,
        "{keys:?} {press}"
    );
    assert_eq!(lean.pressed([1.0, 1.0]).1, 1.0);
}

/// Without a tilt, nothing changes.
#[test]
fn upright_bodies_stay_so() {
    let lean = Lean::of(Rotation::from_degrees(0.0, 0.0, 70.0));
    assert_eq!(lean, Lean::default());
    assert_eq!(lean.pressed([1.0, -1.0]), ([1.0, -1.0], 1.0));
}
