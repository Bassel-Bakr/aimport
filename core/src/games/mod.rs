//! The aim trainers that aimport knows. A new one needs its own module here
//! and one line in [`GAMES`].

use std::error::Error;

use crate::model::Scenario;
use crate::problem::Problem;
use crate::report::Report;

pub mod aimbeast;
pub mod kovaaks;

/// An aim trainer, and what aimport can do with its files.
pub trait Game: Sync {
    /// Returns the name of the game.
    fn name(&self) -> &'static str;

    /// Returns the extension of its scenario files, without the dot.
    fn extension(&self) -> &'static str;

    /// Returns the extensions of the files that its scenarios need, such as
    /// maps, without the dot. They can be checked and described, and are only
    /// converted together with a scenario.
    fn part_extensions(&self) -> &'static [&'static str] {
        &[]
    }

    /// Checks that a file with one of these extensions is valid, and lists
    /// oddities that do not stop it from being read.
    fn check(&self, file: &[u8], extension: &str) -> Result<Vec<Problem>, Problem>;

    /// Describes the whole content of a file with one of these extensions as
    /// readable text.
    fn describe(&self, file: &[u8], extension: &str) -> Result<String, Problem>;

    /// Reads a scenario called `name`, without its extension. The report has
    /// every setting that the model has no place for, and must not name another
    /// game.
    fn read(&self, file: &[u8], name: &str) -> Result<(Scenario, Report), Box<dyn Error>>;

    /// Writes a new scenario, and reports what became of every value of the model.
    fn write(
        &self,
        scenario: &Scenario,
        report: &mut Report,
    ) -> Result<NewScenario, Box<dyn Error>>;
}

/// A new scenario, and the files that it needs next to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewScenario {
    /// Content of the scenario's file.
    pub content: Vec<u8>,
    /// The other files. No two have the same name on Windows.
    pub parts: Vec<Part>,
}

/// A file that a new scenario needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// Name that other files use, which is valid on Windows.
    pub name: String,
    /// Extension, without the dot.
    pub extension: &'static str,
    /// Content of the file.
    pub content: Vec<u8>,
}

impl Part {
    /// Returns the name with the extension.
    pub fn file_name(&self) -> String {
        format!("{}.{}", self.name, self.extension)
    }
}

/// Every known game.
pub static GAMES: &[&dyn Game] = &[&kovaaks::Kovaaks, &aimbeast::Aimbeast];

/// Returns the extensions of all files of a game, with the scenarios first.
pub fn extensions(game: &dyn Game) -> Vec<&'static str> {
    [&[game.extension()], game.part_extensions()].concat()
}

/// Finds the game that has files with an extension, in any case.
pub fn find(extension: &str) -> Option<&'static dyn Game> {
    let is_it = |known: &&str| known.eq_ignore_ascii_case(extension);
    let mut games = GAMES.iter().copied();
    games.find(|game| extensions(*game).iter().any(is_it))
}
