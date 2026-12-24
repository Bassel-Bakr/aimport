//! Tests for recorded movement.

use super::*;
use contracts::scenario::profiles::Half;

/// Returns a pattern whose recording goes left, back, and nowhere, for 1 s, 2 s and 3 s, and plays some of these
/// steps in a row.
fn pattern(run: usize) -> Pattern {
    let step = |sideways, forward, time| Step {
        sideways,
        forward,
        time,
    };
    let steps = vec![
        step(Some(Half::There), None, 1.0),
        step(None, Some(Half::Back), 2.0),
        step(None, None, 3.0),
    ];
    Pattern {
        recording: Some(Recording { steps, run }),
        ..Pattern::default()
    }
}

/// Returns where a character goes at some times: to the left and ahead.
fn ways(pattern: &Pattern, times: &[f64]) -> Vec<[f64; 2]> {
    let mut dice = Dice(1);
    let [mut sides, mut ahead] = [(); 2].map(|()| Own::new(None, None, &mut dice));
    let mut tape = Tape::of(Some(pattern), 0.0).expect("it has a recording");
    let ways = times.iter().map(|now| {
        tape.steer(*now, [&mut sides, &mut ahead], &mut dice);
        [sides.way(*now), ahead.way(*now)]
    });
    ways.collect()
}

/// All steps in a row begin at their times, and then they start anew.
#[test]
fn steps_follow_each_other() {
    let found = ways(&pattern(3), &[0.0, 0.9, 1.0, 2.9, 3.0, 5.9, 6.0]);
    let [left, back, none] = [[1.0, 0.0], [0.0, -1.0], [0.0, 0.0]];
    assert_eq!(found, [left, left, back, back, none, none, left]);
}

/// With fewer steps in a row, a recording goes on at random places, so each step comes at some time.
#[test]
fn places_are_random() {
    let times: Vec<_> = (0..200).map(f64::from).collect();
    let found = ways(&pattern(1), &times);
    for way in [[1.0, 0.0], [0.0, -1.0], [0.0, 0.0]] {
        assert!(found.contains(&way), "{way:?} never comes");
    }
}

/// A pattern without a recording has nothing to repeat.
#[test]
fn other_patterns_have_no_tape() {
    assert!(Tape::of(Some(&Pattern::default()), 0.0).is_none());
    assert!(Tape::of(None, 0.0).is_none());
}
