//! Tests for the order of all timers.

use super::*;

/// Returns the numbers of some timers in the order in which they end, if they are set one after the other in a frame, for these moments.
fn order<const N: usize>(ends: [f64; N]) -> [Option<Alarm>; N] {
    let mut alarms = Alarms::default();
    for (number, end) in ends.into_iter().enumerate() {
        alarms.note(Alarm::Gate(number), end);
    }
    alarms.timers.settle();
    alarms.timers.begin();
    assert_eq!(alarms.next(0.05), None);
    std::array::from_fn(|_| alarms.next(0.3))
}

/// Of timers that were set together for the same time, the first one ends first and then the last one, because that takes the place of the first one in the heap. One
/// that ends earlier rises above them, and moves them in the heap (0x143071620 and 0x143078ec0).
#[test]
fn timers_leave_a_heap() {
    assert_eq!(
        order([0.2; 3]),
        [0, 2, 1].map(|number| Some(Alarm::Gate(number)))
    );
    assert_eq!(
        order([0.2, 0.2, 0.2, 0.1]),
        [3, 1, 2, 0].map(|number| Some(Alarm::Gate(number)))
    );
}

/// A timer that ends just at the end of a frame only comes in the next one, and one that is set before the timers of a frame run only comes into the heap after them.
#[test]
fn timers_end_after_their_time() {
    let mut alarms = Alarms::default();
    alarms.note(Alarm::Delay, 0.2);
    assert_eq!(alarms.next(0.3), None);
    alarms.timers.settle();
    alarms.timers.begin();
    assert_eq!(alarms.next(0.2), None);
    assert_eq!(alarms.next(0.2 + SIMULATION.play.beat), Some(Alarm::Delay));
}
