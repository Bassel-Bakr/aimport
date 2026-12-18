//! The settings of a source file, and the account of those that the model has
//! no place for. Readers of all games share it.

use std::error::Error;
use std::fmt;

use crate::model::Sourced;
use crate::report::Report;

/// Longest part of a value that a report shows.
const SHOWN_CHARACTERS: usize = 60;

/// Reason for settings that have nothing to do with the score or the end of a
/// run, and that no other reason fits.
pub(crate) const NOT_YET: &str = "aimport does not convert this setting yet";

/// A setting that every scenario needs is missing or empty.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MissingKey(pub &'static str);

impl fmt::Display for MissingKey {
    /// Names the setting.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the scenario has no {}", self.0)
    }
}

impl Error for MissingKey {}

/// Settings that a report treats in the same way.
pub(crate) struct Group {
    /// Settings that turn the group on. Without any, it is always on.
    switches: &'static [&'static str],
    /// Reason while every switch is at its default.
    idle: &'static str,
    /// Reason while the group is on, or nothing if the settings are in the
    /// model, so that the writer reports them.
    reason: Option<&'static str>,
    /// Each key, with the value that the game uses if it is missing. The value
    /// is empty if it is not known.
    keys: &'static [(&'static str, &'static str)],
}

impl Group {
    /// Builds a group of settings that the model has.
    pub const fn in_model(keys: &'static [(&'static str, &'static str)]) -> Self {
        Self {
            switches: &[],
            idle: "",
            reason: None,
            keys,
        }
    }

    /// Builds a group of settings that the model does not have.
    pub const fn left_out(
        reason: &'static str,
        keys: &'static [(&'static str, &'static str)],
    ) -> Self {
        Self {
            reason: Some(reason),
            ..Self::in_model(keys)
        }
    }

    /// Gives the group switches, and the reason while they are all off.
    pub const fn switched_by(self, switches: &'static [&'static str], idle: &'static str) -> Self {
        Self {
            switches,
            idle,
            ..self
        }
    }
}

/// Reads a number that is neither negative nor too large for the games.
pub(crate) fn parse_number(value: &str) -> Option<f64> {
    let number = value.trim().parse().ok()?;
    (0.0..=f64::from(f32::MAX))
        .contains(&number)
        .then_some(number)
}

/// Reads a true or false value, which may also be a number.
fn parse_flag(value: &str) -> bool {
    value.eq_ignore_ascii_case("true")
        || value
            .trim()
            .parse::<f64>()
            .is_ok_and(|number| number != 0.0)
}

/// Tells whether a value, or each item of a list, means the same as a default.
fn means_default(value: &str, default: &str) -> bool {
    match default {
        "true" | "false" => parse_flag(value) == parse_flag(default),
        _ => value.split(';').all(|item| {
            item.eq_ignore_ascii_case(default)
                || parse_number(item).is_some_and(|number| parse_number(default) == Some(number))
        }),
    }
}

/// Shortens a value to what a report can show in a line.
pub(crate) fn shorten(value: &str) -> String {
    let mut characters = value.chars().filter(|character| !character.is_control());
    let mut shown: String = characters.by_ref().take(SHOWN_CHARACTERS).collect();
    if characters.next().is_some() {
        shown.push_str("...");
    }
    shown
}

/// Shows a setting as a report does.
fn show(key: &str, value: &str) -> String {
    format!("{}={}", shorten(key), shorten(value))
}

/// The settings of a scenario, or of one block of it. Keys may differ in case.
pub(crate) struct Settings {
    /// Each key and value, without the unusable ones.
    pairs: Vec<(String, String)>,
    /// Settings with a bad number. They count as missing.
    unusable: Vec<(String, String)>,
    /// Every known setting. It is empty for a block that is not reported.
    groups: &'static [Group],
}

