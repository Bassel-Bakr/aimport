//! Tests for bots whose spawn points have paths of their own (docs/porting-followup.md, C-051).

use super::*;

/// Returns a way with a direction, whose first part is as long as this share.
fn way(along: [f64; 3], first: f64) -> Way {
    let [x, y, z] = along;
    Way {
        along: Point::new(x, y, z).unit(),
        length: 1000.0,
        time: 2.0,
        first,
        returns: true,
        fuzz: 1e-3,
    }
}

/// Ways with the same slope and first part belong to one kind, whatever their level direction is. Each spawn point looks so that its left is that direction.
#[test]
fn spawn_points_are_sorted_by_slope() {
    let area = Area::default();
    let ways = [
        way([0.0, 1.0, 1.0], 1.0),
        way([0.0, -1.0, 1.0], 1.0),
        way([1.0, 0.0, 1.0], 1.0),
        way([1.0, 0.0, 1.002], 1.0),
        way([0.0, 1.0, -1.0], 1.0),
        way([0.0, 1.0, 1.0], 0.5),
    ];
    let ways = ways.map(|way| (&area, way));
    let sorted = sort(&ways);
    let counts: Vec<_> = sorted.iter().map(|(_, areas)| areas.len()).collect();
    assert_eq!(counts, [3, 1, 1, 1]);
    for (place, wanted) in sorted[0]
        .1
        .iter()
        .zip([[0.0, 1.0], [0.0, -1.0], [1.0, 0.0]])
    {
        let left = place.rotation.axes()[1] * -1.0;
        assert!(
            (left.x - wanted[0]).abs() < 1e-9 && (left.y - wanted[1]).abs() < 1e-9,
            "{left:?}"
        );
    }
}
