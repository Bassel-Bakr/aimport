//! Compares when bots crouch with the game.

use super::*;
use crate::file::kinds::DODGE;
use crate::recorded::{Cells, Finding, Table, compare_key};

/// A bot holds its crouch key by one chance on the ground and by another one in the air.
#[test]
fn bots_hold_their_crouch_key_by_chance() {
    Table::read("c010_c022_keys").check(&[], 0, |row| {
        let dodge = row.settings(&DODGE, &[]);
        let found = [("on the ground", 0), ("in the air", 1)].map(|(place, index)| {
            let key = keys(&dodge).map(|(interval, held)| (interval, held[index]));
            let times = ["MinCrouchTime", "MaxCrouchTime"];
            compare_key(row, &format!("crouch key {place}"), times, key)
        });
        let [ground, air] = found;
        if ground == Finding::Same { air } else { ground }
    });
}
