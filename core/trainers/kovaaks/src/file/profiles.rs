//! Finds the profile sections of a file by their names (docs/kovaaks-sce-format.md, section 3.4).

use crate::file::format::{Line, Section};
use crate::file::kinds::{CHARACTER, Kind};
use contracts::scenario::Sourced;
use support::settings::{Settings, shorten};

/// Reason for a profile that the file does not have.
const MISSING: &str = "the file has no profile with this name, so a plain one is used";

/// The profile sections of a scenario.
pub(crate) struct Profiles<'a> {
    /// All sections in their order.
    pub(crate) sections: &'a [Section<'a>],
}

impl<'a> Profiles<'a> {
    /// Takes the sections of a file.
    pub(crate) fn new(sections: &'a [Section<'a>]) -> Self {
        Self { sections }
    }

    /// Finds a profile. An exact match of the name wins over one that only
    /// differs in case.
    pub(crate) fn section(&self, kind: &Kind, name: &str) -> Option<&'a Section<'a>> {
        let sections = self.sections.iter();
        let mut sections = sections.filter(|section| section.name == kind.name);
        let exact = sections.clone().find(|found| section_name(found) == name);
        exact.or_else(|| sections.find(|found| section_name(found).eq_ignore_ascii_case(name)))
    }

    /// Reads a profile, with everything that the neutral scenario cannot have as caveats.
    /// If it is missing, the settings with its name are the sources, and
    /// everything is at its default.
    pub(crate) fn find(
        &self,
        kind: &'static Kind,
        name: &str,
        named_by: &[String],
    ) -> Sourced<Settings<'a>> {
        let section = self.section(kind, name);
        let profile = kind.read(section);
        match section {
            Some(section) => Sourced {
                sources: vec![show(kind.name, section)],
                caveats: profile.losses(),
                value: profile,
            },
            None => Sourced {
                sources: named_by.to_vec(),
                caveats: vec![MISSING],
                value: profile,
            },
        }
    }

    /// Reads the settings of a character. If it is missing, they are at their
    /// defaults.
    pub(crate) fn character(&self, name: &str) -> Settings<'a> {
        CHARACTER.read(self.section(&CHARACTER, name))
    }
}

/// Returns the name of a section.
pub(crate) fn section_name<'a>(section: &'a Section) -> &'a str {
    let mut lines = section.lines.iter().rev();
    let name = lines.find_map(|line| match line {
        Line::Pair { key, value } if key.eq_ignore_ascii_case("Name") => Some(value.as_ref()),
        _ => None,
    });
    name.unwrap_or_default()
}

/// Shows a section as a report does.
pub(crate) fn show(kind: &str, section: &Section) -> String {
    let name = match section_name(section) {
        "" => "(no name)",
        name => name,
    };
    format!("[{}] {}", shorten(kind), shorten(name))
}
