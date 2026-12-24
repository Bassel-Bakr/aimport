//! Compares the hits with those of the game.

use super::*;
use crate::file::kinds::{CHARACTER, WEAPON};
use crate::read::characters;
use crate::recorded::{Cells, Finding, Table, compare};

/// A hit pushes its target away from the shooter.
#[test]
fn hits_push_their_target() {
    Table::read("c009_push").check(&[], 0, |row| {
        let weapon = [
            ("DamagePerShot", row.text("damage")),
            ("KnockbackFactor", row.text("KnockbackFactor of the weapon")),
        ];
        let body = [(
            "DamageKnockbackFactor",
            row.text("DamageKnockbackFactor of the target"),
        )];
        let body = body.into_iter().filter(|(_, factor)| *factor != "-");
        let body = characters::read(
            "",
            &row.settings(&CHARACTER, &body.collect::<Vec<_>>()),
            false,
        );
        let push = knockback(&row.settings(&WEAPON, &weapon)).map_or(0.0, |push| push.ground);
        let push = row.point("from the source").unit() * (push * body.knockback);
        compare(&push.axes(), &row.numbers("change of the velocity"))
    });
}

/// A hit only slows down its target if both factors are below 1. One that is dead or in the same
/// team does not matter here.
#[test]
fn hits_slow_down_by_two_factors() {
    Table::read("c017_tag").check(&[], 117, |row| {
        let [shooter, target] =
            ["team of the shooter", "team of the target"].map(|it| row.number(it));
        if row.number("health") <= 0.0 || (shooter == target && shooter != 0.0) {
            return Finding::NoRule;
        }
        let found = match slowdown(&row.settings(&WEAPON, &[])) {
            Some(Slowdown::Gradual {
                factor,
                least,
                time,
            }) => vec![time, factor, least],
            _ => vec![0.0; 3],
        };
        let sent = ["sent duration", "sent hit factor", "sent max factor"];
        compare(&found, &sent.map(|key| row.number(key)))
    });
}
