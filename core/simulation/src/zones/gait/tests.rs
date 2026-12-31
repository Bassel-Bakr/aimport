//! Tests for what the settings of a bot of Aimbeast lead to.

use super::*;

/// Returns the profile that the game draws with a random number, line by line as `Load Bot Config` 16799 to 18334 in `AB_M_BOT`, and whether that number is so close to the end of a range that its
/// rounding decides.
fn drawn(weights: &[f64], roll: f64) -> (usize, bool) {
    let (mut begins, mut ends) = (Vec::new(), Vec::<f32>::new());
    for weight in weights {
        let begin = ends.last().copied().unwrap_or(0.0);
        begins.push(begin);
        ends.push(*weight as f32 + begin);
    }
    let drawn = roll as f32 * ends.last().copied().unwrap_or(0.0);
    let mut chosen = 0;
    for (index, begin) in begins.iter().enumerate() {
        let first = begins.iter().position(|other| other == begin);
        let end = ends[first.expect("it is there itself")];
        if drawn >= *begin && drawn <= end {
            chosen = index;
        }
    }
    let ends = begins.iter().chain(&ends);
    let is_close = ends
        .into_iter()
        .any(|end| (end - drawn).abs() < 1e-5 && drawn != 0.0);
    (chosen, is_close)
}

/// Chance draws the same profile as in the game, also with weights of 0 and below: the end of a range is found by where that begins, both ends count, and the last one wins.
#[test]
fn profiles_have_the_weights_of_the_game() {
    let mut chance = Dice(3);
    let mut below = 0;
    for seed in 0..5000 {
        let count = 2 + chance.pick(9);
        let weights: Vec<_> = (0..count)
            .map(|_| (chance.pick(14) as f64 - 4.0) / 4.0)
            .collect();
        let (expected, is_close) = drawn(&weights, Dice(seed).roll());
        if is_close {
            continue;
        }
        below += usize::from(weights.iter().any(|weight| *weight < 0.0));
        let profiles = Profiles {
            weights: weights.clone().into(),
            draws_first: true,
            ..Profiles::default()
        };
        assert_eq!(profiles.first(&mut Dice(seed)), expected, "{weights:?}");
    }
    assert!(below > 1000, "{below}");
}

/// Only a fall brakes. A limit below 0 leads a falling bot up, evenly or at once, and one that rises keeps its speed (`Check & Limit Terminal Velocity` 82 to 392 in `AB_M_BOT`, 0x14129468e).
#[test]
fn falls_brake_like_in_the_game() {
    let slow = |[limit, share]: [f64; 2], speed: f64| {
        let brake = FallBrake {
            speed: limit,
            pace: Following { share, close: 1e-8 },
        };
        brake.slow(speed, 0.125)
    };
    assert_eq!(slow([300.0, 2.0], -700.0), -600.0);
    assert_eq!(slow([-300.0, 2.0], -100.0), 0.0);
    assert_eq!(slow([-300.0, 0.0], -100.0), 300.0);
    assert_eq!(slow([-300.0, 2.0], 100.0), 100.0);
    assert_eq!(slow([300.0, 2.0], -200.0), -200.0);
    assert_eq!(slow([300.0, 2.0], f64::from(-300.000_06_f32)), -300.0);
}
