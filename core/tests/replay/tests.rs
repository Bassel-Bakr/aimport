//! Puts mistakes that the converter once made back into small conversions. Each has to be noticed.

use aimport_core::games::aimbeast::format::{Container, Record, SaveObject, TagValue, Value};
use aimport_core::games::aimbeast::schema::{Class, MAP, SCENARIO, WEAPON};
use aimport_core::games::{NewScenario, Part, find, find_nothing};

use super::known::{Known, Limits};
use super::space::{Turn, add};
use super::world::Place;
use super::{Outcome, rules};
use crate::common;

/// Height in centimetres by which the player once started too high.
const TOO_HIGH: f32 = 170.0;

/// Returns an object of a map.
fn object(kind: &str, name: &str, [place, scale]: [&str; 2], more: &str) -> String {
    format!(
        r#"{{"type":"{kind}","name":"{name}","location":"{place}","rotation":"0.0, 0.0, 0.0",
        "scale":"{scale}",{more}}}"#
    )
}

/// Returns a small scenario. The player stands on a floor in front of a wall, and shoots at two
/// bots without gravity. A kill fills the magazine.
fn scenario() -> String {
    let cube = r#""mesh":"Cube""#;
    let team = |team| format!(r#""properties":[{{"name":"TeamMask","value":{team}}}]"#);
    let objects = [
        object(
            "brush",
            "Default",
            ["-1000.0, -1000.0, -50.0", "20.0, 20.0, 0.5"],
            cube,
        ),
        object(
            "brush",
            "Default",
            ["1000.0, -1000.0, 0.0", "0.5, 20.0, 6.0"],
            cube,
        ),
        object(
            "gameObject",
            "SpawnPoint",
            ["0.0, 0.0, 0.0", "1.0, 1.0, 1.0"],
            &team(1),
        ),
        object(
            "gameObject",
            "SpawnPoint",
            ["800.0, 100.0, 50.0", "1.0, 1.0, 1.0"],
            &team(2),
        ),
    ];
    format!(
        "Name=Small\nPlayerProfile=Me\nAddedBots=One.bot;Two.bot\nPlayerTeam=1\nBotTeams=2;2\n\
         MapName=Small.map\nScorePerKill=10\n\
         [Character Profile]\nName=Me\nWeaponProfileNames=Gun\nMainBBHeight=170\nMainBBRadius=30\n\
         MainBBHasHead=false\nCameraOffset=X=0.0 Y=0.0 Z=75.0\nGravity=1\nMaxSpeed=0\n\
         [Weapon Profile]\nName=Gun\nMagazineMax=6\nAmmoPerShot=1\nAmmoReloadedOnKill=6\n\
         DamagePerShot=100\n\
         [Bot Profile]\nName=One\nCharacterProfile=Body\n\
         [Bot Profile]\nName=Two\nCharacterProfile=Body\n\
         [Character Profile]\nName=Body\nMaxHealth=100\nMainBBHeight=100\nMainBBRadius=20\n\
         MainBBHasHead=false\nGravity=0\nMaxSpeed=0\n\
         [Map Data]\n{{\"objects\":[{}]}}",
        objects.join(",")
    )
}

/// Converts a scenario from the game with one extension to the other game.
#[track_caller]
fn convert(from: &str, source: &NewScenario, to: &str) -> NewScenario {
    let [from, to] = [from, to].map(|extension| find(extension).expect("the game is known"));
    let files = common::find_in(source);
    let converted = common::check_conversion(from, to, &source.content, &files);
    converted.expect("the scenario is valid").0
}

/// Returns the small scenario and its conversion to Aimbeast.
#[track_caller]
fn to_aimbeast() -> [NewScenario; 2] {
    with_conversion(&scenario())
}

/// Returns a scenario and its conversion to Aimbeast.
#[track_caller]
fn with_conversion(text: &str) -> [NewScenario; 2] {
    let source = NewScenario {
        content: text.as_bytes().to_vec(),
        parts: Vec::new(),
    };
    let new = convert("sce", &source, "scen");
    [source, new]
}

/// Returns the small scenario with a wall across the player's way that is this far ahead. Its name
/// is one of those of brushes.
fn with_wall(name: &str, ahead: f64) -> String {
    let place = format!("{ahead:.1}, -400.0, 0.0");
    let cube = r#""mesh":"Cube""#;
    let wall = object("brush", name, [&place, "0.1, 8.0, 6.0"], cube);
    scenario().replacen("\"objects\":[", &format!("\"objects\":[{wall},"), 1)
}

/// Changes the records of an Aimbeast file.
fn edit(file: &mut Vec<u8>, class: &Class, change: impl Fn(&mut Record)) {
    let container = Container::read(file).expect("the file is valid");
    let mut object = SaveObject::decode(&container.payload, class).expect("the file is valid");
    object.records.iter_mut().for_each(change);
    let payload = object.encode().expect("the file is valid");
    *file = Container::from(payload)
        .write()
        .expect("a buffer takes everything");
}

/// Returns the only file of a kind.
#[track_caller]
fn part<'a>(scenario: &'a mut NewScenario, class: &Class) -> &'a mut Vec<u8> {
    let mut parts = scenario.parts.iter_mut();
    let found: Option<&mut Part> = parts.find(|part| part.extension == class.extension);
    &mut found.expect("the file is there").content
}

