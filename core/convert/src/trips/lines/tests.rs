//! Tests for lines on which bots go to and fro.

use super::*;
use geometry::maths::Maths;

/// Seconds of a step of the trips here.
const STEP: f64 = 1.0 / 30.0;

/// Seconds between two looks of the source here.
const LOOK: f64 = 0.1;

/// Returns a trip of so many seconds.
fn trip(time: f64, place: impl Fn(f64) -> Point) -> Trip {
    let count = (time / STEP) as usize;
    Trip {
        places: (0..count).map(|step| place(step as f64 * STEP)).collect(),
        step: STEP,
        loose: 2.0 * LOOK,
        look: LOOK,
        begin: 0.5,
    }
}

/// Returns how far a bot is from the middle of its line that begins there, goes to the far end first, and needs 2 s for each way of 2.
fn away(time: f64) -> f64 {
    let round = (time + 1.0).rem_euclid(4.0);
    if round < 2.0 {
        round - 1.0
    } else {
        3.0 - round
    }
}

/// A bot that goes to and fro from the middle of its line has both ends, the first of them first, and the times of its turns.
#[test]
fn ways_to_and_fro_are_lines() {
    let middle = Point::new(2000.0, 100.0, 900.0);
    let half = Point::new(0.0, 600.0, 800.0);
    let found = line(&trip(30.0, |time| middle + half * away(time))).expect("it is a line");
    let near = |one: Point, other: Point, most: f64| (one - other).length() <= most;
    let sampled = 1000.0 * STEP;
    assert_eq!(found.start, middle);
    assert!(near(found.ends[0], middle + half, sampled), "{found:?}");
    assert!(near(found.ends[1], middle - half, sampled), "{found:?}");
    assert!((found.first - 1.5).abs() < STEP, "{found:?}");
    assert!((found.time - 2.0).abs() < STEP / 10.0, "{found:?}");
    assert!((found.speed - 1000.0).abs() < 1.0, "{found:?}");
}

/// A bot whose ways are not equally long, one that goes round, and one that never turns around go along no such line.
#[test]
fn other_ways_are_no_lines() {
    let ahead = Point::new(0.0, 600.0, 800.0);
    let uneven = trip(30.0, |time| {
        let long = if (time / 8.0).fract() < 0.5 { 1.0 } else { 1.5 };
        ahead * (away(time) * long)
    });
    let round = trip(30.0, |time| {
        Point::new(0.0, time.cosine() * 900.0, time.sine() * 900.0)
    });
    let straight = trip(30.0, |time| ahead * time);
    let resting = trip(30.0, |_| ahead);
    for (index, trip) in [uneven, round, straight, resting].iter().enumerate() {
        assert_eq!(line(trip), None, "{index}");
    }
}

/// The source may turn around a look earlier or later, so ways that differ by less than that still are a line.
#[test]
fn loose_turns_still_are_a_line() {
    let ahead = Point::new(0.0, 600.0, 800.0);
    let loose = trip(30.0, |time| {
        let long = if (time / 8.0).fract() < 0.5 {
            1.0
        } else {
            1.0 + LOOK
        };
        ahead * (away(time) * long)
    });
    assert!(line(&loose).is_some());
}
