//! The profile sections that a new scenario needs, and their names.

#[cfg(test)]
mod tests;

use crate::file::format::{Line, Section};
use crate::file::text::clean;
use support::tables;

/// A setting and its value.
pub(crate) type Pair = (&'static str, String);

/// Kinds of sections in the order of the game.
const ORDER: [&str; 7] = [
    "Aim Profile",
    "Bot Profile",
    "Bot Rotation Profile",
    "Character Profile",
    "Dodge Profile",
    "Weapon Profile",
    "Movement Ability Profile",
];

/// Settings that are only written if they have a value, as in most files of the game.
const ONLY_IF_SET: [&str; 1] = ["PlaybackOnSpawn"];

/// A kind of profile sections with the values that most files have.
pub(crate) struct Template {
    /// Name of the sections, without the brackets.
    pub(crate) name: &'static str,
    /// Every key with its value, in the order of the game.
    pub(crate) pairs: Vec<(&'static str, &'static str)>,
}

impl Template {
    /// Builds a template with the content of its table.
    pub(crate) fn new(name: &'static str, table: &'static str) -> Self {
        Self {
            name,
            pairs: tables::read(table),
        }
    }

    /// Returns the settings of a section, of which some are changed.
    fn fill(&self, changes: Vec<Pair>) -> Vec<Pair> {
        let pairs = self.pairs.iter();
        let mut pairs: Vec<_> = pairs
            .map(|(key, value)| (*key, (*value).to_owned()))
            .collect();
        for (key, value) in changes {
            let mut pairs = pairs.iter_mut();
            let pair = pairs.find(|(known, _)| *known == key);
            pair.expect("the template has every key").1 = value;
        }
        pairs.retain(|(key, value)| !value.is_empty() || !ONLY_IF_SET.contains(key));
        pairs
    }
}

/// A section that is ready to be written.
#[derive(Debug, PartialEq)]
struct NewSection {
    /// Kind of the section.
    kind: &'static str,
    /// Name of the profile.
    name: String,
    /// The settings, of which the first one is an empty name.
    pairs: Vec<Pair>,
}

/// All sections of a new scenario.
#[derive(Debug, Default)]
pub(crate) struct Sections {
    /// The sections so far.
    all: Vec<NewSection>,
}

impl Sections {
    /// Adds a profile and returns its name, which no other profile of its kind
    /// has. Equal profiles with the same name are only added once.
    pub(crate) fn add(&mut self, template: &Template, name: &str, changes: Vec<Pair>) -> String {
        let pairs = template.fill(changes);
        let first = profile_name(name);
        let mut name = first.clone();
        let mut number = 1;
        while let Some(other) = self.find(template.name, &name) {
            if other.pairs == pairs {
                return other.name.clone();
            }
            number += 1;
            name = format!("{first} ({number})");
        }
        self.all.push(NewSection {
            kind: template.name,
            name: name.clone(),
            pairs,
        });
        name
    }

    /// Finds a profile, whose name may differ in case.
    fn find(&self, kind: &str, name: &str) -> Option<&NewSection> {
        let mut all = self.all.iter();
        all.find(|other| other.kind == kind && other.name.to_lowercase() == name.to_lowercase())
    }

    /// Returns the sections in the order of the game, each with a blank line
    /// after it.
    pub(crate) fn into_sections(mut self) -> Vec<Section<'static>> {
        let rank = |section: &NewSection| ORDER.iter().position(|kind| *kind == section.kind);
        self.all.sort_by_key(rank);
        let sections = self.all.into_iter().map(|section| {
            let name = section.name;
            let lines = section.pairs.into_iter().map(|(key, value)| Line::Pair {
                value: if key == "Name" { name.clone() } else { value }.into(),
                key: key.into(),
            });
            Section {
                name: section.kind.into(),
                lines: lines.chain([Line::Other("".into())]).collect(),
            }
        });
        sections.collect()
    }
}

/// Shows a profile as a report does.
pub(crate) fn show(template: &Template, name: &str) -> String {
    format!("[{}] {name}", template.name)
}

/// Builds the name of a profile. Lists of names have separators that no name may
/// contain.
pub(crate) fn profile_name(name: &str) -> String {
    let name = clean(name).replace([';', ','], "_");
    let name = name.trim();
    if name.is_empty() {
        "Unnamed".to_owned()
    } else {
        name.to_owned()
    }
}
