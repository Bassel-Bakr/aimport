//! Compares the movement patterns with what the game does.

use super::*;
use crate::recorded::{Cells, Finding, Table, compare, compare_key, drawn};

/// A bot holds its jump key by a chance, on the ground and in the air.
#[test]
fn bots_hold_their_jump_key_by_chance() {
    Table::read("c010_c022_keys").check(&[], 0, |row| {
        let jumps = jumps(&row.settings(&DODGE, &[]));
        let key = jumps.map(|jumps| (jumps.interval, jumps.held));
        let places = ["on the ground", "in the air"];
        let found = places.map(|place| {
            compare_key(
                row,
                &format!("jump key {place}"),
                ["MinJumpTime", "MaxJumpTime"],
                key,
            )
        });
        let [ground, air] = found;
        if ground == Finding::Same { air } else { ground }
    });
}

/// A movement profile lasts for its own time if its longest one is not 0, and else for that of
/// the bot.
#[test]
fn profiles_have_their_own_time() {
    Table::read("c013_profile_time").check(&[], 0, |row| {
        let own = own_time(&row.settings(&DODGE, &[]));
        let keys = match own {
            Some(_) => ["MinProfileChangeTime", "MaxProfileChangeTime"],
            None => ["BotMin", "BotMax"],
        };
        let usual = Range::new(row.number(keys[0]), row.number(keys[1]));
        let time = drawn(own.unwrap_or(usual), row.dice_between(row.dice()[0], keys));
        compare(&[time], &[row.number("seconds")])
    });
}
