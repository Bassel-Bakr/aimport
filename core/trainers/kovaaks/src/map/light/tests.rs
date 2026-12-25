//! Tests for the light of the game.

use super::*;

/// A corner that faces so that the light has an angle has this angle again. Others have none.
#[test]
fn directions_have_their_angle() {
    for wanted in [0.0, 37.5, 90.0, 135.0] {
        let found = angle(way(wanted)).expect("it faces the sun");
        assert!((found - wanted).abs() < 0.1, "{found} instead of {wanted}");
    }
    assert_eq!(angle(Point::new(1.0, 0.0, 0.0)), None);
    assert_eq!(angle(Point::new(0.0, 1.0, 0.0)), None);
}

/// Colours of the pictures that were measured in the game, with the light of their corners.
#[test]
fn colours_look_as_in_the_game() {
    let measured = [
        ([255, 244, 232], 84.0, [210, 207, 209]),
        ([178, 229, 232], 84.0, [170, 198, 207]),
        ([135, 213, 197], 66.0, [90, 155, 158]),
        ([119, 152, 131], 48.0, [27, 44, 46]),
    ];
    for (tint, angle, wanted) in measured {
        let found = seen(tint, angle);
        let is_near = found
            .iter()
            .zip(wanted)
            .all(|(a, b): (_, u8)| a.abs_diff(b) < 9);
        assert!(is_near, "{found:?} instead of {wanted:?}");
    }
}

/// More light never makes a colour darker.
#[test]
fn colours_get_brighter_towards_the_sun() {
    let all: Vec<_> = (40..=135)
        .map(|it| seen([200, 120, 60], f64::from(it)))
        .collect();
    let rises = |pair: &[[u8; 3]]| pair[0].iter().zip(pair[1]).all(|(a, b)| *a <= b);
    assert!(all.windows(2).all(rises), "{all:?}");
}
