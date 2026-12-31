//! Tests for how the view goes back after shots.

use super::*;
use crate::samples::RATES;
use crate::stage::containers::Ease;
use crate::stage::firearms::Back;
use crate::zones::glide::{Curve, Form, Side};

/// Returns a recoil that goes back for a time.
fn recoil(time: f64) -> Recoil {
    Recoil {
        is_on: true,
        is_split: false,
        places: Vec::new(),
        kick: Kick::Random([[0.0; 2]; 2]),
        scales: [[1.0; 2]; 2],
        rate: 1.0,
        ease: Ease::Even,
        back: Some(Back {
            pause: 0.0,
            rate: f64::from(1.0 / time as f32),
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

/// Both time lines send an update as they begin (`AB_C_Trainer` 41151, 25574, 0x143073010). With a power of 0, that already turns the view by the whole way, and with any other one by nothing. A power below 0
/// has no number at the begin.
#[test]
fn a_power_of_nothing_turns_the_view_at_once() {
    for (power, share) in [(0.0, 1.0), (2.0, 0.0), (-1.0, 0.0)] {
        let ease = Ease::Curved(Curve::Eased(Form::Power(power), Side::Start));
        let mut recoil = recoil(1.0);
        recoil.kick = Kick::Random([[1.0; 2], [2.0; 2]]);
        recoil.ease = ease;
        recoil.back = recoil.back.map(|back| Back { ease, ..back });
        let mut shake = Shake::new(&recoil);
        shake.point = 3;
        shake.kick(&recoil, [0; 2], &mut Dice(1));
        let whole = [share, 2.0 * share];
        assert_eq!([shake.lead(), shake.debt], [whole; 2], "{power}");
        assert_eq!(shake.turn(), whole, "{power}");
        shake.rise.stop();
        (shake.debt, shake.lead) = ([1.0, 2.0], [1.0, 2.0]);
        shake.next.begin_anew(0.0);
        shake.wait(&recoil, 0.1);
        let rest = [1.0 - share, 2.0 * (1.0 - share)];
        assert_eq!([shake.lead(), shake.debt], [rest; 2], "{power}");
        assert_eq!((shake.turn(), shake.point), (whole.map(|way| -way), 3));
    }
}

/// The rate of a turn is `RecoilSpeed` times 5 in 32 bits (`UpdateCharacter` 9814 in `AB_C_Trainer`), and not one that comes out of a time. So some turns take one frame more at 144 frames a second.
#[test]
fn turns_have_the_frames_of_the_game() {
    for (speed, expected) in [(2.4_f32, 13), (4.8, 7), (9.6, 4)] {
        let mut reel = Reel::new(1.0);
        reel.run_at(f64::from(speed * 5.0));
        reel.play_from_start();
        let is_over = |_: &usize| {
            let shown = reel.step(1.0 / 144.0);
            shown.is_none_or(|shown| shown.ended.is_some())
        };
        assert_eq!((1..100).find(is_over), Some(expected), "{speed}");
    }
}
