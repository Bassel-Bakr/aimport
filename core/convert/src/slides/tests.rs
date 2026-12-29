//! Tests for how the ways of bots without friction are compared.

use super::*;
use contracts::scenario::Sourced;
use contracts::scenario::profiles::{Pattern, Range};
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

/// A bot pushes on if it then swings about as fast as in the source, and does not if that makes it faster than there. If both are the same, nothing changes.
#[test]
fn bots_push_on_if_that_is_closer() {
    CONVERT.load();
    let runs = |speed: f64| -> Runs { (0..4).map(|_| swinging(speed, 300.0)).collect() };
    for (source, plain, new, expected) in [
        (700.0, 350.0, 720.0, true),
        (400.0, 390.0, 800.0, false),
        (500.0, 400.0, 400.0, false),
    ] {
        let [source, plain, new] = [source, plain, new].map(runs);
        let found = is_closer(0, [&source, &plain], Some(&new));
        assert_eq!(found, expected);
    }
}

/// If a bot that rests is as close to the source as chance lets anything be, no ends are tried.
#[test]
fn nothing_is_tried_for_bots_that_are_close_enough() {
    CONVERT.load();
    let runs = |speeds: [f64; 2]| -> Runs { speeds.map(|speed| swinging(speed, 300.0)).into() };
    for (source, plain, expected) in [
        ([700.0, 700.0], [350.0, 350.0], true),
        ([500.0, 700.0], [550.0, 650.0], false),
    ] {
        let [source, plain] = [source, plain].map(runs);
        assert_eq!(is_closer(0, [&source, &plain], None), expected);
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
