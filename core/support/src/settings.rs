//! The settings of a source file, and the account of those that the neutral scenario has
//! no place for. Readers of all games share it.

use crate::SUPPORT;
use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::fmt;
use std::hash::{Hash, Hasher};

use contracts::report::Report;
use contracts::scenario::Sourced;
use contracts::scenario::profiles::Range;
use serde::Deserialize;

/// A setting that every scenario needs is missing or empty.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MissingKey(pub &'static str);

impl fmt::Display for MissingKey {
    /// Names the setting.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the scenario has no {}", self.0)
    }
}

impl Error for MissingKey {}

/// Settings that a report treats in the same way.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    /// Settings that turn the group on. Without any, it is always on.
    #[serde(borrow, default)]
    switches: Vec<&'static str>,
    /// Reason while every switch is at its default.
    #[serde(default)]
    idle: &'static str,
    /// Reason while the group is on, or nothing if the settings are in the
    /// neutral scenario, so that the writer reports them.
    #[serde(borrow)]
    reason: Option<&'static str>,
    /// Each key, with the value that the game uses if it is missing. The value
    /// is empty if it is not known.
    #[serde(borrow)]
    keys: Vec<(&'static str, &'static str)>,
}

impl Group {
    /// Returns the settings of a group that are numbers, because their default
    /// is one.
    pub fn numbers(&self) -> impl Iterator<Item = &'static str> {
        let keys = self.keys.iter();
        keys.filter(|(_, default)| parse_signed(default).is_some())
            .map(|(key, _)| *key)
    }
}

/// Reads a number that is not too large for the games.
pub fn parse_signed(value: &str) -> Option<f64> {
    let number: f64 = value.trim().parse().ok()?;
    (number.abs() <= f64::from(f32::MAX)).then_some(number)
}

/// Reads a number that is neither negative nor too large for the games.
pub fn parse_number(value: &str) -> Option<f64> {
    parse_signed(value).filter(|number| *number >= 0.0)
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
                || parse_signed(item).is_some_and(|number| parse_signed(default) == Some(number))
        }),
    }
}

/// Shortens a value to what a report can show in a line.
pub fn shorten(value: &str) -> String {
    let mut characters = value.chars().filter(|character| !character.is_control());
    let mut shown: String = characters
        .by_ref()
        .take(SUPPORT.settings.shown_characters)
        .collect();
    if characters.next().is_some() {
        shown.push_str("...");
    }
    shown
}

/// Shows a setting as a report does.
fn show(key: &str, value: &str) -> String {
    format!("{}={}", shorten(key), shorten(value))
}

/// A key. Those that only differ in case are the same.
#[derive(Debug, Clone, Copy)]
pub struct Key<'a>(pub &'a str);

impl PartialEq for Key<'_> {
    /// Compares them without their case.
    fn eq(&self, other: &Self) -> bool {
        self.0.eq_ignore_ascii_case(other.0)
    }
}

impl Eq for Key<'_> {}

impl Hash for Key<'_> {
    /// Hashes it without its case.
    fn hash<H: Hasher>(&self, state: &mut H) {
        for byte in self.0.bytes() {
            state.write_u8(byte.to_ascii_lowercase());
        }
    }
}

