//! Tests for the files and their records.

use super::*;
use crate::file::parts::{encode, number, text};
use crate::file::presets::{BOT_RECORDS, WEAPON_RECORDS};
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

/// Records come from the file, or else from its class, in which a weapon has neither a time to reload nor a kind of trigger. What differs from a new file is a loss, also if it is missing.
#[test]
fn records_fall_back_to_their_class() {
    let found = load("GOOD");
    assert!(!found.is_plain());
    assert_eq!(found.source, "GOOD.weap");
    assert_eq!(found.number("FireRate"), 120.0);
    assert_eq!(found.number("ReloadTime"), 0.0);
    assert_eq!(found.number("RecoilResetDelay"), f64::from(0.1_f32));
    assert_eq!(found.number("Spread"), 0.0);
    assert_eq!(found.number("SpreadADS"), 0.0);
    assert_eq!(found.text("WeaponType"), "PROJECTILE");
    assert_eq!(found.text("WeaponCategory"), "");
    let losses = found.losses(&[("a", &["ReloadTime"]), ("b", &["AmmoCount", "FireRate"])]);
    assert_eq!(losses, ["a", "b"]);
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

/// Reads a file of a bot for some purpose.
fn bot(purpose: Purpose, records: &[(&'static str, Value)]) -> Profile {
    let find_file = |_: &FileName| encode(&BOT, records.to_vec()).ok();
    let mut report = Report::default();
    let mut files = Files::new(&find_file, &mut report).with(purpose);
    files.load(&BOT, &BOT_RECORDS, "Bot")
}

/// Records that a file lacks have the first values of its class (`Bot.defaults.txt`). Only a run takes numbers below 0. A conversion, and all runs on which one depends, cut them. A file that is not there is a new one for all of
/// them.
#[test]
fn only_runs_are_exact() {
    let records = [
        ("MovementProfilesType", text("LEGACY")),
        ("JumpVelocity", number(-300.0)),
        ("JetpackForceMin", number(2000.0)),
        ("JetpackForceMax", number(-1000.0)),
    ];
    let read = |purpose| {
        let bot = bot(purpose, &records);
        let force = bot.range("JetpackForceMin", "JetpackForceMax");
        (
            bot.text("Fly System"),
            bot.number("SwapProfileTimeMax"),
            bot.number("JumpVelocity"),
            [force.min, force.max],
        )
    };
    let plain = ("V1".to_owned(), 0.0, 0.0, [0.0, 2000.0]);
    assert_eq!(read(Purpose::Conversion), plain);
    assert_eq!(read(Purpose::Trial), plain);
    let exact = ("V1".to_owned(), 0.0, -300.0, [2000.0, -1000.0]);
    assert_eq!(read(Purpose::Play), exact);
    let mut report = Report::default();
    let mut files = Files::new(&|_| None, &mut report).with(Purpose::Play);
    let lost = files.load(&BOT, &BOT_RECORDS, "Bot");
    assert_eq!(lost.text("Fly System"), "DISABLED");
}

/// The game compares versions with numbers of 32 bits, so the number just below one is an older version in a run. A conversion takes it for the same.
#[test]
fn runs_compare_versions_exactly() {
    let version = 1.5_f32;
    let is_from = |purpose, own: f32| {
        let records = [
            ("MovementProfilesType", text("LEGACY")),
            ("GameVersion", Value::Float(own)),
        ];
        bot(purpose, &records).is_from(f64::from(version))
    };
    let below = version.next_down();
    let found = [Purpose::Conversion, Purpose::Trial, Purpose::Play]
        .map(|purpose| [below, version].map(|own| is_from(purpose, own)));
    assert_eq!(found, [[true, true], [true, true], [false, true]]);
}
