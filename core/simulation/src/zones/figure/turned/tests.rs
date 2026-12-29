//! Tests for the turns that a character keeps.

use super::*;

/// What it keeps never counts for another angle, not even for one that is just as large, such as a zero with another sign.
#[test]
fn another_angle_gets_turns_of_its_own() {
    let turned = Turned::default();
    for front in [0.0, -0.0, 90.0, 90.0, 90.000_000_000_000_01, -270.0, 0.0] {
        let (own, new) = (turned.at(front), Turns::at(front));
        let bits = |turn: Rotation| [turn.x, turn.y, turn.z, turn.w].map(f64::to_bits);
        assert_eq!(bits(own.body), bits(new.body), "body at {front}");
        assert_eq!(bits(own.capsule), bits(new.capsule), "capsule at {front}");
        assert_eq!(
            own.way.map(f64::to_bits),
            new.way.map(f64::to_bits),
            "way at {front}"
        );
        for lean in [Lean::turned([10.0, 0.0]), Lean::turned([10.0, 5.0])] {
            let new = Rotation::from_axes(lean.axes(new.way));
            assert_eq!(
                bits(turned.leaning(front, lean)),
                bits(new),
                "{lean:?} at {front}"
            );
        }
    }
}
