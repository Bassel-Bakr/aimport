//! What AimPort can do with the files of an aim trainer.

use std::error::Error;

use super::draft::{Draft, Order};
use super::run::Later;
use super::scene::{Scene, Show};
use super::{Effort, NewScenario, Options};
use crate::problem::Problem;
use crate::report::Report;
use crate::scenario::Scenario;
use crate::take::{Saved, Take};

mod file_name;

pub use file_name::{FileName, is_allowed, is_device, leads_out};

/// Finds the content of a file that a scenario needs, if it is there.
pub type FindFile<'a> = &'a dyn Fn(&FileName) -> Option<Vec<u8>>;

/// A bot of a scenario that is played without the others.
#[derive(Debug, Clone, Copy)]
pub struct Alone<'a> {
    /// Its name.
    pub bot: &'a str,
    /// The name of the only pattern that it uses.
    pub pattern: &'a str,
}

/// A scenario that is played. It only has to wait if somebody plays it.
pub type Playing<'a> = Later<'a, Result<Scene, Box<dyn Error>>>;

/// The size of a body in centimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Figure {
    /// Its height.
    pub height: f64,
    /// How far its eyes are above its feet.
    pub eyes: f64,
    /// Its radius.
    pub radius: f64,
}

/// An aim trainer, and what AimPort can do with its files.
pub trait Trainer: Sync {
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

    /// Tells whether the game only gives a scenario of the workshop files that are right beside it.
    fn keeps_shared_apart(&self) -> bool {
        false
    }

    /// Returns the body that every player of the game has, if it has only one.
    fn body(&self) -> Option<Figure> {
        None
    }

    /// Returns the file of a scenario in which everything is larger by a factor, with all speeds and accelerations, so that all angles and times stay. There is none if
    /// something in it cannot grow.
    fn enlarged(&self, _file: &[u8], _factor: f64) -> Option<Vec<u8>> {
        None
    }

    /// Returns the file of a scenario whose bots have by their own settings the size and the speed that settings for all bots together give them, and both factors. There is none if
    /// nothing does that.
    fn settled(&self, _file: &[u8]) -> Option<(Vec<u8>, [f64; 2])> {
        None
    }

    /// Checks that a file with one of these extensions is valid, and lists
    /// oddities that do not stop it from being read.
    fn check(&self, file: &[u8], extension: &str) -> Result<Vec<Problem>, Problem>;

    /// Describes the whole content of a file with one of these extensions as
    /// readable text.
    fn describe(&self, file: &[u8], extension: &str) -> Result<String, Problem>;

    /// Reads a scenario called `name`, without its extension, and the files that
    /// it needs. The report has every setting that the neutral scenario has no place for,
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

    /// Plays only one bot of a scenario with one of its patterns, and those that push it, if the game can tell that apart.
    fn play_alone<'a>(
        &'a self,
        _file: &'a [u8],
        _name: &'a str,
        _find_file: FindFile<'a>,
        _who: Alone<'a>,
        _show: Show<'a>,
    ) -> Option<Playing<'a>> {
        None
    }

    /// Changes a copy of a scenario and of the files that it needs (docs/builder.md). What nobody changes stays as
    /// it is, also if the neutral scenario has no place for it.
    fn edit(
        &self,
        file: &[u8],
        name: &str,
        find_file: FindFile,
        order: Order,
    ) -> Result<Draft, Box<dyn Error>>;

    /// Returns the tags that a scenario has for a search.
    fn tags(&self, _: &[u8]) -> Vec<String> {
        Vec::new()
    }

    /// Saves the movement of a bot in the files that this game has for that (docs/app.md).
    fn save(&self, take: &Take) -> Result<Saved, Box<dyn Error>>;

    /// Returns what [`Self::write`] has to find for a scenario. It remembers what was found before, so
    /// that is done only once for all scenarios.
    fn searches(&self, _: &Scenario, _: Effort) -> Vec<Search> {
        Vec::new()
    }

    /// Tells whether the option for recordings brings a bot closer.
    fn can_record(&self, _: &Scenario) -> bool {
        false
    }

    /// Writes a new scenario, and reports what became of every value of the neutral scenario. The options say how
    /// long it may search for something better than its formulas, and whether it may use recordings.
    fn write(
        &self,
        scenario: &Scenario,
        options: Options,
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

/// Finds no file, for scenarios that are read alone.
pub fn find_nothing(_: &FileName) -> Option<Vec<u8>> {
    None
}

/// Returns the extensions of all files of a game, with the scenarios first.
pub fn extensions(game: &dyn Trainer) -> Vec<&'static str> {
    [&[game.extension()], game.part_extensions()].concat()
}
