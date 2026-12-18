//! The aim trainers that aimport knows. A new one needs its own module here
//! and one line in [`GAMES`].

use std::error::Error;

use crate::model::Scenario;
use crate::problem::Problem;
use crate::report::Report;

pub mod aimbeast;
pub mod kovaaks;

/// An aim trainer, and what aimport can do with its scenario files.
pub trait Game: Sync {
    /// Returns the name of the game.
    fn name(&self) -> &'static str;

    /// Returns the extension of its scenario files, without the dot.
    fn extension(&self) -> &'static str;

    /// Checks that a file is valid, and lists oddities that do not stop it from
    /// being read.
    fn check(&self, file: &[u8]) -> Result<Vec<Problem>, Problem>;

    /// Describes the whole content of a file as readable text.
    fn describe(&self, file: &[u8]) -> Result<String, Problem>;

    /// Reads a file called `name`, without its extension. The report has every
    /// setting that the model has no place for, and must not name another game.
    fn read(&self, file: &[u8], name: &str) -> Result<(Scenario, Report), Box<dyn Error>>;

    /// Writes a new file, and reports what became of every value of the model.
    fn write(&self, scenario: &Scenario, report: &mut Report) -> Result<Vec<u8>, Box<dyn Error>>;
}

/// Every known game.
pub static GAMES: &[&dyn Game] = &[&kovaaks::Kovaaks, &aimbeast::Aimbeast];

/// Finds the game whose scenario files have an extension, in any case.
pub fn find(extension: &str) -> Option<&'static dyn Game> {
    let mut games = GAMES.iter().copied();
    games.find(|game| game.extension().eq_ignore_ascii_case(extension))
}
