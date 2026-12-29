//! Tests for bots without friction that push on through their distance.

use super::*;
use crate::distance::write::NewDistance;
use crate::movement::write::is_forced;
use contracts::Effort;
use contracts::scenario::Sourced;
use contracts::scenario::profiles::{Flight, Pattern};
use physics::heights::pushed::samples::sphere;

/// The distance that the bot keeps.
const DISTANCE: Range = Range {
    min: 1300.0,
    max: 1900.0,
};

/// Returns a bot that walks to its sides and keeps a distance, without times of its own ahead and back.
fn walker(friction: f64) -> Bot {
    let mut bot = sphere();
    let movement = &mut bot.character.movement;
    (movement.speed, movement.acceleration, movement.friction) = (2200.0, 2200.0, friction);
    (movement.flight, movement.jetpack, movement.pushes_on) = (None, None, Some([0.0, 1.0]));
    let time = Range::new(1.5, 2.5);
    bot.patterns = vec![Sourced::unsourced(Pattern {
        weight: 1.0,
        sideways: Some(Swing {
            there: time,
            back: time,
            ..Swing::default()
        }),
        distance: Some(DISTANCE),
        ..Pattern::default()
    })];
    bot
}

/// Only a bot that walks without friction always takes a direction. All others still rest on their way back, also if somebody has chosen something else for them.
#[test]
fn only_bots_that_slide_push_on() {
    AIMBEAST.load();
    let flying = |mut bot: Bot| {
        bot.character.movement.flight = Some(Flight::default());
        bot
    };
    for (mut bot, expected) in [
        (walker(0.0), true),
        (walker(8.0), false),
        (flying(walker(0.0)), false),
    ] {
        settle(&mut bot);
        assert_eq!(bot.character.movement.pushes_on.is_some(), expected);
        assert_eq!(is_forced(&bot.patterns[0].value), expected);
    }
}

/// Such a bot keeps all of its distance, although its short times would only lead it through a small part of that, and nothing better is searched for.
#[test]
fn bots_that_push_on_keep_all_of_their_distance() {
    AIMBEAST.load();
    let mut bot = walker(0.0);
    settle(&mut bot);
    let (pattern, movement) = (&bot.patterns[0].value, &bot.character.movement);
    let start = Some(Range::new(2500.0, 2500.0));
    let distance = NewDistance::new(pattern, movement, 2200.0, start, Effort::Usual, || None);
    let distance = distance.expect("the bot keeps one");
    assert!(!distance.is_searched());
    assert_eq!(distance.settle(&mut Vec::new()).ends, DISTANCE);
}
