//! Tests for numbers below 0, which KovaaKs takes as they are written (0x1411a03e0, docs/porting-followup.md, C-107).

use super::*;

/// A scenario in which nearly every kind of section does something.
const ALL: &str = "\
    [Character Profile]\nName=Me\nMaxSpeed=300\nWeaponProfileNames=Gun;;\n\
    [Weapon Profile]\nName=Gun\nMagazineMax=10\nAmmoPerShot=1\n\
    [Bot Profile]\nName=A\nCharacterProfile=Body\nDodgeProfileNames=Dodge\nUseWeapons=true\nAimingProfileNames=Aim\n\
    [Character Profile]\nName=Body\nMaxSpeed=500\nWeaponProfileNames=Gun\nAbilityProfileNames=Dash.abilmov;Hit.abilmelee;Run.abilsprint;Fuse.abilwep\n\
    [Dodge Profile]\nName=Dodge\nToggleForwardBack=true\nJumpFrequency=0.5\nCrouchOnGroundFrequency=0.5\n\
    [Aim Profile]\nName=Aim\n\
    [Movement Ability Profile]\nName=Dash\n\
    [Melee Ability Profile]\nName=Hit\nFlatKnockbackHorizontal=300\n\
    [Sprint Ability Profile]\nName=Run\nAbilityDuration=1\n\
    [Weapon Ability Profile]\nName=Fuse\nWeaponProfile=Gun\n";

/// The tables of the settings with the names of their sections.
const TABLES: [(&str, &str); 9] = [
    ("Character Profile", "character"),
    ("Weapon Profile", "weapon"),
    ("Bot Profile", "bot"),
    ("Dodge Profile", "dodge"),
    ("Aim Profile", "aim"),
    ("Movement Ability Profile", "dash"),
    ("Melee Ability Profile", "melee"),
    ("Sprint Ability Profile", "sprint"),
    ("Weapon Ability Profile", "weapon_ability"),
];

/// Returns the settings of a table whose usual values are numbers.
fn numbers(table: &str) -> Vec<&'static str> {
    let groups: Vec<support::settings::Group> =
        constants::read(&format!("kovaaks/settings/{table}"));
    groups
        .iter()
        .flat_map(support::settings::Group::numbers)
        .collect()
}

/// Returns what is wrong about the conversion of a scenario: a word about a number that nobody can use, or something new that is no number.
fn problems(text: &str, case: &str) -> Vec<String> {
    let files = convert_text(text);
    let report = files.report.to_string();
    let mut problems = Vec::new();
    if report.contains("unusable number") {
        problems.push(format!("{case}: the report names an unusable number"));
    }
    let contents = files
        .parts
        .iter()
        .map(|(_, part)| part)
        .chain([&files.scenario]);
    for record in contents.flat_map(|content| &content.records) {
        let value = format!("{:?}", record.value);
        let is_lost = ["NaN", "(inf", "(-inf", " inf", " -inf", "[inf", "[-inf"]
            .iter()
            .any(|it| value.contains(it));
        if is_lost {
            problems.push(format!("{case}: {} is {value}", record.name));
        }
    }
    problems
}

/// Every number of every section can be below 0.
#[test]
fn all_numbers_can_be_below_zero() {
    let mut found = Vec::new();
    for (section, table) in TABLES {
        for key in numbers(table) {
            let head = format!("[{section}]\n");
            for value in ["-1", "-250"] {
                let mut sections = String::new();
                for part in ALL.split_inclusive('\n') {
                    sections.push_str(part);
                    if part.starts_with("Name=") && sections.rfind('[') == sections.rfind(&head) {
                        sections.push_str(&format!("{key}={value}\n"));
                    }
                }
                let text = format!("{TOP}\n{sections}[Map Data]\nreflex map version 8");
                found.extend(problems(&text, &format!("{section} {key}={value}")));
            }
        }
    }
    assert!(found.is_empty(), "\n{}", found.join("\n"));
}

/// So can every number of a scenario.
#[test]
fn numbers_of_scenarios_can_be_below_zero() {
    let mut found = Vec::new();
    for key in numbers("scenario") {
        for value in ["-1", "0"] {
            let text = format!("{TOP}{key}={value}\n\n{ALL}[Map Data]\nreflex map version 8");
            found.extend(problems(&text, &format!("{key}={value}")));
        }
    }
    assert!(found.is_empty(), "\n{}", found.join("\n"));
}
