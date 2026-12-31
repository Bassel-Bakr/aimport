//! Tests of the timers of KovaaKs, against the code of the game.

use super::*;

/// Lets a frame pass that ends at a moment, in which somebody does something with timers before these run, and returns which of them do.
fn frame(timers: &mut Timers, end: f64, notes: &[Entry]) -> Vec<Name> {
    timers.begin();
    timers.time = end;
    for note in notes {
        timers.note(timers.rounded(*note));
    }
    timers.shown = end;
    let mut ran = Vec::new();
    while let Some(name) = timers.next(end) {
        ran.push(name);
    }
    timers.settle();
    ran
}

/// Returns a note about a timer.
fn note(timer: usize, when: When) -> Entry {
    Entry {
        name: [0, timer],
        when,
    }
}

/// One that somebody sets for the next tick runs in the same frame if the timers of that have not run yet, because the clock still shows the end of the last one
/// (0x143049b40 and 0x143051140). Another one with a time counts from the end of the frame, and only ends once that is over.
#[test]
fn timers_for_the_next_tick_run_at_once() {
    let mut timers = Timers::default();
    assert!(frame(&mut timers, 0.5, &[]).is_empty());
    let both = [note(1, When::Soon), note(2, When::At(1.5))];
    assert_eq!(frame(&mut timers, 1.0, &both), [[0, 1]]);
    assert!(frame(&mut timers, 1.5, &[]).is_empty());
    assert_eq!(frame(&mut timers, 2.0, &[]), [[0, 2]]);
}
