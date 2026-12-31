//! Tests for how the weapon of the player is read.

use super::*;
use crate::file::files::{Files, Purpose};
use crate::file::parts::{NamedValue, encode, number, text};
use crate::file::schema::{CHARACTER, WEAPON};
use contracts::report::Report;
use contracts::trainer::FileName;

/// Reads a weapon with some records for a run.
fn read(records: Vec<NamedValue>) -> Firearm {
    let weapon = encode(&WEAPON, records).expect("the records are small");
    let player = encode(&CHARACTER, Vec::new()).expect("there are none");
    let mut report = Report::default();
    let find = |name: &FileName| {
        let is_weapon = name.to_string().ends_with(".weap");
        Some(if is_weapon {
            weapon.clone()
        } else {
            player.clone()
        })
    };
    let mut files = Files::new(&find, &mut report).with(Purpose::Play);
    let weapon = files.load(&WEAPON, &[], "gun");
    firearm(&weapon, &files.load(&CHARACTER, &[], "Me"))
}

/// The recoil has the rate of the game in 32 bits (`UpdateCharacter` 9814 and 9897 in `AB_C_Trainer`).
#[test]
fn recoil_has_the_rate_of_the_game() {
    let gun = read(vec![
        ("RecoilSpeed", number(2.4)),
        ("ResetRecoil?", crate::file::format::Value::Bool(true)),
        ("RecoilResetSpeed", number(0.7)),
    ]);
    let back = gun.recoil.back.expect("it goes back");
    let expected = [2.4_f32, 0.7].map(|speed| f64::from(speed * 5.0));
    assert_eq!([gun.recoil.rate, back.rate], expected);
}

/// A click only knows the categories letter by letter, but a shot that is under way takes them in any case (`AB_C_Trainer` 22029 to 22137, 32604 to 32982).
#[test]
fn clicks_and_shots_know_categories_differently() {
    let modes = |category: &'static str| {
        let gun = read(vec![("WeaponCategory", text(category))]);
        [gun.mode, gun.pulls]
    };
    assert_eq!(modes("BURST"), [Some(Mode::Burst); 2]);
    assert_eq!(modes("Burst"), [None, Some(Mode::Burst)]);
    assert_eq!(modes("Bursts"), [None, None]);
}
