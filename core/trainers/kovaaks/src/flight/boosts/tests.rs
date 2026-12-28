//! Compares the pushes up with what the game does.

use super::*;
use crate::file::kinds::DASH;
use crate::recorded::{Cells, Table, compare};

/// A push in the air replaces the speed up of a bot, or counts on top of twice that speed.
#[test]
fn pushes_change_the_speed_up_like_in_the_game() {
    Table::read("c034_pushes").check(&[], 0, |row| {
        let ability = row.settings(&DASH, &[("AIUseInAir", "true")]);
        let boost = boost(&ability, &ability, &Movement::default());
        let found = boost.speed_after(row.number("own speed up"));
        compare(&[found], &[row.number("speed up after it")])
    });
}
