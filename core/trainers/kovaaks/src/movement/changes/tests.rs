//! Tests for bots whose ways go on when their movement profile changes.

use super::*;
use contracts::scenario::Sourced;
use contracts::scenario::profiles::{Flight, Held, Jumps};
use physics::heights::pushed::samples::sphere;

/// Returns a bot that keeps each pattern for the same time. Each moves it to the sides for some time each way.
fn bot(ways: &[[f64; 2]], stay: f64) -> Bot {
    let patterns = ways.iter().map(|[min, max]| Pattern {
        weight: 1.0,
        sideways: Some(Swing {
            there: Range::new(*min, *max),
            back: Range::new(*min, *max),
            ..Swing::default()
        }),
        ..Pattern::default()
    });
    Bot {
        patterns: patterns.map(Sourced::unsourced).collect(),
        patterns_in_order: false,
        pattern_time: Range::new(stay, stay),
        ..sphere()
    }
}

/// If the profiles change faster than any way ends, one profile has the mean and the spread of all ways.
#[test]
fn quick_changes_become_one_profile() {
    let mut bot = bot(&[[0.5, 1.0], [1.0, 1.5]], 0.1);
    assert_eq!(fit(&mut bot), Some(MERGED));
    assert_eq!(bot.patterns.len(), 1);
    let way = bot.patterns[0].value.sideways.expect("it moves").there;
    assert!((way.min - 0.5).abs() < 1e-9 && (way.max - 1.5).abs() < 1e-9);
}

/// The keys of a bot that flies go on when its profile changes, like its ways, so one profile of all has them too. Those for jumps follow the
/// changes, so the profiles stay.
#[test]
fn keys_of_flights_go_on() {
    let ways = [[0.5, 1.0], [1.0, 1.5]];
    let keys = Jumps {
        interval: Range::new(1.0, 1.5),
        held: Held::InTurns {
            pause: Range::default(),
        },
    };
    for (flight, reason) in [(Some(Flight::default()), MERGED), (None, SHORTER)] {
        let mut bot = bot(&ways, 0.1);
        (
            bot.character.movement.flight,
            bot.character.movement.jetpack,
        ) = (flight, None);
        for pattern in &mut bot.patterns {
            pattern.value.jumps = Some(keys);
        }
        assert_eq!(fit(&mut bot), Some(reason));
        assert_eq!(bot.patterns[0].value.jumps, Some(keys));
    }
}

/// If a way can end before a change, the profiles stay, and their ways last as long on average as if they went on.
#[test]
fn slow_changes_make_ways_shorter() {
    let source = bot(&[[0.5, 1.0], [1.0, 1.5]], 0.7);
    let mut new = source.clone();
    assert_eq!(fit(&mut new), Some(SHORTER));
    assert_eq!(new.patterns.len(), 2);
    assert_eq!(new.pattern_time, source.pattern_time);
    let [wanted, found] = [&source, &anew(&new)].map(|bot| mean_ways(bot)[0].expect("it moves"));
    assert!((found / wanted - 1.0).abs() < 0.05, "{found} {wanted}");
}

/// Ways that all last almost as long keep their mean too, although only a tiny part of the times is right for that.
#[test]
fn narrow_times_are_found() {
    let source = bot(&[[1.58, 1.59], [1.58, 1.59]], 0.2);
    let mut new = source.clone();
    shorten(&mut new);
    let [wanted, found] = [&source, &anew(&new)].map(|bot| mean_ways(bot)[0].expect("it moves"));
    assert!((found / wanted - 1.0).abs() < 0.05, "{found} {wanted}");
}

/// A bot with one profile, and one whose times begin anew in the source too, stay the same.
#[test]
fn other_bots_stay_the_same() {
    for mut bot in [
        bot(&[[0.5, 1.0]], 0.1),
        anew(&bot(&[[0.5, 1.0], [1.0, 1.5]], 0.1)),
    ] {
        let before = bot.clone();
        assert_eq!(fit(&mut bot), None);
        assert_eq!(bot, before);
    }
}
