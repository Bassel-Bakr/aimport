//! The files that a new scenario needs next to it, and their names.

use std::error::Error;

use super::format::{Container, Record, SaveHeader, SaveObject, StructArray, Value};
use super::presets::Preset;
use super::schema::Class;
use crate::games::Part;

/// Longest part of a scenario's name in the name of another file.
const SCENARIO_CHARACTERS: usize = 100;

/// Longest part of a profile's name in the name of its file.
const PROFILE_CHARACTERS: usize = 80;

/// Characters that Windows does not allow in file names.
const FORBIDDEN: &str = "<>:\"/\\|?*";

/// File names that Windows keeps for devices, whatever the extension is. The
/// numbered ones are not here.
const DEVICES: [&str; 4] = ["CON", "PRN", "AUX", "NUL"];

/// A record's name and value.
pub(super) type NamedValue = (&'static str, Value);

/// Builds a text value.
pub(super) fn text(text: &str) -> Value {
    Value::Str(text.into())
}

/// Builds a number value. One that is too large becomes the largest.
pub(super) fn number(number: f64) -> Value {
    let largest = f64::from(f32::MAX);
    Value::Float(number.clamp(-largest, largest) as f32)
}

/// Writes a file with some records.
pub(super) fn encode(class: &Class, records: Vec<NamedValue>) -> Result<Vec<u8>, Box<dyn Error>> {
    let records = records.into_iter().map(|(name, value)| Record {
        name: name.into(),
        value,
    });
    let object = SaveObject {
        header: SaveHeader {
            class_path: class.path.into(),
            ..SaveHeader::default()
        },
        records: records.collect(),
    };
    Ok(Container::from(object.encode()?).write()?)
}

/// Returns the records of a table with some of the values replaced.
fn fill(presets: &'static [(&'static str, Preset)], changes: Vec<NamedValue>) -> Vec<NamedValue> {
    let value = |preset: &Preset| match *preset {
        Preset::Flag(flag) => Value::Bool(flag),
        Preset::Whole(number) => Value::Int(number),
        Preset::Number(number) => Value::Float(number),
        Preset::Text(value) => text(value),
        Preset::NoStructs(name, struct_name) => Value::Structs(StructArray {
            name: name.into(),
            array_index: 0,
            struct_name: struct_name.into(),
            guid: [0; 16],
            elements: Vec::new(),
        }),
    };
    let records = presets.iter();
    let mut records: Vec<_> = records
        .map(|(name, preset)| (*name, value(preset)))
        .collect();
    for (name, value) in changes {
        let mut records = records.iter_mut();
        let record = records.find(|(known, _)| *known == name);
        record.expect("the table has every record").1 = value;
    }
    records
}

/// The files that a scenario needs, all with names that start with its name.
pub(super) struct Parts {
    /// Name of the scenario.
    scenario: String,
    /// The files so far.
    files: Vec<Part>,
}

impl Parts {
    /// Starts without any file.
    pub fn new(scenario: &str) -> Self {
        Self {
            scenario: scenario.to_owned(),
            files: Vec::new(),
        }
    }

    /// Adds the file of a profile and returns its name without the extension.
    /// The file has all records of a table, of which some are changed. Equal
    /// files with the same name are only added once.
    pub fn add(
        &mut self,
        class: &Class,
        profile: &str,
        presets: &'static [(&'static str, Preset)],
        changes: Vec<NamedValue>,
    ) -> Result<String, Box<dyn Error>> {
        self.add_records(class, profile, fill(presets, changes))
    }

    /// Adds a file with some records like [`Self::add`], which says the rest.
    pub fn add_records(
        &mut self,
        class: &Class,
        profile: &str,
        records: Vec<NamedValue>,
    ) -> Result<String, Box<dyn Error>> {
        let content = encode(class, records)?;
        let first = file_name(&self.scenario, profile);
        let mut name = first.clone();
        let mut number = 1;
        while let Some(other) = self.find(class, &name) {
            if other.content == content {
                return Ok(other.name.clone());
            }
            number += 1;
            name = format!("{first} ({number})");
        }
        self.files.push(Part {
            name: name.clone(),
            extension: class.extension,
            content,
        });
        Ok(name)
    }

    /// Finds the file with a name, in any case as on Windows.
    fn find(&self, class: &Class, name: &str) -> Option<&Part> {
        let mut files = self.files.iter();
        files.find(|file| {
            file.extension == class.extension && file.name.to_lowercase() == name.to_lowercase()
        })
    }

    /// Returns all files.
    pub fn into_files(self) -> Vec<Part> {
        self.files
    }
}

