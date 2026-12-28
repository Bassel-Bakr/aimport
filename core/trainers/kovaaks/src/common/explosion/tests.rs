//! Compares explosions with the rule of the game.

use super::*;
use crate::file::kinds::WEAPON;

/// An explosion counts the distance to the middle of a body, and at most its radius. It reaches each body that it
/// touches (KovaaKs, `14108.c` L11215-11240).
#[test]
fn explosions_reach_bodies_that_they_touch() {
    let weapon = WEAPON.settings(
        [
            ("Radius", "300"),
            ("DamageAtCenter", "100"),
            ("DamageAtEdge", "25"),
        ]
        .into_iter(),
    );
    for (distance, body, expected) in [
        (0.0, 0.0, Some(100.0)),
        (150.0, 50.0, Some(62.5)),
        (300.0, 50.0, Some(25.0)),
        (349.0, 50.0, Some(25.0)),
        (351.0, 50.0, None),
        (301.0, 0.0, None),
    ] {
        assert_eq!(
            damage(&weapon, distance, body),
            expected,
            "{distance} {body}"
        );
    }
}
