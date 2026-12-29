//! Tests for flights by one speed for all directions.

use super::*;
use crate::spawn::samples::kind;
use contracts::scenario::Sourced;
use contracts::scenario::profiles::{Flight, Range, Whole};

/// A bot that flies to the sides and up and down has as much of its speed in each as the game that it comes from gives these keys when they are held together: alike, unless
/// `ForwardSpeedBias` below 1 makes the key to the side longer (0x14106db20). One above 1 only counts with the key ahead.
#[test]
fn keys_share_the_speed_like_in_the_game() {
    let swing = Some(Swing {
        there: Range::new(1.0, 2.0),
        back: Range::new(1.0, 2.0),
        pause: Range::default(),
        first: None,
    });
    let beside = Pattern {
        sideways: swing,
        upward: swing,
        ..Pattern::default()
    };
    let ahead = Pattern {
        forward: swing,
        ..beside.clone()
    };
    for (pattern, part, level, up) in [
        (&beside, 1.0, 1.0, 1.0),
        (&beside, 0.37, 1.0, 0.37),
        (&beside, 2.0, 1.0, 1.0),
        (&ahead, 1.0, 2.0_f64.sqrt(), 1.0),
        (&ahead, 0.5, 5.0_f64.sqrt(), 1.0),
        (&ahead, 2.0, 5.0_f64.sqrt(), 1.0),
    ] {
        let factors = Directions {
            ahead_part: part,
            back_part: part,
            ..Directions::default()
        };
        let length = level.hypot(up);
        let [on_level, upward] = shares(&factors, pattern);
        assert!(
            (on_level - level / length).abs() < 1e-9,
            "{part}: {on_level}"
        );
        assert!((upward - up / length).abs() < 1e-9, "{part}: {upward}");
    }
}

/// Returns a movement that lasts so long in each direction, with a rest after each.
fn swing(time: f64, rest: f64) -> Option<Swing> {
    Some(Swing {
        there: Range::new(time, time),
        back: Range::new(time, time),
        pause: Range::new(rest, rest),
        first: None,
    })
}

/// Returns a bot with 1000 cm/s and 2000 cm/s² that flies to the sides and up and down.
fn flyer(sideways: f64, rest: f64) -> Bot {
    let mut bot = kind("A", 0.0).profile.expect("it has one").value;
    bot.character.movement = Movement {
        speed: 1000.0,
        acceleration: 2000.0,
        flight: Some(Flight {
            whole: Some(Whole {
                friction: 0.0,
                braking: 0.0,
                gain: 0.0,
            }),
            ..Flight::default()
        }),
        ..Movement::default()
    };
    bot.patterns = vec![Sourced::unsourced(Pattern {
        weight: 1.0,
        sideways: swing(sideways, 0.0),
        upward: swing(1.0, rest),
        ..Pattern::default()
    })];
    bot
}

/// A bot that rests between up and down has its whole speed on the level then, so it gets the mean one, and how many times that its whole speed is. Without rests, it always has the same share, and the report says so.
#[test]
fn rests_leave_the_whole_speed() {
    let part = 0.5_f64.sqrt();
    for (rest, mean, count) in [(0.0, part, 1), (1.0, f64::midpoint(part, 1.0), 0)] {
        let mut bot = flyer(4.0, rest);
        assert_eq!(settle(&mut bot).len(), count, "{rest}");
        let movement = bot.character.movement;
        let flight = movement.flight.expect("it flies");
        assert!(
            (movement.speed - 1000.0 * mean).abs() < 1e-6,
            "{rest}: {movement:?}"
        );
        assert!((flight.up_speed - 1000.0 * part).abs() < 1e-6, "{rest}");
        let whole = flight.resting.map(|resting| resting * movement.speed);
        assert_eq!(whole.map(f64::round), (rest > 0.0).then_some(1000.0));
    }
}

/// Without its key, a way up loses `2000 · √½ / 1000` of its speed in a second while the bot is at its highest speed. A turn to the other side takes a second here, in which nothing fades. So with 4 s for each way, that counts for three quarters of the time, and with 1 s never.
#[test]
fn ways_up_fade_at_the_highest_speed() {
    for (time, share) in [(4.0, 0.75), (1.0, 0.0), (0.5, 0.0)] {
        let bot = flyer(time, 1.0);
        let level = 0.5_f64.sqrt();
        let found = fading(&bot.character.movement, &bot.patterns[0].value, level);
        assert!(
            (found - 2.0 * level * share).abs() < 1e-9,
            "{time}: {found}"
        );
    }
}
