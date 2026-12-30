//! Tests for characters that something brakes when they are too fast.

use super::*;
use contracts::scenario::profiles::{Held, Jumps, Pattern, Range, Swing};
use contracts::scenario::{BotKind, Sourced};
use simulation::samples::runner;

/// Returns the movement of a bot that something brakes above 900 cm/s, as it is here, and whether the report says that this
/// is not the same.
fn settled_bot(change: impl Fn(&mut Bot)) -> (Movement, bool) {
    let mut bot = runner();
    bot.character.movement = Movement {
        speed: 1200.0,
        acceleration: 2000.0,
        gravity: 2940.0,
        drag: Some(Drag {
            speed: 900.0,
            rate: 1.0,
        }),
        ..Movement::default()
    };
    bot.patterns = vec![Sourced::unsourced(Pattern {
        weight: 1.0,
        sideways: Some(Swing::default()),
        ..Pattern::default()
    })];
    change(&mut bot);
    let mut scenario = Scenario::default();
    scenario.bots.value.kinds = vec![BotKind {
        name: "Bot".to_owned(),
        weight: 1.0,
        places: Vec::new(),
        profile: Some(Sourced::unsourced(bot)),
    }];
    let settled = settle(&scenario).expect("something brakes it");
    let bot = settled.bots.value.kinds[0].profile.as_ref();
    let bot = bot.expect("it has a profile");
    let is_lost = bot.caveats.contains(&TOGETHER);
    (bot.value.character.movement.clone(), is_lost)
}

/// A bot walks as fast as the drag allows, and falls as fast as its gravity makes it.
#[test]
fn bots_get_the_speed_that_they_reach() {
    let (movement, is_lost) = settled_bot(|_| {});
    assert_eq!(movement.drag, None);
    assert_eq!(
        movement.speed, 1200.0,
        "it accelerates more than the drag takes"
    );
    assert_eq!(movement.fall_speed, Some(2940.0));
    assert!(!is_lost);
    let (movement, _) = settled_bot(|bot| bot.character.movement.acceleration = 500.0);
    assert_eq!(movement.speed, 900.0);
}

/// One that flies in two directions together is slower in each of them.
#[test]
fn flights_share_the_speed() {
    let (movement, _) = settled_bot(|bot| {
        let movement = &mut bot.character.movement;
        (movement.acceleration, movement.air_control) = (100.0, 1.0);
        movement.flight = Some(Flight {
            up_speed: 100_000.0,
            up_acceleration: 100.0,
            down_acceleration: 100.0,
            ..Flight::default()
        });
        bot.patterns[0].value.upward = Some(Swing::default());
    });
    let flight = movement.flight.expect("it flies");
    let half = 900.0 / 2.0_f64.sqrt();
    for speed in [movement.speed, flight.up_speed] {
        assert!((speed - half).abs() < 1.0, "{speed}, not {half}");
    }
}

/// The report says that a bot is slower to the sides while it jumps fast.
#[test]
fn fast_jumps_are_reported() {
    let (movement, is_lost) = settled_bot(|bot| {
        bot.character.movement.jump_speed = Range::new(800.0, 1200.0);
        bot.patterns[0].value.jumps = Some(Jumps {
            interval: Range::new(1.0, 1.0),
            held: Held::ByChance(1.0),
        });
    });
    let jumps = movement.jump_speed;
    assert_eq!(jumps.min, 800.0);
    assert!((900.0..1200.0).contains(&jumps.max), "{jumps:?}");
    assert!(is_lost);
}

/// Nothing changes without anything that brakes characters.
#[test]
fn free_characters_stay_as_they_are() {
    assert!(settle(&Scenario::default()).is_none());
}
