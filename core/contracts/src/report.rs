//! The report of what a conversion kept, changed and lost.

#[cfg(test)]
mod tests;

use crate::choices::Choice;
use std::collections::HashSet;
use std::hash::Hash;
use std::{fmt, mem};

use crate::scenario::Sourced;
use crate::scenario::profiles::Bot;
use serde::Serialize;

/// Reason for a setting that the writer did not report, because its game has
/// nothing for this part of the neutral scenario.
pub const UNHANDLED: &str = "AimPort does not convert this setting to the new file's game yet";

/// What [`NO_POINTS`] is about.
pub const SCORE: &str = "the score";

/// Reason for a scenario in which nothing gives points anymore.
pub const NO_POINTS: &str = "nothing that gives points was converted, so every run scores 0";

/// What became of every setting and section of the source.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Report {
    /// How something of the scenario works now that works in another way in the new file's game.
    pub notes: Vec<Note>,
    /// The choices that make a difference for this scenario, each once.
    pub offers: Vec<Choice>,
    /// What the writer multiplies all points by, if it does.
    pub factor: Option<f64>,
    /// Everything that is not at its default.
    pub entries: Vec<Entry>,
    /// How many settings are at their defaults.
    pub defaults: usize,
    /// Sources that are in the neutral scenario and that no entry may have yet.
    expected: Vec<String>,
}

impl Report {
    /// Adds a note. If there is one with its key already, that one gets the texts that it does not have yet.
    pub fn note(&mut self, note: Note) {
        match self.notes.iter_mut().find(|known| known.key == note.key) {
            Some(known) => known.join(note),
            None => self.notes.push(note),
        }
    }

    /// Says that a choice makes a difference for this scenario.
    pub fn offer(&mut self, choice: Choice) {
        if !self.offers.contains(&choice) {
            self.offers.push(choice);
        }
    }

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

    /// Adds what became of a bot that is something else in the new file, or nothing. All that it moves and shoots with is gone with it, for the first of the reasons.
    pub fn add_bot(
        &mut self,
        bot: &Sourced<Bot>,
        target: Option<String>,
        reasons: &[&'static str],
    ) {
        self.add_value(bot, target, reasons);
        let first = &reasons[..reasons.len().min(1)];
        self.add_patterns(&bot.value, first);
        let Bot {
            boost,
            dash,
            freeze,
            gun,
            ..
        } = &bot.value;
        if let Some(boost) = boost {
            self.add_value(boost, None, first);
        }
        if let Some(dash) = dash {
            self.add_value(dash, None, first);
        }
        if let Some(freeze) = freeze {
            self.add_value(freeze, None, first);
        }
        if let Some(gun) = gun {
            self.add_value(gun, None, first);
        }
    }

    /// Says why the new file does not have the ways in which a bot moves.
    pub fn add_patterns(&mut self, bot: &Bot, reasons: &[&'static str]) {
        for pattern in &bot.patterns {
            self.add_value(pattern, None, reasons);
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
    /// Writes the notes, then one block for each outcome, and then the number of defaults.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if !self.notes.is_empty() {
            writeln!(f, "Good to know:")?;
            self.notes.iter().try_for_each(|note| write!(f, "{note}"))?;
        }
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

/// How something works in the new file's game, for somebody who makes scenarios and wants to go on with this one. A part that does not apply is empty.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Note {
    /// A short name for the workaround that it is about, which stays the same in all versions of AimPort. Parts that only work together have one.
    pub key: &'static str,
    /// What part of the scenario it is about.
    pub chapter: Chapter,
    /// What it is about, in a few words.
    pub title: String,
    /// The whole of it in one sentence.
    pub summary: String,
    /// What the scenario does in the game that it comes from, with its own numbers and names.
    pub before: Vec<String>,
    /// What the new game does instead, by which means and with which values.
    pub after: Vec<String>,
    /// Where it plays differently, how close it is, and when somebody notices that.
    pub differences: Vec<String>,
    /// What belongs together in the new files, what may be changed there, and what breaks it.
    pub changes: Vec<String>,
}

/// A part of a scenario that a note is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Chapter {
    /// The map.
    Map,
    /// The player and the weapons.
    Player,
    /// The bots and how they move.
    Bots,
    /// Where bots appear, when, and in which order.
    Spawning,
    /// The score and the end of a run.
    Score,
}

impl Note {
    /// Adds the texts of another note that this one does not have.
    fn join(&mut self, other: Self) {
        let parts = [
            (&mut self.before, other.before),
            (&mut self.after, other.after),
            (&mut self.differences, other.differences),
            (&mut self.changes, other.changes),
        ];
        for (texts, others) in parts {
            let new: Vec<_> = others
                .into_iter()
                .filter(|text| !texts.contains(text))
                .collect();
            texts.extend(new);
        }
    }
}

impl fmt::Display for Note {
    /// Writes the title with the summary, and then each part under its heading.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "  {}: {}", self.title, self.summary)?;
        let parts = [
            ("In the original", &self.before),
            ("After the conversion", &self.after),
            ("What to expect", &self.differences),
            ("If you change it", &self.changes),
        ];
        for (heading, texts) in parts.into_iter().filter(|(_, texts)| !texts.is_empty()) {
            writeln!(f, "      {heading}:")?;
            texts
                .iter()
                .try_for_each(|text| writeln!(f, "        - {text}"))?;
        }
        Ok(())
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
