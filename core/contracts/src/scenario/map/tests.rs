//! Tests for the places of a map.

use super::*;

/// A box also fits in one that is turned another way, whichever of them is turned.
#[test]
fn boxes_fit_in_turned_ones() {
    let size = Point::new(100.0, 20.0, 5.0);
    let turns = [0.0, 90.0].map(|yaw| Rotation::from_degrees(0.0, 0.0, yaw));
    for (own, other) in [(turns[0], turns[1]), (turns[1], turns[0])] {
        let area = Area {
            turn: own,
            size,
            ..Area::default()
        };
        let found = area.size_along(other);
        assert!((found - Point::new(20.0, 100.0, 5.0)).length() < 1e-9);
        assert!((area.size_along(own) - size).length() < 1e-9);
    }
}
