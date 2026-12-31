//! Finds and reads the files that a scenario names. One that cannot be read has
//! the records of a new file, and the report says so.

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::file::format::{Container, Record, SaveObject, Value, opens};
use crate::file::presets::{MODEL, Preset, UNREAD, firsts};
use crate::file::schema::{BOT, Class};
use contracts::problem::Problem;
use contracts::report::Report;
use contracts::scenario::Sourced;
use contracts::scenario::profiles::Range;
use contracts::trainer::{FileName, FindFile, leads_out};
use support::settings::shorten;

/// Reason for a name that no file can have.
const NO_NAME: &str = "no file can have this name, so a plain one is used";

/// Reason for a file that is not there.
const NOT_FOUND: &str = "this file was not found, so a plain one is used";

/// Reason for a file with other content.
const DAMAGED: &str = "this file is damaged, so a plain one is used";

/// Reason for records that the class does not have.
const UNKNOWN_RECORD: &str = "it has a record that is not known";

/// Records that the neutral scenario has no place for if they differ from a new file, with
/// the reason.
pub(crate) type Losses<'a> = &'a [(&'static str, &'a [&'a str])];

/// Reads the files that a scenario names.
pub(crate) struct Files<'a> {
    /// Finds the content of a file.
    find_file: FindFile<'a>,
    /// Says what is lost.
    pub report: &'a mut Report,
    /// What they are read for.
    pub purpose: Purpose,
}

/// What a scenario is read for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Purpose {
    /// Another file.
    Conversion,
    /// A run on which a conversion depends. It has the events of a run, but the files are read like for the conversion itself, so that both speak of the same bots.
    Trial,
    /// A run of it, in which events come like in the game. So the bots are without them. All numbers of the files stay as they are, like in the game
    /// (docs/app.md, "What a file says for a run"). Without a file that the game needs, there is no run.
    Play,
}

impl Purpose {
    /// Tells whether the scenario is run.
    pub fn runs(self) -> bool {
        self != Self::Conversion
    }
}

impl<'a> Files<'a> {
    /// Starts without any file.
    pub fn new(find_file: FindFile<'a>, report: &'a mut Report) -> Self {
        Self {
            find_file,
            report,
            purpose: Purpose::Conversion,
        }
    }

    /// Reads them for something else.
    pub fn with(self, purpose: Purpose) -> Self {
        Self { purpose, ..self }
    }

    /// Reads a file of a class by its name without the extension. The records that
    /// it lacks have the first values of its class, like in the game. A file that is not there is a new one.
    pub fn load(
        &mut self,
        class: &'static Class,
        plain: &'static [(&'static str, Preset)],
        name: &str,
    ) -> Profile {
        let source = format!("{}.{}", shorten(name), class.extension);
        self.report.expect(vec![source.clone()]);
        let (mut records, problem) = match self.find(class, name) {
            Ok(object) => (object.records, None),
            Err(problem) => (Vec::new(), Some(problem)),
        };
        let mut presets = problem.map_or_else(|| firsts(class), |_| plain);
        if self.purpose == Purpose::Play && problem.is_none() && is_unread(class, &records) {
            records.retain(|record| MODEL.iter().any(|key| record.name.is(key)));
            presets = &UNREAD;
        }
        Profile {
            source,
            records,
            problem,
            presets,
            plain,
            is_exact: self.purpose == Purpose::Play,
        }
    }

    /// Tells whether the game gets something from a file that it needs (docs/app.md, "Files that are missing"). Nobody looks for a name that leads out of the folder of its kind, so that counts as there.
    pub fn has(&self, class: &'static Class, name: &str) -> bool {
        let Some(file) = self.name(class, name) else {
            return leads_out(name);
        };
        (self.find_file)(&file).is_some_and(|file| opens(&file, class))
    }

    /// Reads a file like the game before it starts a scenario, unless it cannot be read. It then takes all records of a bot, also of one from which it only takes the body later.
    pub fn whole(&self, class: &'static Class, name: &str) -> Option<Profile> {
        let object = self.find(class, name).ok()?;
        Some(Profile {
            source: format!("{}.{}", shorten(name), class.extension),
            records: object.records,
            problem: None,
            presets: firsts(class),
            plain: firsts(class),
            is_exact: true,
        })
    }

    /// Returns the name of a file of a class. In a run, it can have folders before it, because the game writes the name into the path as it is (`Load Scenario Data From Custom` 8724 in
    /// `Aimbeast_Functions_Lib`).
    fn name(&self, class: &'static Class, name: &str) -> Option<FileName> {
        if self.purpose == Purpose::Play {
            FileName::inside(name, class.extension)
        } else {
            FileName::new(name, class.extension)
        }
    }

    /// Finds and decodes a file, or says why that does not work.
    fn find(&self, class: &'static Class, name: &str) -> Result<SaveObject, &'static str> {
        let name = self.name(class, name).ok_or(NO_NAME)?;
        let file = (self.find_file)(&name).ok_or(NOT_FOUND)?;
        parse(&file, class).map_err(|_| DAMAGED)
    }
}

