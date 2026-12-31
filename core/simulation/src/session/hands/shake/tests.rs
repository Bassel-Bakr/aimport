//! Tests for how the view goes back after shots.

use super::*;
use crate::samples::RATES;
use crate::stage::containers::Ease;
use crate::stage::firearms::Back;

/// Returns a recoil that goes back for a time.
fn recoil(time: f64) -> Recoil {
    Recoil {
        is_on: true,
        is_split: false,
        places: Vec::new(),
        kick: Kick::Random([[0.0; 2]; 2]),
        scales: [[1.0; 2]; 2],
        time: 1.0,
        ease: Ease::Even,
        back: Some(Back {
            pause: 0.0,
            time,
            ease: Ease::Even,
        }),
    }
}

/// While the view goes back, the number of the point goes back with it: all but the fraction of `Lerp(point, 0, alpha)`, step by step with 32 bits (`AB_C_Trainer` 28270 to 28395).
#[test]
fn points_go_back_like_in_the_game() {
    let mut differs = 0;
    for (rate, time) in RATES
        .into_iter()
        .flat_map(|rate| [0.1, 0.2, 0.5].map(|time| (rate, time)))
    {
        for point in 1..40 {
            let recoil = recoil(time);
            let mut shake = Shake::new(&recoil);
            shake.point = point;
            shake.next.begin_anew(0.0);
            shake.wait(&recoil, 1.0 / rate);
            let (mut at, speed) = (0.0_f32, 1.0 / time as f32);
            for frame in 0..(time * rate) as usize {
                shake.begin();
                shake.step(&recoil, 1.0 / rate);
                at = (at + speed * (1.0 / rate) as f32).min(1.0);
                let first = point as f32;
                let way = 0.0 - first;
                let expected = (at * way + first).trunc() as i32;
                assert_eq!(
                    shake.point, expected,
                    "{point}, {frame}: {time} s at {rate}"
                );
                let long = f64::from(point) * (1.0 - f64::from(at));
                differs += usize::from(long.trunc() as i32 != expected);
            }
        }
    }
    assert!(differs > 0);
}
