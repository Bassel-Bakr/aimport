//! Compares how often hits make a bot dash with what the game does.

use super::*;
use crate::common::ability::hurts;
use crate::file::kinds::DASH;
use crate::recorded::{Cells, Finding, Table, compare_equal, compare_within};

/// Spreads of a random number of dashes by which it may differ.
const SPREADS: f64 = 4.0;

/// Hits make a bot dash as often as in the game.
#[test]
fn hits_make_bots_dash_as_often_as_in_the_game() {
    Table::read("c046_reactions").check(&[], 0, |row| {
        let stream = Stream {
            damage: row.number("damage"),
            interval: row.number("interval"),
        };
        let hits = row.number("hits outside of dashes");
        let dashes = row.number("dashes");
        let found = chance(&row.settings(&DASH, &[]), stream) * hits;
        let limit = SPREADS * dashes.max(1.0).sqrt() / hits;
        compare_within(limit, &[found / hits], &[dashes / hits])
    });
}

/// Without any delay, hits never make a bot dash, because the timer of the game does nothing then.
#[test]
fn reactions_without_a_delay_never_happen() {
    Table::read("c046_reactions").check(&[], 0, |row| {
        let on = ("AIDamageReaction", "true");
        let none = [
            on,
            ("AIDamageReactionMinDelay", "0"),
            ("AIDamageReactionMaxDelay", "0"),
        ];
        let works = hurts(&row.settings(&DASH, &[on]));
        match hurts(&row.settings(&DASH, &none)) {
            false => compare_equal(works, true),
            true => Finding::NoRule,
        }
    });
}

/// The timer of the game that forgets the damage ignores a time of 0, so single hits add up however far apart they are
/// (`FUN_1411f4840` in 3.9.10).
#[test]
fn damage_is_never_forgotten_without_a_time() {
    let stream = Stream {
        damage: 10.0,
        interval: 1.0,
    };
    let chance = |reset| {
        let ability = [
            ("AIDamageReaction", "true"),
            ("AIDamageReactionThreshold", "15"),
            ("AIDamageReactionIgnoreChance", "0"),
            ("AIDamageReactionMinDelay", "0.01"),
            ("AIDamageReactionMaxDelay", "0.01"),
            ("AIDamageReactionResetTimer", reset),
            ("AbilityDuration", "0.1"),
            ("MaxCharges", "1"),
            ("ChargeTimer", "0.1"),
        ];
        super::chance(&DASH.settings(ability.into_iter()), stream)
    };
    assert_eq!(chance("0.5"), 0.0);
    assert!((chance("0") - 0.5).abs() < 0.01);
}
