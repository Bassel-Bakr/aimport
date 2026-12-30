//! Conversion between any two games, through the neutral scenario.

mod controls;
mod courses;
mod dives;
mod doors;
mod fitting;
mod numbers;
mod observing;
mod reach;
mod rebounds;
mod touches;
mod trips;
mod tuning;

use std::error::Error;
use std::sync::Arc;

use numbers::CONVERT;
use rebounds::Bounces;
pub use rebounds::Played;

use contracts::report::Report;
use contracts::scenario::{Scenario, Sourced};
use contracts::trainer::{FindFile, Search, Trainer, extensions};
use contracts::{Effort, NewScenario, Options, SCENARIO};
use geometry::GEOMETRY;
use physics::PHYSICS;
use simulation::SIMULATION;
use support::SUPPORT;

/// Caveat of a name that the name of the new file replaced.
const RENAMED: &str = "the scenario is named after the new file";

/// Reads the numbers of all crates once, which every program does before anything else (docs/constants.md). They come from
/// what the program carries, or from the folder if that is empty.
pub fn load(carried: &'static str) {
    constants::carry(carried);
    CONVERT.load();
    GEOMETRY.load();
    SCENARIO.load();
    SUPPORT.load();
    PHYSICS.load();
    SIMULATION.load();
    kovaaks::load();
    aimbeast::load();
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
    let played = Played {
        game: source,
        file,
        name,
        find_file,
    };
    Conversion::read(played, target, new_name, options)?.write()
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
    /// How its bots move between walls that throw them back, if they do and somebody has played it.
    bounces: Option<Arc<Bounces>>,
}

impl<'a> Conversion<'a> {
    /// Reads a scenario for another game, gives it a new name, and plays it as far as that helps.
    pub fn read(
        source: Played,
        target: &'a dyn Trainer,
        new_name: &str,
        options: impl Into<Options>,
    ) -> Result<Self, Box<dyn Error>> {
        let options = options.into();
        let choices = options.choices;
        let (mut scenario, mut report, file) = fitting::read(&source, target, choices)?;
        let source = Played {
            file: &file,
            ..source
        };
        controls::keep(&mut scenario, &mut report, |scenario, report| {
            touches::settle(source, scenario, choices, report);
            doors::settle(source, scenario, choices, report);
            None
        });
        controls::keep(&mut scenario, &mut report, |scenario, report| {
            dives::settle(scenario, target.body(), choices, report)
        });
        trips::settle(source, &mut scenario);
        let course = courses::course(source, &scenario);
        let mirrors = courses::mirrors(source, &scenario);
        if let Some(player) = &mut scenario.player {
            player.value.course = course;
            player.value.mirrors = mirrors;
        }
        let new = Self::new(scenario, report, target, new_name, options);
        Ok(new.watch(source))
    }

    /// Takes a scenario that a game has read with its report, and renames it.
    fn new(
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
            bounces: None,
        }
    }

    /// Plays the source, so that the new bots can be compared with what is seen of those in their own game. That takes some seconds.
    fn watch(mut self, source: Played) -> Self {
        if let Some(scenario) = observing::observed(&source, &self.scenario, self.options.effort) {
            self.scenario = scenario;
        }
        let quick = Options {
            effort: Effort::Quick,
            ..self.options
        };
        let writers = tuning::Writers {
            whole: |scenario: &Scenario| self.files(scenario).ok().map(|(files, _)| files),
            quick: |scenario: &Scenario| {
                let mut unused = Report::default();
                self.target.write(scenario, quick, &mut unused).ok()
            },
        };
        let game = (self.target, self.options);
        if let Some(scenario) = tuning::settled(&source, &self.scenario, game, writers) {
            self.scenario = scenario;
        }
        let quickly = |scenario: &Scenario| {
            let mut unused = Report::default();
            self.target.write(scenario, quick, &mut unused).ok()
        };
        if let Some(scenario) = doors::steadied(self.target, &self.scenario, quickly) {
            self.scenario = scenario;
        }
        let write = |scenario: &Scenario| self.files(scenario).ok();
        self.bounces = Bounces::of(source, &self.scenario, self.options.effort, write);
        self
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
        let bounces = self.bounces.as_ref();
        let settled = bounces.and_then(|bounces| {
            let write = |scenario: &Scenario| self.files(scenario).ok().map(|(files, _)| files);
            bounces.settle(&self.scenario, (self.target, self.options), write)
        });
        self.files(settled.as_ref().unwrap_or(&self.scenario))
    }

    /// Writes the files of a scenario like this one.
    fn files(&self, scenario: &Scenario) -> Result<(NewScenario, Report), Box<dyn Error>> {
        let mut report = self.report.clone();
        let files = self.target.write(scenario, self.options, &mut report)?;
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
