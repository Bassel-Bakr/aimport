//! Compares how often a bot uses an ability with what the game does.

use super::*;
use crate::file::kinds::{BOT, DASH};
use crate::recorded::{Cells, Finding, Table, compare_within};

/// Largest gap between the mean times, as a share, on top of the one between the game with 144 and with 480 frames per
/// second.
const GAP: f64 = 0.06;

/// Fewest uses whose mean time tells something.
const ENOUGH: f64 = 30.0;

/// A bot uses an ability by itself as often as in the game.
#[test]
fn bots_use_abilities_as_often_as_in_the_game() {
    Table::read("c031_tries").check(&[], 0, |row| {
        let pause = pause(&row.settings(&DASH, &[]), &row.settings(&BOT, &[]));
        if row.number("uses") < ENOUGH {
            return Finding::Same;
        }
        let mean = row.number("mean time between two uses");
        let own = row.number("the same with 144 frames per second") / mean - 1.0;
        compare_within(GAP + own.abs(), &[pause.mean() / mean], &[1.0])
    });
}
