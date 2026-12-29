//! Tests for what the bots of a scenario need from its map.

use super::*;
use contracts::scenario::profiles::{Drag, Range};
use contracts::scenario::{Bots, Sourced};
use physics::heights::pushed::samples::sphere;
use simulation::judge::Judge;
use simulation::samples::{map, runner};

/// Returns a scenario with one bot in an empty map.
fn scenario(bot: Bot) -> Scenario {
    let kind = BotKind {
        name: "Bot".to_owned(),
        weight: 1.0,
        places: Vec::new(),
        profile: Some(Sourced::unsourced(bot)),
    };
    Scenario {
        geometry: Some(Sourced::unsourced(map(&[]))),
        bots: Sourced::unsourced(Bots {
            count: 1,
            kinds: vec![kind],
            ..Bots::default()
        }),
        ..Scenario::default()
    }
}

/// The search for a jetpack plays the original with the limit of its own game for its whole speed, although the new bot has none and already moves by
/// other rules (docs/porting-followup.md, C-103).
#[test]
fn originals_keep_their_limit() {
    let mut original = sphere();
    let movement = &mut original.character.movement;
    movement.speed = 1040.0;
    let free = scenario(original.clone());
    original.character.movement.drag = Some(Drag {
        speed: 900.0,
        rate: 18.0,
    });
    let source = scenario(original);
    let speed = |source| {
        let pushes = Pushes::new([&free, source], Effort::Usual, |_| 0.0);
        let braked = pushes.braked(&free.bots.value.kinds[0]);
        braked.map(|braked| (braked.movement.speed, braked.drag.speed))
    };
    assert_eq!(speed(&source), Some((1040.0, 900.0)));
    assert_eq!(speed(&free), None);
}

/// The walls of the map are there for a walking bot that they throw back in its jumps.
#[test]
fn walls_are_there_for_bots_that_bounce() {
    for bounces in [false, true] {
        let mut bot = runner();
        bot.character.movement.bounces = bounces;
        let scenario = scenario(bot);
        let pushes = Pushes::new([&scenario; 2], Effort::Usual, |_| 0.0);
        let is_empty = pushes.obstacles.column(0.0, 0.0).is_empty();
        assert_eq!(is_empty, !bounces);
    }
}

/// The room of a bot that keeps a distance has its floor, so a judge does not see it fall, also if nothing else in the scenario needs the map.
#[test]
fn bots_that_keep_a_distance_stay_on_the_floor() {
    let distance = Range::new(1000.0, 2000.0);
    let mut bot = runner();
    bot.character.movement.gravity = 1960.0;
    bot.patterns[0].value.distance = Some(distance);
    let scenario = scenario(bot.clone());
    let pushes = Pushes::new([&scenario; 2], Effort::Usual, |_| 0.0);
    let room = pushes.surroundings("Bot").expect("the map is known");
    let judge = Judge::all("Bot", &bot, &[&bot.patterns[0].value], &room).remove(0);
    let distances = judge.distances().expect("it lives");
    let farthest = distances.iter().flatten().copied().fold(0.0, f32::max);
    assert!(farthest < 2.0 * distance.max as f32, "{farthest}");
}
