//! How far a conversion has lifted a whole map.

use contracts::report::Report;

/// Text in a report before the distance by which a whole map was lifted.
const LIFTED: &str = ", lifted by ";

/// Returns how many centimetres a report says the whole map was lifted.
pub fn lift(report: &Report) -> f64 {
    let entries = report.entries.iter();
    let mut targets = entries.filter_map(|entry| entry.target.as_ref());
    let lift = targets.find_map(|target| target.split_once(LIFTED)?.1.split(' ').next());
    lift.map_or(0.0, |lift| lift.parse().expect("the lift is a number"))
}
