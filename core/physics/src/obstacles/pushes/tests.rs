//! Tests of the numbers of the library of shapes.

use super::*;

/// Who walks up no slope at all can stand on a level block or not, by the rounding of its turn and of the size of its triangle. It is another one for a capsule than for a
/// line. All of these results come from the code of the game (0x142b5e400) and of its library (0x180107e10), which gave the same as this in 60,000 random cases each too.
#[test]
fn rounding_decides_what_is_level() {
    let corners = |long: f64| [[0.0, 0.0], [long, 0.0], [0.0, 1.0]];
    let large = [[100.0, 0.0], [0.0, 100.0], [-100.0, 0.0]];
    let (even, flat) = (Point::new(3.0, 3.0, 3.0), Point::new(15.0, 15.0, 1.0));
    let none = [0.0, 0.0, 0.0, 1.0];
    let askew = [
        4.768_370_2e-7,
        -2.384_179_5e-7,
        0.999_999_94,
        3.576_279_8e-7,
    ];
    let around = |degrees: f64| {
        let half = (degrees / 2.0).to_radians();
        [0.0, 0.0, half.sin() as f32, half.cos() as f32]
    };
    let below = 1.0_f32.next_down();
    let cases = [
        (large, none, even, [1.0, 1.0]),
        (large, askew, flat, [1.0, 1.0]),
        (large, around(35.0), even, [below, 1.0]),
        (large, around(40.0), flat, [below, 1.0]),
        (large, around(45.0), even, [1.000_000_4, 1.0]),
        (corners(41.0), none, even, [below, 1.0]),
        (corners(41.0), none, flat, [1.0, below]),
    ];
    for (corners, turn, scale, wanted) in cases {
        let at = Placement {
            position: Point::default(),
            rotation: Rotation::default(),
            scale,
        };
        let corners = corners.map(|[x, y]| Point::new(x, y, 100.0));
        let (frame, triangle) = (Frame::kept(&at, turn), Triangle::new(corners, [true; 3]));
        let rises = [frame.rise(&triangle), frame.rise_for_line(&triangle)];
        assert_eq!(
            rises.map(f32::to_bits),
            wanted.map(f32::to_bits),
            "{turn:?} {scale:?}: {rises:?}"
        );
    }
}
