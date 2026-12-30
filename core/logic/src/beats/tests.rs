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

/// Returns in which frame of a game with so many per second a timer comes that is set at the end of another one, as its code does it (0x143078f43 to 0x143079108).
fn due(time: f64, rate: f64) -> usize {
    let (mut clock, frame) = (0.0_f64, (1.0 / rate) as f32);
    let mut is_over = |_: &usize| {
        clock += f64::from(frame);
        clock > f64::from(time as f32)
    };
    (1..100_000).find(&mut is_over).expect("it ends")
}

/// A time of whole frames is over with the last of them, but only if a frame is longer in 32 bits. One whose length has no rounding is not beyond the time then, and one of 0.01 s is
/// shorter.
#[test]
fn rounding_decides_about_the_last_frame() {
    let cases = [
        (0.2, 60.0, 12),
        (3.0, 60.0, 180),
        (0.5, 144.0, 72),
        (0.1, 144.0, 15),
        (0.2, 960.0, 192),
        (0.5, 128.0, 65),
        (0.5, 100.0, 51),
    ];
    for (time, rate, expected) in cases {
        assert_eq!(due(time, rate), expected, "{time} s at {rate}");
        let last = (expected - 1) as f64 / rate;
        let end = lasting(time, 1.0 / rate);
        assert!(end > last - 1e-10 && end < last + 1.0 / rate - 1e-10);
    }
}

/// The clock only moves as the timers run, so a timer keeps its whole time in the frame that has set it, and still has a frame more than it seems until those of a later one run
/// (0x1430715e0).
#[test]
fn clocks_stand_still_until_the_timers_run() {
    let frame = 1.0 / 60.0;
    let mut clock = Clock::new(frame);
    let whole = f64::from(0.2_f32);
    let after = |frames: f64| {
        let left = whole - frames * f64::from(frame as f32);
        f64::from(left as f32)
    };
    for begin in 0..1000 {
        let [before, end] = [begin, begin + 1].map(|count| f64::from(count) * frame);
        clock.begin_frame(end);
        assert_eq!([before, end].map(|now| clock.begins(now)), [end; 2]);
        let over = clock.begins(before) + clock.lasts(0.2);
        assert_eq!(
            [before, end].map(|now| clock.left(now, 0.2, over)),
            [whole; 2]
        );
        clock.go_on();
        assert_eq!(clock.left(end, 0.2, over), whole);
        let mut later = clock;
        for count in 1..=11 {
            let next = end + f64::from(count) * frame;
            later.begin_frame(next);
            let expected = after(f64::from(count) - 1.0);
            assert_eq!(later.left(next - frame, 0.2, over), expected);
            assert_eq!(later.left(next, 0.2, over), expected);
            later.go_on();
            assert_eq!(later.left(next, 0.2, over), after(f64::from(count)));
        }
    }
}
