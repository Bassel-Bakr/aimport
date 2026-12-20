//! The profile sections that a new scenario needs, and their names.

use super::clean;
use crate::games::kovaaks::format::{Line, Section};
use crate::tables;

/// A setting and its value.
pub(super) type Pair = (&'static str, String);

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

/// A kind of profile sections with the values that most files have.
pub(super) struct Template {
    /// Name of the sections, without the brackets.
    pub name: &'static str,
    /// Every key with its value, in the order of the game.
    pub pairs: Vec<(&'static str, &'static str)>,
}

impl Template {
    /// Builds a template with the content of its table.
    pub fn new(name: &'static str, table: &'static str) -> Self {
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
pub(super) struct Sections {
    /// The sections so far.
    all: Vec<NewSection>,
}

impl Sections {
    /// Adds a profile and returns its name, which no other profile of its kind
    /// has. Equal profiles with the same name are only added once.
    pub fn add(&mut self, template: &Template, name: &str, changes: Vec<Pair>) -> String {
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
    pub fn into_sections(mut self) -> Vec<Section> {
        let rank = |section: &NewSection| ORDER.iter().position(|kind| *kind == section.kind);
        self.all.sort_by_key(rank);
        let sections = self.all.into_iter().map(|section| {
            let name = section.name;
            let lines = section.pairs.into_iter().map(|(key, value)| Line::Pair {
                value: if key == "Name" { name.clone() } else { value },
                key: key.to_owned(),
            });
            Section {
                name: section.kind.to_owned(),
                lines: lines.chain([Line::Other(String::new())]).collect(),
            }
        });
        sections.collect()
    }
}

/// Shows a profile as a report does.
pub(super) fn show(template: &Template, name: &str) -> String {
    format!("[{}] {name}", template.name)
}

/// Builds the name of a profile. Lists of names have separators that no name may
/// contain.
fn profile_name(name: &str) -> String {
    let name = clean(name).replace([';', ','], "_");
    let name = name.trim();
    if name.is_empty() {
        "Unnamed".to_owned()
    } else {
        name.to_owned()
    }
}

/// Tests for the names and the order of sections.
#[cfg(test)]
mod tests {
    use super::super::templates::{AIM, BOT, CHARACTER, DASH, DODGE, ROTATION, WEAPON};
    use super::*;
    use crate::games::kovaaks::kinds;

    /// Profiles that differ get different names, and equal ones share theirs.
    #[test]
    fn names_are_unique() {
        let mut sections = Sections::default();
        let mut add = |name: &str, health: &str| {
            sections.add(&CHARACTER, name, vec![("MaxHealth", health.to_owned())])
        };
        assert_eq!(add(" A;b,c\n", "1.0"), "A_b_c_");
        assert_eq!(add("a_B_C_", "1.0"), "A_b_c_");
        assert_eq!(add("a_B_C_", "2.0"), "a_B_C_ (2)");
        assert_eq!(add("", "1.0"), "Unnamed");
        assert_eq!(sections.add(&DODGE, "A_b_c_", Vec::new()), "A_b_c_");
        assert_eq!(sections.add(&BOT, "x", Vec::new()), "x");
        let sections = sections.into_sections();
        let kinds: Vec<_> = sections.iter().map(|section| &section.name).collect();
        let body = "Character Profile";
        assert_eq!(kinds, ["Bot Profile", body, body, body, "Dodge Profile"]);
        let name = Line::Pair {
            key: "Name".to_owned(),
            value: "x".to_owned(),
        };
        assert_eq!(sections[0].lines[0], name);
        assert_eq!(sections[0].lines.last(), Some(&Line::Other(String::new())));
    }

    /// The reader knows every key of a template, and nothing in one is lost.
    #[test]
    fn templates_have_no_losses() {
        for (template, kind) in [
            (&BOT, &kinds::BOT),
            (&ROTATION, &kinds::ROTATION),
            (&CHARACTER, &kinds::CHARACTER),
            (&DODGE, &kinds::DODGE),
            (&WEAPON, &kinds::WEAPON),
            (&DASH, &kinds::DASH),
        ] {
            assert_eq!(template.name, kind.name);
            let mut sections = Sections::default();
            sections.add(template, "a", Vec::new());
            let sections = sections.into_sections();
            let losses = kind.read(Some(&sections[0])).losses();
            assert_eq!(losses, Vec::<&str>::new(), "{}", kind.name);
        }
        assert_eq!(AIM.pairs[0].0, "Name");
        assert_eq!(AIM.pairs.len(), 29);
    }
}
