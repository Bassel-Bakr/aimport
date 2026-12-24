//! Tests with the recorded tables.

use super::*;
use crate::file::kinds::CHARACTER;
use crate::file::kinds::DODGE;
use crate::recorded::Cells;
use crate::recorded::Finding;
use crate::recorded::Table;
use crate::recorded::compare_key;

/// A bot holds its crouch key by one chance on the ground and by another one in the air.
#[test]
fn bots_hold_their_crouch_key_by_chance() {
    Table::read("c010_c022_keys").check(&[], 0, |row| {
        let dodge = row.settings(&DODGE, &[]);
        let places = [("on the ground", "3"), ("in the air", "0")];
        let found = places.map(|(place, gravity)| {
            let can = [
                ("CanCrouch", "true"),
                ("CanCrouchInAir", "true"),
                ("Gravity", gravity),
            ];
            let key = keys(&dodge, &row.settings(&CHARACTER, &can));
            let times = ["MinCrouchTime", "MaxCrouchTime"];
            compare_key(row, &format!("crouch key {place}"), times, key)
        });
        let [ground, air] = found;
        if ground == Finding::Same { air } else { ground }
    });
}
