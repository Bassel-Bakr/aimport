//! The files that a new scenario needs next to it, and their names.

#[cfg(test)]
mod tests;

use std::error::Error;

use crate::file::format::Container;
use crate::file::format::FString;
use crate::file::format::Record;
use crate::file::format::SaveHeader;
use crate::file::format::SaveObject;
use crate::file::format::StructArray;
use crate::file::format::Value;
use crate::file::presets::Preset;
use crate::file::schema::Class;
use contracts::Part;
use contracts::trainer::is_allowed;
use contracts::trainer::is_device;

/// Longest part of a scenario's name in the name of another file.
const SCENARIO_CHARACTERS: usize = 100;

/// Longest part of a profile's name in the name of its file.
const PROFILE_CHARACTERS: usize = 80;

/// A record's name and value.
pub(crate) type NamedValue = (&'static str, Value);

/// Builds a value from text of this program.
pub(crate) fn text(text: &'static str) -> Value {
    Value::Str(text.into())
}

/// Builds a value from text that a scenario has.
pub(crate) fn scenario_text(text: &str) -> Value {
    Value::Str(FString::new(text))
}

/// Builds a number value. One that is too large becomes the largest.
pub(crate) fn number(number: f64) -> Value {
    let largest = f64::from(f32::MAX);
    Value::Float(number.clamp(-largest, largest) as f32)
}

/// Writes a file with some records.
pub(crate) fn encode(class: &Class, records: Vec<NamedValue>) -> Result<Vec<u8>, Box<dyn Error>> {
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

/// Returns the records of a table with some of the values replaced, and others
/// that are only in files that need them.
fn fill(presets: &'static [(&'static str, Preset)], changes: Vec<NamedValue>) -> Vec<NamedValue> {
    let value = |preset: &Preset| match *preset {
        Preset::Flag(flag) => Value::Bool(flag),
        Preset::Whole(number) => Value::Int(number),
        Preset::Number(number) => Value::Float(number),
        Preset::Text(value) => text(value),
        Preset::NoStructs { name, struct_name } => Value::Structs(StructArray {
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
        match records.iter_mut().find(|(known, _)| *known == name) {
            Some(record) => record.1 = value,
            None => records.push((name, value)),
        }
    }
    records
}

/// The files that a scenario needs, all with names that start with its name.
pub(crate) struct Parts {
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
        if is_allowed(character) {
            character
        } else {
            '_'
        }
    });
    name.collect::<String>().trim().to_owned()
}
