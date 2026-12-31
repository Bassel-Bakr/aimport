//! Tests for the rules of the conversion between two games. What must hold
//! between every two games is in `tests/pairs.rs`.

use contracts::report::{Note, Outcome, Report};

mod aimbeast_profiles_to_kovaaks;
mod aimbeast_to_kovaaks;
mod ends;
mod kovaaks_profiles_to_aimbeast;
mod kovaaks_to_aimbeast;
#[path = "../lines/mod.rs"]
mod lines;
mod rides;
mod seats;
mod ties;

/// Returns the entries that have a source with this text, as outcome and
/// reasons.
fn entries(report: &Report, source: &str) -> Vec<(Outcome, String)> {
    let found = report
        .entries
        .iter()
        .filter(|entry| entry.sources.iter().any(|found| found == source));
    found
        .map(|entry| (entry.outcome(), entry.reasons.join("; ")))
        .collect()
}

/// Returns the note with a key.
fn note<'a>(report: &'a Report, key: &str) -> Option<&'a Note> {
    report.notes.iter().find(|note| note.key == key)
}

/// Asserts that a source has one entry with this outcome, whose reasons
/// contain a text.
#[track_caller]
fn assert_entry(report: &Report, source: &str, outcome: Outcome, reason: &str) {
    let found = entries(report, source);
    assert_eq!(found.len(), 1, "{source} in {report}");
    assert_eq!(found[0].0, outcome, "{source} in {report}");
    assert!(found[0].1.contains(reason), "{source} in {report}");
}

/// Asserts that a report has an entry about the scenario as a whole, whose
/// reasons contain a text.
#[track_caller]
fn assert_general(report: &Report, reason: &str) {
    let mut general = report
        .entries
        .iter()
        .filter(|entry| entry.sources.is_empty());
    let found = general.any(|entry| entry.reasons.join("; ").contains(reason));
    assert!(found, "{reason} in {report}");
}
