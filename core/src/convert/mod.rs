//! Conversion between the games' scenarios, and the report of what was lost.

use std::collections::HashSet;
use std::error::Error;
use std::fmt;

use crate::formats::aimbeast;
use crate::formats::kovaaks::Document;

mod from_kovaaks;
mod to_aimbeast;

/// Converts a KovaaKs scenario's session settings, scoring and kill limit. The
/// names of its map, character and bots are copied, but not their content.
pub fn kovaaks_to_aimbeast(
    document: &Document,
) -> Result<(aimbeast::Scenario, Report), MissingKey> {
    let mut report = Report::default();
    let source = from_kovaaks::Source::new(document);
    let scenario = to_aimbeast::write(&source.read(&mut report)?, &mut report);
    source.account_for_rest(&mut report);
    Ok((scenario, report))
}

/// A key without which the new file could not be loaded is missing or empty.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MissingKey(pub &'static str);

impl fmt::Display for MissingKey {
    /// Names the key.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the scenario has no {}", self.0)
    }
}

impl Error for MissingKey {}

/// What became of every setting and section of the source.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// Everything that is not at its default.
    pub entries: Vec<Entry>,
    /// How many settings are at their defaults.
    pub defaults: usize,
}

impl Report {
    /// Adds an entry for source keys.
    fn add(&mut self, keys: &[&str], target: Option<String>, reasons: &[&'static str]) {
        let mut seen = HashSet::new();
        self.entries.push(Entry {
            sources: keys
                .iter()
                .filter(|key| seen.insert(**key))
                .map(|key| (*key).to_owned())
                .collect(),
            target,
            reasons: reasons.to_vec(),
        });
    }
}

impl fmt::Display for Report {
    /// Writes one block for each outcome, then the number of defaults.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for outcome in [
            Outcome::Converted,
            Outcome::Approximated,
            Outcome::NotConverted,
        ] {
            let mut entries = self.entries.iter().filter(|e| e.outcome() == outcome);
            if let Some(first) = entries.next() {
                write!(f, "{outcome}:\n{first}")?;
                entries.try_for_each(|entry| write!(f, "{entry}"))?;
            }
        }
        writeln!(f, "{} settings are at their defaults.", self.defaults)
    }
}

/// What became of some settings or profile sections.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Settings with their values, or sections with their profile names. It is
    /// empty if the entry is about the scenario as a whole.
    pub sources: Vec<String>,
    /// What the new file has instead, or nothing if it has no equivalent.
    pub target: Option<String>,
    /// Why the target is missing or differs from the source.
    pub reasons: Vec<&'static str>,
}

impl Entry {
    /// Classifies the entry.
    pub fn outcome(&self) -> Outcome {
        match (&self.target, self.reasons.as_slice()) {
            (None, _) => Outcome::NotConverted,
            (Some(_), []) => Outcome::Converted,
            (Some(_), _) => Outcome::Approximated,
        }
    }
}

impl fmt::Display for Entry {
    /// Writes the sources and target in one line, and each reason in its own.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sources = match self.sources.as_slice() {
            [] => "the whole scenario".to_owned(),
            sources => sources.join(", "),
        };
        match &self.target {
            Some(target) => writeln!(f, "  {sources} -> {target}")?,
            None => writeln!(f, "  {sources}")?,
        }
        self.reasons
            .iter()
            .try_for_each(|reason| writeln!(f, "      {reason}"))
    }
}

/// How well something was converted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The new file has an equivalent.
    Converted,
    /// The new file has something that behaves differently.
    Approximated,
    /// The new file has nothing like it.
    NotConverted,
}

impl fmt::Display for Outcome {
    /// Writes the outcome as a heading.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Converted => "Converted",
            Self::Approximated => "Approximated",
            Self::NotConverted => "Not converted",
        })
    }
}

#[cfg(test)]
mod tests;