/// Tells whether a file is one of a bot of which the game only reads the body, because it does not know the kind of its movement profiles (`Load Bot Config` 48 to 191 in `AB_M_BOT`).
fn is_unread(class: &Class, records: &[Record]) -> bool {
    let kinds = records
        .iter()
        .rev()
        .find(|record| record.name.is("MovementProfilesType"));
    let is_known = kinds.is_some_and(|record| match &record.value {
        Value::Str(kind) => ["TDS", "LEGACY"]
            .iter()
            .any(|known| kind.to_string().eq_ignore_ascii_case(known)),
        _ => false,
    });
    class.extension == BOT.extension && !is_known
}

/// The records of a file that a scenario names.
pub(crate) struct Profile {
    /// Name of the file, as the report shows it.
    pub source: String,
    /// The records of the file.
    records: Vec<Record>,
    /// Why the file could not be read, if so.
    problem: Option<&'static str>,
    /// What records have that the file lacks.
    presets: &'static [(&'static str, Preset)],
    /// What they have in a new file.
    plain: &'static [(&'static str, Preset)],
    /// Whether everything counts exactly as in the game.
    is_exact: bool,
}

impl Profile {
    /// Tells whether the file could not be read, so that this is a new one.
    pub fn is_plain(&self) -> bool {
        self.problem.is_some()
    }

    /// Returns the value of a record. The last one of repeated records counts.
    pub fn value(&self, key: &str) -> Option<&Value> {
        let mut records = self.records.iter().rev();
        let record = records.find(|record| record.name.is(key));
        record.map(|record| &record.value)
    }

    /// Tells whether everything counts exactly as in the game, because the scenario is run.
    pub fn is_exact(&self) -> bool {
        self.is_exact
    }

    /// Tells whether the file has some version of the game or a later one. The game compares numbers of 32 bits, and a conversion lets some rounding pass.
    pub fn is_from(&self, version: f64) -> bool {
        let own = self.signed("GameVersion");
        if self.is_exact {
            own as f32 >= version as f32
        } else {
            own.max(0.0) + AIMBEAST.common_lifts.rounding >= version
        }
    }

    /// Returns what a record has that the file lacks.
    fn preset(&self, key: &str) -> Option<Preset> {
        find(self.presets, key)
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

    /// Returns a number that cannot be negative, but in a run the number as it is.
    pub fn number(&self, key: &str) -> f64 {
        let number = self.signed(key);
        if self.is_exact {
            number
        } else {
            number.max(0.0)
        }
    }

    /// Returns the range between two numbers as they are, which a game that is played takes without a look at them (`RamaSave_LoadStaticDataFromFile` and the
    /// assignments in `UpdateCharacter` of `AB_C_Trainer`).
    pub fn signed_range(&self, min: &str, max: &str) -> Range {
        let [min, max] = [min, max].map(|key| self.signed(key));
        Range { min, max }
    }

    /// Returns the range between two numbers that cannot be negative, but in a run from one to the other as they are.
    pub fn range(&self, min: &str, max: &str) -> Range {
        if self.is_exact {
            self.signed_range(min, max)
        } else {
            Range::new(self.number(min), self.number(max))
        }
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
        match find(self.plain, key) {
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

/// Returns the first value of a record in a list, if it is in there.
fn find(all: &[(&str, Preset)], key: &str) -> Option<Preset> {
    let mut all = all.iter();
    let preset = all.find(|(name, _)| name.eq_ignore_ascii_case(key));
    preset.map(|(_, preset)| *preset)
}

/// Reads the bytes of a file, which must be of the given class.
pub(crate) fn parse(file: &[u8], class: &Class) -> Result<SaveObject, Problem> {
    SaveObject::decode(&Container::read(file)?.payload, class)
}
