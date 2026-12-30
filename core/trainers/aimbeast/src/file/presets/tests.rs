//! Tests for what records have that a file lacks.

use super::*;
use crate::file::schema::CLASSES;
use std::path::Path;

/// The classes with first values, with the names of their files in the decompiled code.
const KNOWN: [(&Class, &str); 3] = [(&BOT, "Bot"), (&MOVEMENT, "LMP"), (&WEAPON, "Weapon")];

/// Returns a value as the decompiled code writes it, but numbers without their form.
fn told(value: Preset) -> String {
    match value {
        Preset::Flag(flag) => if flag { "True" } else { "False" }.to_owned(),
        Preset::Whole(number) => f64::from(number).to_string(),
        Preset::Number(number) => number.to_string(),
        Preset::Text(text) => text.to_owned(),
        Preset::NoStructs { name, .. } => name.to_owned(),
    }
}

/// Each class has these records, and no other class has first values here.
#[test]
fn classes_have_their_first_values() {
    for class in CLASSES {
        let count = firsts(class).len();
        let is_known = KNOWN
            .iter()
            .any(|(known, _)| known.extension == class.extension);
        assert_eq!(count > 0, is_known, "{}", class.extension);
        for (name, _) in firsts(class) {
            assert!(class.kind(name).is_some(), "{} {name}", class.extension);
        }
    }
}

/// They are all of those that the classes of the game list, one by one. A computer without the decompiled code has nothing to compare.
#[test]
fn first_values_are_those_of_the_game() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../decompiled/aimbeast");
    for (class, name) in KNOWN {
        let Ok(text) = std::fs::read_to_string(folder.join(format!("{name}.defaults.txt"))) else {
            continue;
        };
        let lines = text
            .lines()
            .filter_map(|line| line.trim().split_once("[0] = "));
        let game = lines.map(|(key, value)| {
            let value = match value.parse::<f32>() {
                Ok(number) => number.to_string(),
                Err(_) => value.to_owned(),
            };
            (key.to_owned(), value)
        });
        let own = firsts(class).iter();
        let own = own.map(|(key, value)| ((*key).to_owned(), told(*value)));
        assert_eq!(own.collect::<Vec<_>>(), game.collect::<Vec<_>>(), "{name}");
    }
}
