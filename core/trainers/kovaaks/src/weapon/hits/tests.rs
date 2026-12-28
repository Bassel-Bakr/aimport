//! Compares the hits with those of the game.

use super::*;
use crate::file::format::Document;
use crate::file::header;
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

/// Only an automatic weapon forgives misses after a kill, and not with a time of 0 as in `KilledMob`. The time is 0.25
/// if the file has none.
#[test]
fn only_automatic_weapons_forgive_misses() {
    for (timer, category, forgives) in [
        ("", "FullyAuto", true),
        ("OvershotProtectionTimer=1.5", "FullyAuto", true),
        ("OvershotProtectionTimer=0.0", "FullyAuto", false),
        ("OvershotProtectionTimer=1.5", "SemiAuto", false),
        ("OvershotProtectionTimer=1.5", "Charge", false),
    ] {
        let text = format!(
            "Name=A\nPlayerProfile=Me\n{timer}\n[Character Profile]\nName=Me\nWeaponProfileNames=Gun;;;;;;;\n\
             [Weapon Profile]\nName=Gun\nCategory={category}\n[Map Data]\nreflex map version 8"
        );
        let document = Document::parse(&text).expect("the text is valid");
        let profiles = Profiles::new(&document.sections);
        let found = forgives_misses(&profiles, &header::read(&document));
        assert_eq!(found, forgives, "{timer} {category}");
    }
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
