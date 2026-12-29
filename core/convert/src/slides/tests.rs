//! Tests for how the ways of bots without friction are compared.

use super::*;

/// Returns what a run tells about a bot that swings ahead and back around a distance with this speed, and goes to its sides with another one.
fn swinging(speed: f64, side: f64) -> Vec<Trace> {
    let mut trace = Trace::default();
    let rate = 60.0;
    let place = |step: usize| {
        let phase = step as f64 / rate;
        [1600.0 + speed * phase.sin(), side * phase]
    };
    (0..600).for_each(|step| trace.add([place(step), place(step + 1)], rate));
    vec![trace]
}

/// A bot pushes on if it then swings about as fast as in the source, and does not if that makes it faster than there. If both are the same, nothing changes.
#[test]
fn bots_push_on_if_that_is_closer() {
    CONVERT.load();
    let runs = |speed: f64| -> Vec<_> { (0..4).map(|_| swinging(speed, 300.0)).collect() };
    for (source, plain, new, expected) in [
        (700.0, 350.0, 720.0, true),
        (400.0, 390.0, 800.0, false),
        (500.0, 400.0, 400.0, false),
    ] {
        let all = [source, plain, new].map(runs);
        let found = is_closer(0, all.each_ref().map(Vec::as_slice));
        assert_eq!(found, expected, "{source} {plain} {new}");
    }
}
