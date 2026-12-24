//! Tests for the points for headshots.

use super::*;

/// Points for each hit and its damage add up to those of the source, and none of them is negative.
#[test]
fn points_follow_the_damage() {
    let cases = [
        ([5.0, 10.0], [5.0, 10.0], Some([0.0, 1.0])),
        ([1.0, 1.5], [10.0, 20.0], Some([0.5, 0.05])),
        ([1.0, 0.0], [1.0, 0.0], Some([0.0, 1.0])),
        ([1.0, 3.0], [5.0, 10.0], None),
        ([1.0, 0.0], [5.0, 10.0], None),
        ([1.0, 2.0], [5.0, 5.0], None),
    ];
    for (points, [body, head], expected) in cases {
        let split = by_damage(points, HitDamage { body, head });
        let expected = expected.map(|[per_hit, per_damage]| Split {
            per_hit,
            per_damage,
        });
        assert_eq!(split, expected, "{points:?} for {body} and {head}");
    }
}
