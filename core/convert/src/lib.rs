//! Conversion between any two games, through the neutral scenario.

use std::error::Error;

use aimbeast::AIMBEAST;

use contracts::report::Report;
use contracts::scenario::{Scenario, Sourced};
use contracts::trainer::{FindFile, Search, Trainer, extensions};
use contracts::{NewScenario, Options, SCENARIO};
use geometry::GEOMETRY;
use kovaaks::KOVAAKS;
use physics::PHYSICS;
use simulation::SIMULATION;
use support::SUPPORT;

/// Caveat of a name that the name of the new file replaced.
const RENAMED: &str = "the scenario is named after the new file";

/// Reads the numbers of all crates once, which every program does before anything else (docs/constants.md). They come from
/// what the program carries, or from the folder if that is empty.
pub fn load(carried: &'static str) {
    constants::carry(carried);
    GEOMETRY.load();
    SCENARIO.load();
    SUPPORT.load();
    PHYSICS.load();
    SIMULATION.load();
    KOVAAKS.load();
    AIMBEAST.load();
}

/// Converts a file called `name` (without its extension) to the files of another
/// game, in which the scenario is called `new_name` (also without an extension),
/// and so are its parts. If that differs from the old name, the report says so.
/// The files have the session settings, the score rules, the end conditions, the player,
/// the weapons, the bots and the map. `find_file` finds the other files that the
/// source needs. Each one that is missing or damaged is reported, and the new
/// scenario gets something plain instead. The options say what somebody wants of it.
pub fn convert(
    source: &dyn Trainer,
    target: &dyn Trainer,
    file: &[u8],
    name: &str,
    new_name: &str,
    find_file: FindFile,
    options: impl Into<Options>,
) -> Result<(NewScenario, Report), Box<dyn Error>> {
    let (scenario, report) = source.read(file, name, find_file)?;
    Conversion::new(scenario, report, target, new_name, options).write()
}

/// A scenario that has been read, and is to be written for another game.
pub struct Conversion<'a> {
    /// The scenario with its new name.
    scenario: Scenario,
    /// What became of its settings until now.
    report: Report,
    /// The other game.
    target: &'a dyn Trainer,
    /// What somebody wants of it.
    options: Options,
}

impl<'a> Conversion<'a> {
    /// Takes a scenario that a game has read with its report, and renames it.
    pub fn new(
        mut scenario: Scenario,
        report: Report,
        target: &'a dyn Trainer,
        new_name: &str,
        options: impl Into<Options>,
    ) -> Self {
        rename(&mut scenario.name, new_name);
        Self {
            scenario,
            report,
            target,
            options: options.into(),
        }
    }

    /// Returns what takes long to find for it.
    pub fn searches(&self) -> Vec<Search> {
        self.target.searches(&self.scenario, self.options.effort)
    }

    /// Tells whether the option for recordings brings a bot closer.
    pub fn can_record(&self) -> bool {
        self.target.can_record(&self.scenario)
    }

    /// Writes the files.
    pub fn write(&self) -> Result<(NewScenario, Report), Box<dyn Error>> {
        let mut report = self.report.clone();
        let files = self
            .target
            .write(&self.scenario, self.options, &mut report)?;
        report.finish();
        Ok((files, report))
    }
}

/// Gives a scenario its new name. If that is another name, the report says it,
/// also if the old name came from no setting but from the file name.
fn rename(name: &mut Sourced<String>, new_name: &str) {
    if name.value == new_name {
        return;
    }
    if name.sources.is_empty() {
        name.sources.push(format!("file name {}", name.value));
    }
    name.caveats.push(RENAMED);
    name.value = new_name.to_owned();
}

/// Every known game.
pub static TRAINERS: &[&dyn Trainer] = &[&kovaaks::Kovaaks, &aimbeast::Aimbeast];

/// Finds the game that has files with an extension, in any case.
pub fn find(extension: &str) -> Option<&'static dyn Trainer> {
    let is_it = |known: &&str| known.eq_ignore_ascii_case(extension);
    let mut games = TRAINERS.iter().copied();
    games.find(|game| extensions(*game).iter().any(is_it))
}