impl Settings {
    /// Collects settings. Only the last one of repeated keys counts. `lowest`
    /// has the settings that must be numbers, with the lowest usable value.
    pub fn new(
        all: Vec<(String, String)>,
        groups: &'static [Group],
        lowest: &[(&str, f64)],
    ) -> Self {
        let mut pairs: Vec<(String, String)> = Vec::new();
        for (key, value) in all {
            pairs.retain(|(other, _)| !other.eq_ignore_ascii_case(&key));
            pairs.push((key, value));
        }
        let (unusable, pairs) = pairs.into_iter().partition(|(key, value)| {
            let mut numbers = lowest.iter();
            numbers
                .find(|(number, _)| number.eq_ignore_ascii_case(key))
                .is_some_and(|(_, lowest)| parse_number(value).is_none_or(|n| n < *lowest))
        });
        Self {
            pairs,
            unusable,
            groups,
        }
    }

    /// Returns the value of a key that is set.
    pub fn get(&self, key: &str) -> Option<&str> {
        let mut pairs = self.pairs.iter();
        pairs
            .find(|(found, _)| found.eq_ignore_ascii_case(key))
            .map(|(_, value)| value.as_str())
    }

    /// Returns the default of a known setting.
    fn default_of(&self, key: &str) -> Option<&'static str> {
        let mut known = self.groups.iter().flat_map(|group| group.keys);
        known
            .find(|(known, _)| known.eq_ignore_ascii_case(key))
            .map(|(_, default)| *default)
    }

    /// Returns the value of a key or its default.
    pub fn text(&self, key: &str) -> &str {
        self.get(key).or(self.default_of(key)).unwrap_or_default()
    }

    /// Returns a number, if it is usable.
    pub fn number(&self, key: &str) -> Option<f64> {
        parse_number(self.text(key))
    }

    /// Returns a true or false value.
    pub fn flag(&self, key: &str) -> bool {
        parse_flag(self.text(key))
    }

    /// Tells whether a setting is missing or at its default.
    pub fn is_default(&self, key: &str) -> bool {
        self.get(key).is_none_or(|value| {
            self.default_of(key)
                .is_some_and(|default| means_default(value, default))
        })
    }

    /// Describes the settings that are not at their defaults.
    pub fn describe(&self, keys: &[&str]) -> Vec<String> {
        let changed = keys.iter().filter(|key| !self.is_default(key));
        changed.map(|key| show(key, self.text(key))).collect()
    }

    /// Builds a value that some settings decided.
    pub fn sourced<T>(&self, value: T, keys: &[&str]) -> Sourced<T> {
        Sourced {
            sources: self.describe(keys),
            ..Sourced::unsourced(value)
        }
    }

    /// Builds the value of one number setting. Unusable ones are 0, unless they
    /// have another default.
    pub fn sourced_number(&self, key: &str) -> Sourced<f64> {
        self.sourced(self.number(key).unwrap_or_default(), &[key])
    }

    /// Reports every setting that the model does not have, and notes the others
    /// for the writer.
    pub fn account_for_all(&self, report: &mut Report) {
        for (key, value) in &self.unusable {
            let reason = "this is not a usable number, so the default is used";
            report.add(&[show(key, value)], None, &[reason]);
        }
        for group in self.groups {
            self.account_for_group(group, report);
        }
        for (key, value) in &self.pairs {
            if self.default_of(key).is_none() {
                report.add(&[show(key, value)], None, &["this setting is not known"]);
            }
        }
        let keys = self.pairs.iter().map(|(key, _)| key);
        report.defaults += keys.filter(|key| self.is_default(key)).count();
    }

    /// Reports the settings of one group, or notes them for the writer.
    fn account_for_group(&self, group: &Group, report: &mut Report) {
        let keys: Vec<_> = group.keys.iter().map(|(key, _)| *key).collect();
        let sources = self.describe(&keys);
        let mut switches = group.switches.iter();
        let on = group.switches.is_empty() || switches.any(|key| !self.is_default(key));
        match if on { group.reason } else { Some(group.idle) } {
            Some(reason) if !sources.is_empty() => report.add(&sources, None, &[reason]),
            Some(_) => {}
            None => report.expect(sources),
        }
    }
}
