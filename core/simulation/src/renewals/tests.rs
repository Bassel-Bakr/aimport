//! Tests for ways whose times begin anew.

use super::*;
use crate::SIMULATION;
use crate::samples::runner;
use contracts::scenario::Sourced;
use contracts::scenario::profiles::{Half, Renewal};

/// A first direction to the left.
const TO_THE_LEFT: Option<Start> = Some(Start {
    half: Half::There,
    returns: true,
});

/// Returns a movement that takes some time both there and back.
fn swing(time: Range) -> Option<Swing> {
    Some(Swing {
        there: time,
        back: time,
        ..Swing::default()
    })
}

/// Returns a bot with patterns that move it to the sides for some time each, and keep that for another time.
fn bot(ways: &[Range], time: Range) -> Bot {
    let patterns = ways.iter().map(|way| {
        Sourced::unsourced(Pattern {
            weight: 1.0,
            sideways: swing(*way),
            renewal: Some(Renewal {
                returns: [false; 2],
                at_spawn: false,
            }),
            ..Pattern::default()
        })
    });
    Bot {
        patterns: patterns.collect(),
        patterns_in_order: true,
        pattern_time: time,
        ..runner()
    }
}

/// Returns the time of the ways to the left of each pattern.
fn times(ways: &[[Option<Swing>; 2]]) -> Vec<Range> {
    let sides = ways.iter().filter_map(|[sideways, _]| *sideways);
    sides.map(|swing| swing.there).collect()
}

/// A way of 1 s that begins anew after 0.5 s takes 1.5 s, one that always begins anew before its end never ends, and one
/// that hardly ever begins anew stays the same.
#[test]
fn ways_take_longer_if_they_begin_anew() {
    let second = Range::new(1.0, 1.0);
    for (pause, wanted) in [
        (1.5, 1.5),
        (0.9, SIMULATION.renewals.longest),
        (1_000.0, 1.0),
    ] {
        let mut bot = bot(&[second], Range::new(pause, pause));
        bot.patterns[0].value.first.sideways = TO_THE_LEFT;
        let found = times(&real_ways(&bot));
        assert!((found[0].min - wanted).abs() < 0.05, "{pause}: {found:?}");
        assert!((found[0].max - wanted).abs() < 0.05, "{pause}: {found:?}");
    }
}

/// A bot that returns to its first direction with each pattern has short ways in the other one.
#[test]
fn first_directions_cut_ways_short() {
    let mut bot = bot(&[Range::new(1.0, 1.0)], Range::new(1.25, 1.25));
    let pattern = &mut bot.patterns[0].value;
    pattern.first.sideways = TO_THE_LEFT;
    pattern.renewal = Some(Renewal {
        returns: [true, false],
        at_spawn: false,
    });
    let [Some(found), None] = real_ways(&bot)[0] else {
        panic!("it only moves to the sides");
    };
    assert!((found.there.mean() - 1.0).abs() < 0.01, "{found:?}");
    assert!((found.back.mean() - 0.25).abs() < 0.01, "{found:?}");
}