/// Compares a scenario of KovaaKs with one of Aimbeast, or the other way round.
#[track_caller]
fn compare(from: &str, [before, after]: [&NewScenario; 2]) -> Outcome {
    let files = common::find_in(if from == "sce" { after } else { before });
    let outcome = if from == "sce" {
        super::compare(
            ("sce", &before.content, &find_nothing),
            ("scen", &after.content, &files),
        )
    } else {
        super::compare(
            ("scen", &before.content, &files),
            ("sce", &after.content, &find_nothing),
        )
    };
    outcome.expect("both scenarios are valid")
}

/// Asserts that a comparison found these mistakes and no others.
#[track_caller]
fn assert_mistakes(outcome: &Outcome, expected: &[&str]) {
    let mistakes = outcome.findings.iter().filter(|it| it.reason.is_none());
    let names: Vec<_> = mistakes.map(|it| it.name).collect();
    assert_eq!(names, expected, "{:?}", outcome.findings);
    assert!(outcome.unchecked.is_empty(), "{:?}", outcome.unchecked);
}

/// Replaces a text that must be there.
#[track_caller]
fn replace(scenario: &NewScenario, from: &str, to: &str) -> NewScenario {
    let text = String::from_utf8(scenario.content.clone()).expect("the file is text");
    assert!(text.contains(from), "{from} is not in {text}");
    NewScenario {
        content: text.replacen(from, to, 1).into_bytes(),
        parts: Vec::new(),
    }
}

/// Nothing is wrong with the small scenario in either direction.
#[test]
fn right_conversions_pass() {
    let [source, new] = to_aimbeast();
    assert_mistakes(&compare("sce", [&source, &new]), &[]);
    let back = convert("scen", &new, "sce");
    assert_mistakes(&compare("scen", [&new, &back]), &[]);
}

/// A player who starts too high falls at the start in both games.
#[test]
fn high_starts_are_noticed() {
    let [source, mut new] = to_aimbeast();
    let back = convert("scen", &new, "sce");
    let offset = "SpawnOffsetMin=X=0.000 Y=0.000 Z=-170.000";
    let high = replace(&back, offset, "SpawnOffsetMin=X=0.000 Y=0.000 Z=170.000");
    assert_mistakes(&compare("scen", [&new, &high]), &[rules::FALLS]);
    edit(part(&mut new, &MAP), &MAP, |record| {
        let Value::Structs(array) = &mut record.value else {
            return;
        };
        if record.name.to_string() != "PSpawnPointsTransform" {
            return;
        }
        for tag in array.elements.iter_mut().flatten() {
            if let (TagValue::Vector([_, _, up]), "Translation") =
                (&mut tag.value, tag.name.to_string().as_str())
            {
                *up += TOO_HIGH;
            }
        }
    });
    assert_mistakes(&compare("sce", [&source, &new]), &[rules::FALLS]);
}

/// Removes the first thing of each list whose name starts with a text.
fn remove_first(record: &mut Record, start: &str) {
    if !record.name.to_string().starts_with(start) {
        return;
    }
    match &mut record.value {
        Value::Strs(list) => drop(list.remove(0)),
        Value::Ints(list) => drop(list.remove(0)),
        Value::Floats(list) => drop(list.remove(0)),
        Value::Structs(list) => drop(list.elements.remove(0)),
        _ => {}
    }
}

/// A player without a floor falls for ever and sees that it is gone.
#[test]
fn missing_floors_are_noticed() {
    let [source, mut new] = to_aimbeast();
    edit(part(&mut new, &MAP), &MAP, |record| {
        remove_first(record, "Objects")
    });
    let expected = [rules::FALLS, rules::VIEW];
    assert_mistakes(&compare("sce", [&source, &new]), &expected);
}

/// A bot of the source that nobody can shoot at is missing.
#[test]
fn missing_targets_are_noticed() {
    let [source, mut new] = to_aimbeast();
    edit(&mut new.content, &SCENARIO, |record| {
        remove_first(record, "Bots")
    });
    assert_mistakes(&compare("sce", [&source, &new]), &[rules::TARGETS]);
}

