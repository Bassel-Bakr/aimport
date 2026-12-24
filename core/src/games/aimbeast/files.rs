//! Finds and reads the files that a scenario names. One that cannot be read has
//! the records of a new file, and the report says so.

use super::format::{Record, SaveObject, Value};
use super::parse;
use super::presets::Preset;
use super::schema::Class;
use crate::contracts::trainer::{FileName, FindFile};
use crate::model::Sourced;
use crate::model::profiles::Range;
use crate::report::Report;
use crate::settings::shorten;

/// Reason for a name that no file can have.
const NO_NAME: &str = "no file can have this name, so a plain one is used";

/// Reason for a file that is not there.
const NOT_FOUND: &str = "this file was not found, so a plain one is used";

/// Reason for a file with other content.
const DAMAGED: &str = "this file is damaged, so a plain one is used";

/// Reason for records that the class does not have.
const UNKNOWN_RECORD: &str = "it has a record that is not known";

/// Records that the model has no place for if they differ from a new file, with
/// the reason.
pub(super) type Losses<'a> = &'a [(&'static str, &'a [&'a str])];

/// Reads the files that a scenario names.
pub(super) struct Files<'a> {
    /// Finds the content of a file.
    find_file: FindFile<'a>,
    /// Says what is lost.
    pub report: &'a mut Report,
}

impl<'a> Files<'a> {
    /// Starts without any file.
    pub fn new(find_file: FindFile<'a>, report: &'a mut Report) -> Self {
        Self { find_file, report }
    }

    /// Reads a file of a class by its name without the extension. The records that
    /// it lacks have the values of a new file.
    pub fn load(
        &mut self,
        class: &'static Class,
        presets: &'static [(&'static str, Preset)],
        name: &str,
    ) -> Profile {
        let source = format!("{}.{}", shorten(name), class.extension);
        self.report.expect(vec![source.clone()]);
        let (records, problem) = match self.find(class, name) {
            Ok(object) => (object.records, None),
            Err(problem) => (Vec::new(), Some(problem)),
        };
        Profile {
            source,
            records,
            problem,
            presets,
        }
    }

    /// Finds and decodes a file, or says why that does not work.
    fn find(&self, class: &'static Class, name: &str) -> Result<SaveObject, &'static str> {
        let name = FileName::new(name, class.extension).ok_or(NO_NAME)?;
        let file = (self.find_file)(&name).ok_or(NOT_FOUND)?;
        parse(&file, class).map_err(|_| DAMAGED)
    }
}

/// The records of a file that a scenario names.
pub(super) struct Profile {
    /// Name of the file, as the report shows it.
    pub source: String,
    /// The records of the file.
    records: Vec<Record>,
    /// Why the file could not be read, if so.
    problem: Option<&'static str>,
    /// The records of a new file.
    presets: &'static [(&'static str, Preset)],
}

impl Profile {
    /// Tells whether the file could not be read, so that this is a new one.
    pub fn is_plain(&self) -> bool {
        self.problem.is_some()
    }

    /// Returns the value of a record. The last one of repeated records counts.
    pub fn value(&self, key: &str) -> Option<&Value> {
        let mut records = self.records.iter().rev();
        let record = records.find(|record| record.name.to_string().eq_ignore_ascii_case(key));
        record.map(|record| &record.value)
    }

    /// Returns what a new file has for a record.
    fn preset(&self, key: &str) -> Option<Preset> {
        let mut presets = self.presets.iter();
        let preset = presets.find(|(name, _)| name.eq_ignore_ascii_case(key));
        preset.map(|(_, preset)| *preset)
    }

    /// Returns a true or false value.
    pub fn flag(&self, key: &str) -> bool {
        match (self.value(key), self.preset(key)) {
            (Some(Value::Bool(flag)), _) => *flag,
            (_, Some(Preset::Flag(flag))) => flag,
            _ => false,
        }
    }

    /// Returns a number, which is never infinite.
    pub fn signed(&self, key: &str) -> f64 {
        let number = match self.value(key) {
            Some(Value::Float(number)) => f64::from(*number),
            Some(Value::Int(number)) => f64::from(*number),
            _ => f64::NAN,
        };
        match self.preset(key) {
            _ if number.is_finite() => number,
            Some(Preset::Number(number)) => f64::from(number),
            Some(Preset::Whole(number)) => f64::from(number),
            _ => 0.0,
        }
    }

    /// Returns a number that cannot be negative.
    pub fn number(&self, key: &str) -> f64 {
        self.signed(key).max(0.0)
    }

