//! Tests of soft changes, against the code of the game.

use super::*;

/// How many frames a soft change takes is up to the rounding to 32 bits after each frame (0x142a29220). The numbers were worked out with the steps of the game.
#[test]
fn changes_take_the_frames_of_the_game() {
    for (length, rate, expected) in [
        (0.05, 60.0, 3),
        (0.3, 60.0, 18),
        (0.5, 60.0, 30),
        (0.1, 240.0, 24),
        (0.5, 120.0, 61),
    ] {
        let frame = single(1.0 / rate);
        let mut fade = Fade::new(Easing::Cubic, [0.0, 1.0], 0.0, length);
        let frames = (1..).find(|_| {
            fade.step(frame);
            fade.is_over()
        });
        assert_eq!(frames, Some(expected), "{length} s at {rate}");
    }
}