/// A hit that fills the magazine must have something that does the same in KovaaKs.
#[test]
fn missing_bullets_are_noticed() {
    let [_, mut new] = to_aimbeast();
    edit(part(&mut new, &WEAPON), &WEAPON, |record| {
        match record.name.to_string().as_str() {
            "RefillAmmoOnHit?" => record.value = Value::Bool(true),
            "RefillAmmoOnKill?" => record.value = Value::Bool(false),
            _ => {}
        }
    });
    let back = convert("scen", &new, "sce");
    assert_mistakes(&compare("scen", [&new, &back]), &[]);
    let empty = replace(&back, "AmmoReloadedOnKill=6", "AmmoReloadedOnKill=0");
    assert_mistakes(&compare("scen", [&new, &empty]), &[rules::BULLETS]);
}

/// Aimbeast only puts back whole bullets, so part of a shot may be rounded, but nothing else may
/// differ.
#[test]
fn parts_of_bullets_are_rounded() {
    let text = scenario().replace("AmmoPerShot=1\n", "AmmoPerShot=2\n");
    let text = text.replace("AmmoReloadedOnKill=6", "AmmoReloadedOnKill=3");
    let [source, mut new] = with_conversion(&text);
    for (amount, mistakes) in [(2, &[][..]), (1, &[rules::BULLETS]), (3, &[rules::MORE])] {
        edit(part(&mut new, &WEAPON), &WEAPON, |record| {
            match record.name.to_string().as_str() {
                "RefillAmmoOnKill?" => record.value = Value::Bool(false),
                "RefillAmmoOnKillAmount" => record.value = Value::Int(amount),
                _ => {}
            }
        });
        assert_mistakes(&compare("sce", [&source, &new]), mistakes);
    }
}

/// A wall that stops nothing is kept, unless it would stop shots. Anything else is noticed.
#[test]
fn walls_that_stop_nothing_are_noticed() {
    let name = "DefaultNoCollision";
    for ahead in [-900.0, 900.0] {
        let [source, new] = with_conversion(&with_wall(name, ahead));
        let outcome = compare("sce", [&source, &new]);
        assert!(outcome.findings.is_empty(), "{:?}", outcome.findings);
        let [_, without] = to_aimbeast();
        assert_mistakes(&compare("sce", [&source, &without]), &[rules::VIEW]);
    }
    let [source, new] = with_conversion(&with_wall(name, 400.0));
    let outcome = compare("sce", [&source, &new]);
    assert_mistakes(&outcome, &[]);
    assert_eq!(outcome.findings.len(), 1, "{:?}", outcome.findings);
    let [_, solid] = with_conversion(&with_wall("Default", 400.0));
    assert_mistakes(&compare("sce", [&source, &solid]), &[rules::LINES]);
}

/// A turned line and a level square allow every sum of their steps, and nothing else.
#[test]
fn places_are_sums_of_two_boxes() {
    let turn = Turn::rotator([0.0, 0.0, 30.0]);
    let place = Place {
        middle: [500.0, 0.0, 0.0],
        turn,
        half: [100.0, 0.0, 0.0],
        spread: [10.0, 10.0, 0.0],
    };
    for (along, aside, expected) in [
        ([100.0, 0.0, 0.0], [10.0, -10.0, 0.0], 0.0),
        ([100.0, 0.0, 0.0], [-10.0, 10.0, 0.0], 0.0),
        ([0.0, 30.0, 0.0], [-10.0, 10.0, 0.0], 30.0),
        ([0.0, 0.0, 0.0], [-40.0, 40.0, 0.0], 40.98),
    ] {
        let point = add(place.middle, add(turn.apply(along), aside));
        let gap = place.gap(point);
        assert!((gap - expected).abs() < 0.1, "{along:?} {aside:?}: {gap}");
    }
}

/// A list with one known mistake in one scenario.
static EXAMPLE: Limits = Limits {
    known: &[Known {
        cause: "an example",
        findings: &[rules::TARGETS],
        scenarios: &["Example"],
    }],
    unchecked: &[],
};

/// A new mistake fails the check of all scenarios, and so does a known one that is gone.
#[test]
fn known_mistakes_have_to_stay_true() {
    let [source, mut new] = to_aimbeast();
    let fixed = ("Example".to_owned(), compare("sce", [&source, &new]));
    let failures = EXAMPLE.judge(&[fixed]);
    assert_eq!(failures.len(), 1, "{failures:?}");
    edit(&mut new.content, &SCENARIO, |record| {
        remove_first(record, "Bots")
    });
    let broken = || compare("sce", [&source, &new]);
    let failures = EXAMPLE.judge(&[("Example".to_owned(), broken())]);
    assert!(failures.is_empty(), "{failures:?}");
    let all = ["Example", "Small"].map(|name| (name.to_owned(), broken()));
    let failures = EXAMPLE.judge(&all);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].starts_with("Small"), "{failures:?}");
}
