//! Tests for the keys that bots hold.

use super::{Key, Place};
use crate::heights::dice::Dice;
use contracts::scenario::profiles::{Held, Range};

/// Returns a time that is always the same.
fn fixed(time: f64) -> Range {
    Range::new(time, time)
}

/// Returns at which of some moments after a start a bot holds a key.
fn held(key: &mut Key, place: Place, how: (Range, Held), start: f64, times: &[f64]) -> Vec<bool> {
    let mut dice = Dice(1);
    let mut frame = 0;
    let steps = times.iter().map(|time| {
        while f64::from(frame) * 0.01 <= *time {
            key.step(place, how, start + f64::from(frame) * 0.01, &mut dice);
            frame += 1;
        }
        key.is_down
    });
    steps.collect()
}

/// A bot that holds two keys in turns goes on with the other one if it lets go during the time of one or in the pause
/// after that.
#[test]
fn the_other_key_follows() {
    let how = (fixed(1.0), Held::InTurns { pause: fixed(0.5) });
    for (let_go, expected) in [
        (0.7, [false, false, true, false]),
        (1.2, [false, false, true, false]),
        (1.7, [true, false, false, true]),
        (2.7, [true, false, false, true]),
    ] {
        let mut key = Key::default();
        held(&mut key, Place::First, how, 0.0, &[let_go - 0.05]);
        key.restart(let_go);
        assert!(!key.is_down);
        let found = held(&mut key, Place::First, how, let_go, &[0.1, 1.2, 1.6, 3.1]);
        assert_eq!(found, expected);
    }
}

/// Exactly one of the two keys is down in each interval, and none in a pause.
#[test]
fn only_one_key_is_down() {
    let how = (fixed(1.0), Held::InTurns { pause: fixed(0.5) });
    let times = [0.0, 1.1, 1.6, 2.6, 3.1];
    let [first, second] =
        [Place::First, Place::Second].map(|it| held(&mut Key::default(), it, how, 0.0, &times));
    assert_eq!(first, [true, false, false, false, true]);
    assert_eq!(second, [false, false, true, false, false]);
}

/// A bot decides as often as its intervals say, however long the frames are, and only once if they have no time.
#[test]
fn every_interval_counts() {
    for (interval, frame, expected) in [
        (0.0125, 1.0 / 60.0, 800),
        (0.0125, 1.0 / 4000.0, 800),
        (0.3, 0.1, 34),
        (0.0, 1.0 / 60.0, 1),
    ] {
        let how = (fixed(interval), Held::ByChance(0.5));
        let (mut key, mut dice, mut count) = (Key::default(), Dice(1), 0_i32);
        for index in 0..(10.0 / frame) as usize {
            let mut before = (dice.0, 0);
            key.step(Place::First, how, index as f64 * frame, &mut dice);
            while before.0 != dice.0 {
                let mut next = Dice(before.0);
                next.roll();
                before = (next.0, before.1 + 1);
            }
            count += before.1;
        }
        let rolls = if interval > 0.0 { expected * 2 } else { 2 };
        assert!(count.abs_diff(rolls) <= 4, "{interval} {frame}: {count}");
    }
}

/// A key that was up for a moment between two frames counts as released.
#[test]
fn short_releases_count() {
    let how = (fixed(0.005), Held::InTurns { pause: fixed(0.0) });
    let mut key = Key::default();
    let ups = [0.0, 0.004, 0.0101, 0.0149, 0.0201]
        .map(|now| (key.step(Place::First, how, now, &mut Dice(1)), key.is_down));
    assert_eq!(
        ups,
        [
            (true, true),
            (false, true),
            (true, true),
            (false, true),
            (true, true)
        ]
    );
}

/// A dead bot goes on with its key.
#[test]
fn dead_bots_go_on() {
    let how = (fixed(1.0), Held::InTurns { pause: fixed(0.0) });
    let mut key = Key::default();
    key.idle(Place::First, how, 2.4, &mut Dice(1));
    let mut key = key.since(2.4);
    assert_eq!(
        held(&mut key, Place::First, how, 0.0, &[0.0, 0.5, 0.7, 1.7]),
        [true, true, false, true]
    );
}

/// A key that a bot lets go and presses again at the same moment was never up.
#[test]
fn keys_stay_down_at_a_new_start() {
    for (chance, was_up) in [(1.0, false), (0.0, true)] {
        let (mut key, mut dice) = (Key::default(), Dice(1));
        key.step(
            Place::First,
            (fixed(1.0), Held::ByChance(1.0)),
            0.0,
            &mut dice,
        );
        key.restart(0.5);
        let how = (fixed(1.0), Held::ByChance(chance));
        assert_eq!(key.step(Place::First, how, 0.5, &mut dice), was_up);
        assert_eq!(key.is_down, !was_up);
    }
}