/// The settings that must be numbers, with the lowest usable value of each.
pub struct Numbers(HashMap<Key<'static>, f64>);

impl Numbers {
    /// Collects settings. Only the first one of repeated keys counts.
    pub fn new(all: impl IntoIterator<Item = (&'static str, f64)>) -> Self {
        let mut lowest = HashMap::new();
        for (key, value) in all {
            lowest.entry(Key(key)).or_insert(value);
        }
        Self(lowest)
    }

    /// Collects settings of which any number is usable.
    pub fn any(keys: impl IntoIterator<Item = &'static str>) -> Self {
        Self::new(keys.into_iter().map(|key| (key, f64::NEG_INFINITY)))
    }

    /// Tells whether the value of a setting must be a number, and is none or too low.
    fn rejects(&self, key: &str, value: &str) -> bool {
        let lowest = self.0.get(&Key(key));
        lowest.is_some_and(|lowest| parse_signed(value).is_none_or(|number| number < *lowest))
    }
}

/// Tells for each setting whether no later one has the same key.
fn are_last(pairs: &[(&str, &str)]) -> Vec<bool> {
    let mut later = HashSet::with_capacity(pairs.len());
    let keys = pairs.iter().rev().map(|(key, _)| Key(key));
    let mut last: Vec<_> = keys.map(|key| later.insert(key)).collect();
    last.reverse();
    last
}

/// The settings of a scenario, or of one block of it. Keys may differ in case.
pub struct Settings<'a> {
    /// Each key and value, without the unusable ones.
    pairs: Vec<(&'a str, &'a str)>,
    /// Settings with a bad number. They count as missing.
    unusable: Vec<(&'a str, &'a str)>,
    /// Every known setting. It is empty for a block that is not reported.
    groups: &'static [Group],
    /// What settings have that are missing, if that is not their default.
    firsts: Option<&'static [(&'static str, &'static str)]>,
    /// Whether everything counts exactly as in the game.
    is_exact: bool,
}

impl<'a> Settings<'a> {
    /// Collects settings. Only the last one of repeated keys counts.
    pub fn new(all: Vec<(&'a str, &'a str)>, groups: &'static [Group], numbers: &Numbers) -> Self {
        let last = are_last(&all);
        let pairs = all.into_iter().zip(last).filter(|(_, is_last)| *is_last);
        let pairs = pairs.map(|(pair, _)| pair);
        let (unusable, pairs) = pairs.partition(|(key, value)| numbers.rejects(key, value));
        Self {
            pairs,
            unusable,
            groups,
            firsts: None,
            is_exact: false,
        }
    }

    /// Lets the settings that are missing have some first values, and all others of them none, instead of their defaults. A setting with a bad number still has its default.
    pub fn with_firsts(self, firsts: &'static [(&'static str, &'static str)]) -> Self {
        Self {
            firsts: Some(firsts),
            ..self
        }
    }

    /// Lets everything count exactly as in the game.
    pub fn exactly(self) -> Self {
        Self {
            is_exact: true,
            ..self
        }
    }

    /// Returns the value of a key that is set.
    pub fn get(&self, key: &str) -> Option<&'a str> {
        let mut pairs = self.pairs.iter();
        pairs
            .find(|(found, _)| found.eq_ignore_ascii_case(key))
            .map(|(_, value)| *value)
    }

    /// Returns the default of a known setting.
    fn default_of(&self, key: &str) -> Option<&'static str> {
        let mut known = self.groups.iter().flat_map(|group| &group.keys);
        known
            .find(|(known, _)| known.eq_ignore_ascii_case(key))
            .map(|(_, default)| *default)
    }

    /// Tells whether everything counts exactly as in the game.
    pub fn is_exact(&self) -> bool {
        self.is_exact
    }

    /// Returns what a setting has that is missing.
    fn missing(&self, key: &str) -> Option<&'static str> {
        let is_it = |other: &str| other.eq_ignore_ascii_case(key);
        let is_unusable = self.unusable.iter().any(|(other, _)| is_it(other));
        match self.firsts.filter(|_| !is_unusable) {
            Some(firsts) => firsts
                .iter()
                .find(|(other, _)| is_it(other))
                .map(|(_, first)| *first),
            None => self.default_of(key),
        }
    }

    /// Returns the value of a key or its default.
    pub fn text(&self, key: &str) -> &'a str {
        self.get(key).or(self.missing(key)).unwrap_or_default()
    }

    /// Returns a number as it is written, if it is one.
    pub fn number(&self, key: &str) -> Option<f64> {
        parse_signed(self.text(key))
    }

    /// Returns a number as it is written, or 0 if it is none.
    pub fn signed(&self, key: &str) -> f64 {
        parse_signed(self.text(key)).unwrap_or_default()
    }

    /// Returns the range between two numbers. Unusable ones are 0.
    pub fn range(&self, min: &str, max: &str) -> Range {
        Range::new(self.signed(min), self.signed(max))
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

    /// Returns the reasons of all settings that have an effect, but no place in
    /// the neutral scenario.
    pub fn losses(&self) -> Vec<&'static str> {
        let changed = |group: &&Group| group.keys.iter().any(|(key, _)| !self.is_default(key));
        let groups = self.groups.iter().filter(|group| self.is_on(group));
        let mut reasons: Vec<_> = groups
            .filter(changed)
            .filter_map(|group| group.reason)
            .collect();
        if !self.unusable.is_empty() {
            reasons.push("it has an unusable number, so a default is used");
        }
        let mut keys = self.pairs.iter().map(|(key, _)| key);
        if keys.any(|key| self.default_of(key).is_none()) {
            reasons.push("it has a setting that is not known");
        }
        reasons
    }

    /// Reports every setting that the neutral scenario does not have, and notes the others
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

    /// Tells whether the settings of a group have an effect.
    fn is_on(&self, group: &Group) -> bool {
        let mut switches = group.switches.iter();
        group.switches.is_empty() || switches.any(|key| !self.is_default(key))
    }

    /// Reports the settings of one group, or notes them for the writer.
    fn account_for_group(&self, group: &Group, report: &mut Report) {
        let keys: Vec<_> = group.keys.iter().map(|(key, _)| *key).collect();
        let sources = self.describe(&keys);
        let reason = if self.is_on(group) {
            group.reason
        } else {
            Some(group.idle)
        };
        match reason {
            Some(reason) if !sources.is_empty() => report.add(&sources, None, &[reason]),
            Some(_) => {}
            None => report.expect(sources),
        }
    }
}
