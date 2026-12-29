//! Tests for delays and timers.

use super::*;

/// The time of a frame.
const FRAME: f64 = 1.0 / 60.0;

/// Returns how many frames a delay takes.
fn frames(time: f64) -> usize {
    let mut delay = Delay::default();
    delay.begin(time);
    (1..100).find(|_| delay.pass(FRAME)).expect("it ends")
}

/// Rounding leaves a small rest after as many frames as the time has, so such a delay ends a frame later.
#[test]
fn delays_keep_small_rests() {
    assert_eq!([0.1, 1.0 / 15.0, 1.0 / 12.0].map(frames), [7, 5, 6]);
    assert_eq!(frames(0.0), 1);
}

/// A delay that waits does not begin again, and only one that begins anew does.
#[test]
fn delays_begin_once() {
    let mut delay = Delay::default();
    delay.begin(0.02);
    assert!(!delay.pass(FRAME));
    delay.begin(1.0);
    assert!(delay.pass(FRAME));
    assert!(!delay.pass(FRAME));
    delay.begin(0.02);
    delay.begin_anew(1.0);
    assert!(!delay.pass(FRAME) && !delay.pass(FRAME));
}

/// A timer of a tenth of a second comes in every sixth frame, and one that is faster than the frames several times in each.
#[test]
fn timers_come_evenly() {
    let (mut watch, mut slow, mut fast) = (Watch::default(), Timer::new(), Timer::new());
    slow.set(&watch, 0.1);
    fast.set(&watch, 0.005);
    let (mut last, mut count) = (0, 0);
    for frame in 1..=600 {
        watch.pass(FRAME);
        if let Some((_, times)) = slow.due(&watch) {
            assert_eq!((frame - last, times), (6, 1));
            last = frame;
            slow.go_on(times);
        }
        if let Some((_, times)) = fast.due(&watch) {
            count += times;
            fast.go_on(times);
        }
    }
    assert_eq!((last, count), (600, 2000));
}

/// A timer that is set or ended while it comes is another one.
#[test]
fn timers_have_numbers() {
    let (watch, mut timer) = (Watch::default(), Timer::new());
    timer.set(&watch, 0.1);
    let first = timer;
    timer.set(&watch, 0.1);
    assert_ne!(first, timer);
    timer.set(&watch, 0.0);
    assert!(!timer.runs());
}
