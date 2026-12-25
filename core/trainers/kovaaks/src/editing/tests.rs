//! Tests for the changes.

use super::*;

/// A scenario with a bot that is used and one that is not.
const TEXT: &str = "Name=Old\r\nTimelimit=60.0\r\nPlayerProfile=Me\r\nAddedBots=a.bot;a.bot\r\n\
    MapScale=2.0\r\nOdd line\r\n[Bot Profile]\r\nName=a\r\nCharacterProfile=body\r\n\
    [Bot Profile]\r\nName=b\r\nCharacterProfile=body\r\n[Character Profile]\r\nName=Me\r\n\
    MaxHealth=1.0\r\nWeaponProfileNames=gun;;\r\n[Character Profile]\r\nName=body\r\n\
    MaxHealth=5.0\r\nInvincible=False\r\n[Weapon Profile]\r\nName=gun\r\nDamagePerShot=1.0\r\n\
    [Map Data]\r\n{\"objects\":[{\"type\":\"gameObject\",\"name\":\"SpawnPoint\",\
    \"location\":\"1.0, 2.0, 3.0\",\"rotation\":\"0.0, 0.0, 0.0\",\"scale\":\"1.0, 1.0, 1.0\"}]}";

/// Changes the scenario, and returns what can be changed then and its text.
fn change(changes: &[Change]) -> Result<(Sheet, String), String> {
    let mut document = Document::parse(TEXT).expect("the text is valid");
    let order = Order {
        name: "New",
        changes,
    };
    let draft = edit(&mut document, order)?;
    let text = String::from_utf8(draft.files.content).expect("it is text");
    Ok((draft.sheet, text))
}

/// Builds a change of a setting.
fn setting(group: &str, key: &str, value: &str) -> Change {
    Change::Set {
        group: group.to_owned(),
        key: key.to_owned(),
        value: value.to_owned(),
    }
}

/// A copy without changes only has another name.
#[test]
fn copies_keep_everything() {
    let (_, text) = change(&[]).expect("nothing changes");
    assert_eq!(text, TEXT.replace("Name=Old", "Name=New"));
}

/// Only the setting that somebody changes is another one.
#[test]
fn settings_can_be_changed() {
    let changes = [
        setting("top", "Timelimit", "30"),
        setting("3", "Invincible", "true"),
    ];
    let (sheet, text) = change(&changes).expect("the changes are valid");
    let expected = TEXT.replace("Name=Old", "Name=New");
    let expected = expected.replace("Timelimit=60.0", "Timelimit=30");
    assert_eq!(
        text,
        expected.replace("Invincible=False", "Invincible=true")
    );
    assert_eq!(sheet.groups[0].fields[0].value, "30");
    for (group, key, value) in [
        ("top", "Timelimit", "soon"),
        ("top", "Name", "x"),
        ("top", "Unknown", "1"),
        ("9", "Name", "x"),
    ] {
        assert!(change(&[setting(group, key, value)]).is_err(), "{key}");
    }
}

/// What a scenario says about itself takes any text. Old files lack some of it, so it is added where the game writes it.
#[test]
fn descriptions_and_tags_can_be_added() {
    let changes = [
        setting("top", "SearchTags", "a, b,"),
        setting("top", "Description", "Two[nl]lines"),
        setting("top", "Description", "5"),
        setting("top", "Description", "= 6"),
    ];
    let (sheet, text) = change(&changes).expect("they are allowed");
    let place = |line: &str| text.find(line).unwrap_or_else(|| panic!("no {line}"));
    assert!(place("Timelimit=") < place("SearchTags=a, b,"));
    assert!(place("SearchTags=") < place("Description== 6"));
    assert!(place("Description=") < place("\n["));
    assert_eq!(super::tags(&text), ["a", "b"]);
    assert_eq!(sheet.about.picks[1].key, "AimSubTypeTag");
    assert!(change(&[setting("0", "Description", "5")]).is_err());
}

/// The sheet says what each section is about, and whether the scenario uses it.
#[test]
fn sections_are_described() {
    let (sheet, _) = change(&[]).expect("nothing changes");
    let groups = sheet.groups.iter();
    let found: Vec<_> = groups.map(|group| (group.kind, group.is_used)).collect();
    let expected = [
        ("scenario", true),
        ("bot", true),
        ("bot", false),
        ("player", true),
        ("bot", true),
        ("weapon", true),
    ];
    assert_eq!(found, expected);
    let health = &sheet.groups[4].fields[0];
    assert_eq!((health.label, health.unit), (Some("Health"), "HP"));
}

/// A number without a point in the file is a whole one.
#[test]
fn whole_numbers_are_known() {
    let kinds = |value: &str| {
        let (sheet, _) = change(&[setting("top", "Timelimit", value)]).expect("it is a number");
        sheet.groups[0].fields[0].kind
    };
    assert_eq!([kinds("60.0"), kinds("60")], ["number", "whole"]);
}

/// Items are where a player sees them, so the scale of the map counts.
#[test]
fn items_have_the_scale_of_the_map() {
    let (sheet, _) = change(&[]).expect("nothing changes");
    assert_eq!(sheet.items[0].middle, [2.0, 4.0, 6.0]);
    let place = Change::Place {
        item: "0".to_owned(),
        middle: [20.0, 4.0, 6.0],
        size: [1.0; 3],
        turn: [0.0; 3],
    };
    let (_, text) = change(&[place]).expect("the place is valid");
    assert!(text.contains("\"location\":\"10.000000, 2.000000, 3.000000\""));
    assert!(text.contains("\"scale\":\"1.0, 1.0, 1.0\""));
}
