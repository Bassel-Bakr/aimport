//! Scenario files of any known game.

use std::fs;
use std::path::Path;

use aimport_core::games::{self, GAMES, Game};
use aimport_core::problem::Problem;

/// A scenario file that was read without errors.
pub struct ScenarioFile {
    /// The game that the file is for.
    pub game: &'static dyn Game,
    /// The bytes of the file.
    pub content: Vec<u8>,
    /// Oddities that did not stop the file from being read.
    pub warnings: Vec<Problem>,
}

impl ScenarioFile {
    /// Reads a file in the format that its extension names.
    pub fn load(path: &Path) -> Result<Self, String> {
        let game = find_game(path)?;
        let content = fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
        let warnings = game.check(&content);
        Ok(Self {
            game,
            warnings: warnings.map_err(|problem| format!("{}: {problem}", path.display()))?,
            content,
        })
    }

    /// Writes the oddities as one line each, with the file's path.
    pub fn warning_lines(&self, path: &Path) -> String {
        let path = path.display();
        let warnings = self.warnings.iter();
        warnings
            .map(|warning| format!("warning: {path}: {warning}\n"))
            .collect()
    }
}

/// Finds the game that a file's extension names.
pub fn find_game(path: &Path) -> Result<&'static dyn Game, String> {
    let extension = path.extension().unwrap_or_default().to_string_lossy();
    games::find(&extension).ok_or_else(|| {
        let known: Vec<_> = GAMES
            .iter()
            .map(|game| format!(".{}", game.extension()))
            .collect();
        format!("{}: not a {} file", path.display(), known.join(" or "))
    })
}

/// Lists every known game with its extension.
pub fn list_games() -> String {
    let games = GAMES
        .iter()
        .map(|game| format!("  .{}  {}", game.extension(), game.name()));
    let games: Vec<_> = games.collect();
    format!("Scenario files:\n{}", games.join("\n"))
}