/// Builds a file name that Windows allows from the names of the scenario and
/// the profile.
fn file_name(scenario: &str, profile: &str) -> String {
    let scenario = shorten(scenario, SCENARIO_CHARACTERS);
    let profile = shorten(profile, PROFILE_CHARACTERS);
    let name = format!("{scenario} - {profile}");
    let name = name.trim_matches([' ', '.']);
    if is_device(name) {
        format!("_{name}")
    } else {
        name.to_owned()
    }
}

/// Cuts a name, and replaces the characters that Windows does not allow.
fn shorten(name: &str, characters: usize) -> String {
    let name = name.trim().chars().take(characters);
    let name = name.map(|character| {
        if FORBIDDEN.contains(character) || character.is_control() {
            '_'
        } else {
            character
        }
    });
    name.collect::<String>().trim().to_owned()
}

/// Tells whether Windows takes a file name for a device.
fn is_device(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default();
    let stem = stem.trim_end().to_uppercase();
    let port = stem.strip_prefix("COM").or(stem.strip_prefix("LPT"));
    let is_port = port.is_some_and(|port| port.chars().count() == 1);
    is_port || DEVICES.contains(&stem.as_str())
}

/// Tests for the names of the files.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::aimbeast::presets::MOVEMENT_RECORDS;
    use crate::games::aimbeast::schema::MOVEMENT;

    /// Names are valid on Windows and keep both names.
    #[test]
    fn names_are_valid_on_windows() {
        for (scenario, profile, expected) in [
            ("Box", "target", "Box - target"),
            (" A/B: \"C\"? ", "<x>|*\\", "A_B_ _C__ - _x____"),
            ("Box", "target 0.5.. ", "Box - target 0.5"),
            ("nul.txt", "a", "_nul.txt - a"),
            ("COM1.x", "a", "_COM1.x - a"),
            ("", "", "-"),
        ] {
            assert_eq!(file_name(scenario, profile), expected);
        }
        let long = file_name(&"é".repeat(300), &"b".repeat(300));
        assert_eq!(long, format!("{} - {}", "é".repeat(100), "b".repeat(80)));
    }

    /// Every number that is written is finite.
    #[test]
    fn numbers_are_finite() {
        assert_eq!(number(1.5), Value::Float(1.5));
        assert_eq!(number(1e300), Value::Float(f32::MAX));
        assert_eq!(number(f64::NEG_INFINITY), Value::Float(f32::MIN));
    }

    /// Files with the same name get a number unless they are equal.
    #[test]
    fn names_are_unique() {
        let mut parts = Parts::new("Box");
        let mut add = |name, weight| {
            let changes = vec![("LeftWeight", number(weight))];
            let added = parts.add(&MOVEMENT, name, &MOVEMENT_RECORDS, changes);
            added.expect("the file is small")
        };
        assert_eq!(add("target", 1.0), "Box - target");
        assert_eq!(add("target", 1.0), "Box - target");
        assert_eq!(add("TARGET", 2.0), "Box - TARGET (2)");
        assert_eq!(add("target", 3.0), "Box - target (3)");
        assert_eq!(add("target", 2.0), "Box - TARGET (2)");
        assert_eq!(parts.into_files().len(), 3);
    }
}
