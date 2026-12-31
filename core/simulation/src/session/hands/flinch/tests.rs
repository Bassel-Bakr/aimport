//! Tests for how hits turn the view.

use super::*;
use crate::samples::RATES;

/// The time line of a hit is as long as its time, and each frame adds its length to where it is, with 32 bits. It ends beyond that time (`Aimpunch_TL_Template` in `AB_C_Trainer`, 0x143079cb0). So at
/// 60 frames per second a hit turns the view in 7 frames, and the first of them by a sixth of all.
#[test]
fn flinches_have_the_frames_of_the_game() {
    for rate in RATES {
        let (time, frame) = (0.1_f32, (1.0 / rate) as f32);
        let mut flinch = Flinch::new();
        flinch.hear([1.0, f64::from(time)]);
        let mut at = 0.0_f32;
        while at < time {
            at = (at + frame).min(time);
            assert!(flinch.step(1.0 / rate), "{rate}");
            assert_eq!(flinch.turn(), f64::from(at / time), "{at} at {rate}");
        }
        let is_exact = flinch.step(1.0 / rate);
        assert!(!flinch.step(1.0 / rate), "{is_exact} at {rate}");
    }
}
