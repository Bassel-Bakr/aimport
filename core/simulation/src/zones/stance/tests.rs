//! Tests the way down and up with the curves of both games.

use super::Stance;
use contracts::scenario::profiles::{Crouching, Held, Lowering, Range};

/// Returns a bot that has a quarter of its speed and half of its height while it crouches.
fn crouching(lowering: Lowering) -> Crouching {
    Crouching {
        interval: Range::new(1.0, 1.0),
        held: Held::ByChance(0.5),
        speed: 0.25,
        acceleration: 2.0,
        height: 0.5,
        lowering,
    }
}

/// The curve `CrouchCurve` of KovaaKs is flat at both ends, 0 and 0.3 s, so a quarter of the time takes 5/32 of the way.
/// `FUN_141072160` takes the same share for the highest speed as `FUN_141065ef0` for the height.
#[test]
fn bots_go_down_slowly_at_first() {
    let how = crouching(Lowering {
        time: 0.3,
        is_smooth: true,
    });
    let mut stance = Stance::default();
    stance.step(Some(how), true, 1.0);
    assert_eq!([stance.speed(), stance.height(1.0)], [1.0; 2]);
    assert_eq!(stance.acceleration(), 2.0);
    stance.step(Some(how), true, 1.075);
    assert!((stance.speed() - (1.0 - 0.75 * 5.0 / 32.0)).abs() < 1e-9);
    assert!((stance.height(1.15) - 0.75).abs() < 1e-9);
    assert!((stance.height(1.3) - 0.5).abs() < 1e-9);
    assert!((stance.height(9.0) - 0.5).abs() < 1e-9);
}

/// `CrouchTL` of Aimbeast is a straight line of 0.05 s, and `Reverse` goes back from where the bot is.
#[test]
fn bots_go_back_from_where_they_are() {
    let how = crouching(Lowering {
        time: 0.05,
        is_smooth: false,
    });
    let mut stance = Stance::default();
    stance.step(Some(how), true, 0.0);
    stance.step(Some(how), false, 0.02);
    assert!((stance.height(0.02) - 0.8).abs() < 1e-9);
    assert!((stance.height(0.03) - 0.9).abs() < 1e-9);
    stance.step(None, true, 0.03);
    assert!((stance.speed() - 0.85).abs() < 1e-9);
    assert!((stance.height(0.04) - 1.0).abs() < 1e-9);
}

/// Without a time, a bot is down or up at once.
#[test]
fn bots_without_a_time_crouch_at_once() {
    let how = crouching(Lowering::default());
    let mut stance = Stance::default();
    stance.step(Some(how), true, 0.0);
    assert_eq!([stance.speed(), stance.height(0.0)], [0.25, 0.5]);
    stance.step(Some(how), false, 0.0);
    assert_eq!([stance.speed(), stance.height(0.0)], [1.0; 2]);
}
