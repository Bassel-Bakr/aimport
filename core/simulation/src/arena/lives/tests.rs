//! Tests of the lives of a character, against the code of the game.

use super::*;

/// A delay loses the length of each frame with numbers of 32 bits, and is over as soon as nothing is left (0x142d37680). The frames were worked out with these steps.
#[test]
fn delays_take_the_frames_of_the_game() {
    for (time, rate, expected) in [
        (0.2, 240.0, 49),
        (0.25, 240.0, 61),
        (0.3, 240.0, 73),
        (0.5, 240.0, 121),
        (1.0, 240.0, 241),
        (0.01, 100.0, 1),
    ] {
        let mut delay = Some(time);
        let beat = single(1.0 / rate);
        let frames = (1..).find(|_| count(&mut delay, beat));
        assert_eq!(frames, Some(expected), "{time} s at {rate}");
    }
}
