//! Tests of what the game takes from a value, against its code (docs/porting-followup.md, C-107).

use super::*;

/// Returns what the game takes from the value of a setting, which has some usual value here.
fn read([key, usual, value]: [&str; 3]) -> Option<String> {
    taken(key, usual, value)
}

/// `IsChallenge` and `DisableCharacterSkinOverrides` are read like every other yes or no, also if nothing tells their usual value (0x1411b5550, 0x141183980 and
/// 0x14157e8d0).
#[test]
fn a_challenge_can_be_a_yes() {
    let all = ["Yes", "T", "on", "1", "0.5", "no"].map(|value| {
        ["IsChallenge", "DisableCharacterSkinOverrides"].map(|key| read([key, "", value]))
    });
    let expected = [true, true, true, true, false, false];
    assert_eq!(
        all,
        expected.map(|it| [Some(it.to_string()), Some(it.to_string())])
    );
}

/// The kind of the help and the place where the recoil begins again are whole numbers (0x1411bb960 with 0x1411a06a0).
#[test]
fn the_kind_of_help_is_a_whole_number() {
    let all = [["AAMode", "0", "1.5"], ["PSRLoopStartIndex", "0", "2.7"]].map(read);
    assert_eq!(all, ["1", "2"].map(|it| Some(it.to_owned())));
}

/// The game finds the profile of a character also by an empty name, if there is one without a name (0x1411eed50). It never does that for others, such as weapons
/// (0x14116c430).
#[test]
fn characters_can_have_no_name() {
    let text = "[Character Profile]\nName=A\n[Character Profile]\nMaxHealth=7\n[Weapon Profile]\nMagazineMax=7\n";
    let document = Document::loaded(text).expect("the text is valid");
    let profiles = Profiles::new(&document.sections);
    let health = |name: &str| character(&profiles, name).map(|own| own.signed("MaxHealth"));
    assert_eq!(health(""), Some(7.0));
    assert_ne!(health("a"), Some(7.0));
    assert_eq!(health("B"), None);
    assert!(find(&profiles, &kinds::WEAPON, "").is_none());
}
