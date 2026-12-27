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
