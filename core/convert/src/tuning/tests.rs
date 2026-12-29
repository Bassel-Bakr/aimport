//! Tests for how the ways of bots in two games are compared.

use super::*;
use contracts::scenario::Sourced;
use contracts::scenario::profiles::{Flight, Pattern, Range, Swing};
use physics::heights::pushed::samples::sphere;

/// Returns what a run tells about a bot that swings ahead and back around a distance with this speed, and goes to its sides with another one.
fn swinging(speed: f64, side: f64) -> Vec<Trace> {
    let mut trace = Trace::default();
    let rate = 60.0;
    let place = |step: usize| {
        let phase = step as f64 / rate;
        [1600.0 + speed * phase.sin(), side * phase, 0.0]
    };
    (0..600).for_each(|step| trace.add([place(step), place(step + 1)], rate));
    vec![trace]
}

/// Returns four runs of a bot that swings with this speed.
fn four(speed: f64) -> Runs {
    (0..4).map(|_| swinging(speed, 300.0)).collect()
}

/// A bot gets other settings if it then swings more like in the source, and not if that makes it much faster than there. If both are the same, nothing changes.
#[test]
fn settings_count_if_they_are_closer() {
    CONVERT.load();
    for (source, plain, new, expected) in [
        (700.0, 350.0, 720.0, true),
        (400.0, 390.0, 800.0, false),
        (500.0, 400.0, 400.0, false),
    ] {
        let [source, plain, new] = [source, plain, new].map(|speed| [four(speed)]);
        assert_eq!(is_closer(0, [&source, &plain, &new]), expected);
    }
}

/// Settings that are better on average only count if they are not worse at any frame rate.
#[test]
fn settings_count_if_no_frame_rate_loses() {
    CONVERT.load();
    let source = [700.0, 700.0].map(four);
    let plain = [350.0, 690.0].map(four);
    for (new, expected) in [([690.0, 690.0], true), ([690.0, 550.0], false)] {
        let new = new.map(four);
        assert!(distance(0, &source, &new) < distance(0, &source, &plain));
        assert_eq!(is_closer(0, [&source, &plain, &new]), expected);
    }
}

/// If a bot is as close to the source as chance lets anything be, nothing is tried.
#[test]
fn nothing_is_tried_for_bots_that_are_close_enough() {
    CONVERT.load();
    let runs = |speeds: [f64; 2]| -> Runs { speeds.map(|speed| swinging(speed, 300.0)).into() };
    for (source, plain, expected) in [
        ([700.0, 700.0], [350.0, 350.0], true),
        ([500.0, 700.0], [550.0, 650.0], false),
    ] {
        let [source, plain] = [source, plain].map(|speeds| [runs(speeds)]);
        assert_eq!(is_off(0, &source, &plain), expected);
    }
}

/// Nothing pushes a bot back that never leaves its distance, so nothing is chosen for it. That is so for one with a distance as large as the whole map.
#[test]
fn only_bots_that_leave_their_distance_are_pushed_back() {
    CONVERT.load();
    let trace = Trace::join(swinging(200.0, 0.0).iter());
    for (min, max, expected) in [
        (0.0, 100_000.0, false),
        (1300.0, 1900.0, false),
        (1300.0, 1700.0, true),
        (1500.0, 1900.0, true),
    ] {
        let mut bot = sphere();
        bot.patterns = vec![Sourced::unsourced(Pattern {
            distance: Some(Range::new(min, max)),
            ..Pattern::default()
        })];
        assert_eq!(leaves(&bot, &trace), expected, "{min} to {max}");
    }
}

/// Only for a bot that flies up and down by its own times, all strengths of its brakes are tried with which it could wait at a floor and a ceiling.
#[test]
fn flying_bots_may_wait_at_floors_and_ceilings() {
    CONVERT.load();
    let mut bot = sphere();
    bot.character.movement.flight = Some(Flight::default());
    let mut pattern = Pattern::default();
    let tries = |bot: &Bot| Step::Waits.tries(bot, Tuning::default()).len();
    bot.patterns = vec![Sourced::unsourced(pattern.clone())];
    assert_eq!(tries(&bot), 0);
    pattern.upward = Some(Swing::default());
    bot.patterns = vec![Sourced::unsourced(pattern)];
    assert_eq!(tries(&bot), CONVERT.tuning.waits.len());
    bot.character.movement.flight = None;
    assert_eq!(tries(&bot), 0);
}
