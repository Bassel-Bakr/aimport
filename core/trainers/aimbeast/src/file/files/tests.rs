//! Tests for the files and their records.

use super::*;
use crate::file::parts::encode;
use crate::file::parts::number;
use crate::file::parts::text;
use crate::file::presets::WEAPON_RECORDS;
use crate::file::schema::WEAPON;

/// Looks for a weapon among a good and a damaged one.
fn load(name: &str) -> Profile {
    let find_file = |file: &FileName| match file.to_string().as_str() {
        "GOOD.weap" => {
            let records = vec![
                ("FireRate", number(120.0)),
                ("Spread", Value::Float(f32::NAN)),
                ("SpreadADS", number(-1.0)),
                ("WeaponType", text("PROJECTILE")),
            ];
            Some(encode(&WEAPON, records).expect("the records are small"))
        }
        "BAD.weap" => Some(b"bad".to_vec()),
        _ => None,
    };
    let mut report = Report::default();
    Files::new(&find_file, &mut report).load(&WEAPON, &WEAPON_RECORDS, name)
}

/// Records come from the file, or else from a new one.
#[test]
fn records_fall_back_to_new_files() {
    let found = load("GOOD");
    assert!(!found.is_plain());
    assert_eq!(found.source, "GOOD.weap");
    assert_eq!(found.number("FireRate"), 120.0);
    assert_eq!(found.number("ReloadTime"), 2.0);
    assert_eq!(found.number("Spread"), 0.0);
    assert_eq!(found.number("SpreadADS"), 0.0);
    assert_eq!(found.text("WeaponType"), "PROJECTILE");
    assert_eq!(found.text("WeaponCategory"), "SEMI AUTO");
    let losses = found.losses(&[("a", &["ReloadTime"]), ("b", &["AmmoCount", "FireRate"])]);
    assert_eq!(losses, ["b"]);
    assert_eq!(found.sourced((), vec!["c"]).caveats, ["c"]);
}

/// Files that cannot be read become new ones, and the report says why.
#[test]
fn unusable_files_are_plain() {
    for (name, reason) in [("OTHER", NOT_FOUND), ("BAD", DAMAGED), ("../GOOD", NO_NAME)] {
        let found = load(name);
        assert!(found.is_plain());
        assert_eq!(found.number("FireRate"), 2500.0);
        let sourced = found.sourced((), vec!["c"]);
        assert_eq!(sourced.sources, [format!("{name}.weap")]);
        assert_eq!(sourced.caveats, [reason, "c"]);
    }
}
