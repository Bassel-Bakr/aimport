//! Tests for what the bots of a scenario need from its map.

use super::*;
use contracts::model::Bots;
use contracts::model::Sourced;
use simulation::samples::map;
use simulation::samples::runner;

/// The walls of the map are there for a walking bot that they throw back in its jumps.
#[test]
fn walls_are_there_for_bots_that_bounce() {
    for bounces in [false, true] {
        let mut bot = runner();
        bot.character.movement.bounces = bounces;
        let kind = BotKind {
            name: "Bot".to_owned(),
            weight: 1.0,
            profile: Some(Sourced::unsourced(bot)),
        };
        let model = Scenario {
            geometry: Some(Sourced::unsourced(map(&[]))),
            bots: Sourced::unsourced(Bots {
                count: 1,
                kinds: vec![kind],
                ..Bots::default()
            }),
            ..Scenario::default()
        };
        let pushes = Pushes::new(&model, Effort::Usual, |_| 0.0);
        let is_empty = pushes.obstacles.column(0.0, 0.0).is_empty();
        assert_eq!(is_empty, !bounces);
    }
}