    /// Returns the range between two numbers that cannot be negative.
    pub fn range(&self, min: &str, max: &str) -> Range {
        Range::new(self.number(min), self.number(max))
    }

    /// Returns the range between two numbers if a switch is on, and else only the
    /// first one.
    pub fn switched_range(&self, switch: &str, min: &str, max: &str) -> Range {
        let max = if self.flag(switch) { max } else { min };
        self.range(min, max)
    }

    /// Returns a text.
    pub fn text(&self, key: &str) -> String {
        match (self.value(key), self.preset(key)) {
            (Some(Value::Str(text)), _) => text.to_string(),
            (_, Some(Preset::Text(text))) => text.to_owned(),
            _ => String::new(),
        }
    }

    /// Tells whether a record differs from a new file.
    pub fn is_changed(&self, key: &str) -> bool {
        match self.preset(key) {
            Some(Preset::Number(number)) => self.signed(key) != f64::from(number),
            Some(Preset::Whole(number)) => self.signed(key) != f64::from(number),
            Some(Preset::Text(text)) => self.text(key) != text,
            Some(Preset::Flag(flag)) => self.flag(key) != flag,
            Some(Preset::NoStructs { .. }) | None => self.flag(key),
        }
    }

    /// Returns the reasons of all records that differ from a new file.
    pub fn losses(&self, table: Losses) -> Vec<&'static str> {
        let table = table.iter();
        let changed = table.filter(|(_, keys)| keys.iter().any(|key| self.is_changed(key)));
        changed.map(|(reason, _)| *reason).collect()
    }

    /// Builds a value that this file decided.
    pub fn sourced<T>(&self, value: T, mut caveats: Vec<&'static str>) -> Sourced<T> {
        caveats.splice(..0, self.problem);
        let mut records = self.records.iter();
        if records.any(|record| matches!(record.value, Value::Raw(_))) {
            caveats.push(UNKNOWN_RECORD);
        }
        Sourced {
            value,
            sources: vec![self.source.clone()],
            caveats,
        }
    }
}

/// Tests for the files and their records.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::aimbeast::parts::{encode, number, text};
    use crate::games::aimbeast::presets::WEAPON_RECORDS;
    use crate::games::aimbeast::schema::WEAPON;

    /// Looks for a weapon among a good and a damaged one.
    fn load(name: &str) -> Profile {
        let find_file = |file: &FileName| match file.to_string().as_str() {
            "GOOD.weap" => {
                let records = vec![
                    ("FireRate", number(120.0)),
                    ("Spread", Value::Float(f32::NAN)),
                    ("SpreadADS", number(-1.0)),
                    ("WeaponType", text("PROJECTILE")),
                ];
                Some(encode(&WEAPON, records).expect("the records are small"))
            }
            "BAD.weap" => Some(b"bad".to_vec()),
            _ => None,
        };
        let mut report = Report::default();
        Files::new(&find_file, &mut report).load(&WEAPON, &WEAPON_RECORDS, name)
    }

    /// Records come from the file, or else from a new one.
    #[test]
    fn records_fall_back_to_new_files() {
        let found = load("GOOD");
        assert!(!found.is_plain());
        assert_eq!(found.source, "GOOD.weap");
        assert_eq!(found.number("FireRate"), 120.0);
        assert_eq!(found.number("ReloadTime"), 2.0);
        assert_eq!(found.number("Spread"), 0.0);
        assert_eq!(found.number("SpreadADS"), 0.0);
        assert_eq!(found.text("WeaponType"), "PROJECTILE");
        assert_eq!(found.text("WeaponCategory"), "SEMI AUTO");
        let losses = found.losses(&[("a", &["ReloadTime"]), ("b", &["AmmoCount", "FireRate"])]);
        assert_eq!(losses, ["b"]);
        assert_eq!(found.sourced((), vec!["c"]).caveats, ["c"]);
    }

    /// Files that cannot be read become new ones, and the report says why.
    #[test]
    fn unusable_files_are_plain() {
        for (name, reason) in [("OTHER", NOT_FOUND), ("BAD", DAMAGED), ("../GOOD", NO_NAME)] {
            let found = load(name);
            assert!(found.is_plain());
            assert_eq!(found.number("FireRate"), 2500.0);
            let sourced = found.sourced((), vec!["c"]);
            assert_eq!(sourced.sources, [format!("{name}.weap")]);
            assert_eq!(sourced.caveats, [reason, "c"]);
        }
    }
}
