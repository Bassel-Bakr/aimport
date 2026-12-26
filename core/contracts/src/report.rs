//! The report of what a conversion kept, changed and lost.

use std::collections::HashSet;
use std::hash::Hash;
use std::{fmt, mem};

use crate::scenario::Sourced;

/// Reason for a setting that the writer did not report, because its game has
/// nothing for this part of the neutral scenario.
pub const UNHANDLED: &str = "AimPort does not convert this setting to the new file's game yet";

/// What [`NO_POINTS`] is about.
pub const SCORE: &str = "the score";

/// Reason for a scenario in which nothing gives points anymore.
pub const NO_POINTS: &str = "nothing that gives points was converted, so every run scores 0";

/// What became of every setting and section of the source.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// Everything that is not at its default.
    pub entries: Vec<Entry>,
    /// How many settings are at their defaults.
    pub defaults: usize,
    /// Sources that are in the neutral scenario and that no entry may have yet.
    expected: Vec<String>,
}

impl Report {
    /// Adds an entry for some sources, or for the scenario as a whole if there
    /// are none. An entry that is there already is not added again.
    pub fn add(&mut self, sources: &[String], target: Option<String>, reasons: &[&'static str]) {
        let entry = Entry {
            sources: without_repeats(sources),
            target,
            reasons: without_repeats(reasons),
        };
        if !self.entries.contains(&entry) {
            self.entries.push(entry);
        }
    }

    /// Adds what became of a value, unless no setting of the source decided it.
    /// The caveats of the value are reasons too.
    pub fn add_value<T>(
        &mut self,
        value: &Sourced<T>,
        target: Option<String>,
        reasons: &[&'static str],
    ) {
        if !value.sources.is_empty() {
            let reasons = [value.caveats.as_slice(), reasons].concat();
            self.add(&value.sources, target, &reasons);
        }
    }

    /// Notes sources that are in the neutral scenario, so the writer must report them.
    pub fn expect(&mut self, sources: Vec<String>) {
        self.expected.extend(sources);
    }

    /// Reports the expected sources that the writer left out.
    pub fn finish(&mut self) {
        for source in mem::take(&mut self.expected) {
            let mut entries = self.entries.iter();
            if !entries.any(|entry| entry.sources.contains(&source)) {
                self.add(&[source], None, &[UNHANDLED]);
            }
        }
    }
}

/// Copies the first one of equal items.
fn without_repeats<T: Clone + Eq + Hash>(items: &[T]) -> Vec<T> {
    let mut seen = HashSet::new();
    let items = items.iter().filter(|item| seen.insert(*item));
    items.cloned().collect()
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
