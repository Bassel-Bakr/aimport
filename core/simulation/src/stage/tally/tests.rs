//! Tests for the points of a run.

use super::*;

/// Points are rounded step by step as in the machine code: `cvtss2si(2 * points + 0.5) >> 1` (0x1431aa972 to 0x1431aa995 in Aimbeast). So the last number of 32 bits below a half is 1 already, and one that
/// does not fit is the lowest one.
#[test]
fn points_are_rounded_like_in_the_game() {
    let below = f64::from(0.5_f32.next_down());
    let cases = [
        (below, 1.0),
        (0.49, 0.0),
        (0.5, 1.0),
        (1.5, 2.0),
        (2.5, 3.0),
        (-0.5, 0.0),
        (-0.75, -1.0),
        (-1.5, -1.0),
        (100.0, 100.0),
        (3e9, -1_073_741_824.0),
    ];
    for (points, expected) in cases {
        assert_eq!(rounded(points), expected, "{points}");
    }
}

/// The points for bots get 32 bits before a distance is added, which has 32 bits too, but points for moves are whole and come before that (`T_HUD` 24298 to 24516).
#[test]
fn distances_come_after_the_rounding() {
    let distance = Gains::Distance {
        rate: 1.0,
        most: None,
    };
    let many = 16_777_217.0;
    assert_eq!(united(many, 1.0, &distance), 16_777_216.0);
    assert_eq!(united(many, 1.0, &Gains::Nothing), 16_777_218.0);
    assert_eq!(united(100.0, 0.5, &distance), 100.5);
}
