//! The aim trainers that AimPort knows. A new one needs its own module here
//! and one line in [`GAMES`].

use std::error::Error;

use crate::convert::Effort;
use crate::draft::{Draft, Order};
use crate::model::Scenario;
use crate::problem::Problem;
use crate::report::Report;
use crate::scene::{Scene, Show};
use crate::session::Later;

pub mod aimbeast;
mod file_name;
pub mod kovaaks;
#[cfg(test)]
mod recorded;

pub use file_name::FileName;

/// Finds the content of a file that a scenario needs, if it is there.
pub type FindFile<'a> = &'a dyn Fn(&FileName) -> Option<Vec<u8>>;

/// A scenario that is played. It only has to wait if somebody plays it.
pub type Playing<'a> = Later<'a, Result<Scene, Box<dyn Error>>>;

/// An aim trainer, and what AimPort can do with its files.
pub trait Game: Sync {
    /// Returns the name of the game.
    fn name(&self) -> &'static str;

    /// Returns a short name of the game, for the names of converted scenarios.
    fn short_name(&self) -> &'static str;

    /// Returns the folders that have scenarios of the game, seen from the `steamapps` folder of a Steam
    /// library. New ones belong into the first one.
    fn scenario_folders(&self) -> &'static [&'static str];

    /// Returns the folder for new files with one of the [`Self::part_extensions`], seen from the
    /// [`Self::installed_folder`].
    fn folder_of(&self, _: &str) -> Option<&'static str> {
        None
    }

    /// Returns the extension of its scenario files, without the dot.
    fn extension(&self) -> &'static str;

    /// Returns the extensions of the files that its scenarios need, such as
    /// maps, without the dot. They can be checked and described, and are only
    /// converted together with a scenario.
    fn part_extensions(&self) -> &'static [&'static str] {
        &[]
    }

    /// Returns the names of the folders that have the files of
    /// [`Self::part_extensions`] when the game is installed. They are next to
    /// the folder with the scenarios.
    fn part_folders(&self) -> &'static [&'static str] {
        &[]
    }

    /// Returns the folder that has the [`Self::part_folders`] of the game's own
    /// files, seen from the `steamapps` folder of a Steam library.
    fn installed_folder(&self) -> Option<&'static str> {
        None
    }

    /// Checks that a file with one of these extensions is valid, and lists
    /// oddities that do not stop it from being read.
    fn check(&self, file: &[u8], extension: &str) -> Result<Vec<Problem>, Problem>;

    /// Describes the whole content of a file with one of these extensions as
    /// readable text.
    fn describe(&self, file: &[u8], extension: &str) -> Result<String, Problem>;

    /// Reads a scenario called `name`, without its extension, and the files that
    /// it needs. The report has every setting that the model has no place for,
    /// and must not name another game.
    fn read(
        &self,
        file: &[u8],
        name: &str,
        find_file: FindFile,
    ) -> Result<(Scenario, Report), Box<dyn Error>>;

    /// Reads a scenario like [`Self::read`], and plays it by the rules of the game for somebody who watches or
    /// plays.
    fn play<'a>(
        &'a self,
        file: &'a [u8],
        name: &'a str,
        find_file: FindFile<'a>,
        show: Show<'a>,
    ) -> Playing<'a>;

    /// Changes a copy of a scenario and of the files that it needs (docs/builder.md). What nobody changes stays as
    /// it is, also if the model has no place for it.
    fn edit(
        &self,
        file: &[u8],
        name: &str,
        find_file: FindFile,
        order: Order,
    ) -> Result<Draft, Box<dyn Error>>;

    /// Returns what [`Self::write`] has to find for a scenario. It remembers what was found before, so
    /// that is done only once for all scenarios.
    fn searches(&self, _: &Scenario, _: Effort) -> Vec<Search> {
        Vec::new()
    }

    /// Writes a new scenario, and reports what became of every value of the model. The effort says how
    /// long it may search for something better than its formulas.
    fn write(
        &self,
        scenario: &Scenario,
        effort: Effort,
        report: &mut Report,
    ) -> Result<NewScenario, Box<dyn Error>>;
}

/// Something that takes long to find, and that many scenarios may need.
pub struct Search {
    /// Everything that the result depends on, written as text.
    pub key: String,
    /// Finds and remembers the result.
    pub run: Box<dyn Fn() + Send + Sync>,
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

/// Finds no file, for scenarios that are read alone.
pub fn find_nothing(_: &FileName) -> Option<Vec<u8>> {
    None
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
