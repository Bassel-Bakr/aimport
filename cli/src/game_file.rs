//! Files of any known game.

use std::fs;
use std::path::Path;

use aimport_core::contracts::trainer::{Trainer, extensions};
use aimport_core::convert::{TRAINERS, find};
use aimport_core::problem::Problem;

/// A file that was read without errors.
pub struct GameFile {
    /// The game that the file is for.
    pub game: &'static dyn Trainer,
    /// The extension of the file, without the dot.
    pub extension: String,
    /// The bytes of the file.
    pub content: Vec<u8>,
    /// Oddities that did not stop the file from being read.
    pub warnings: Vec<Problem>,
}

impl GameFile {
    /// Reads a file in the format that its extension names.
    pub fn load(path: &Path) -> Result<Self, String> {
        let game = find_game(path)?;
        let content = fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
        let extension = extension_of(path);
        let warnings = game.check(&content, &extension);
        Ok(Self {
            game,
            extension,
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

/// Returns the extension of a path, without the dot.
pub fn extension_of(path: &Path) -> String {
    let extension = path.extension().unwrap_or_default();
    extension.to_string_lossy().into_owned()
}

/// Finds the game that a file's extension names.
fn find_game(path: &Path) -> Result<&'static dyn Trainer, String> {
    find(&extension_of(path)).ok_or_else(|| {
        let known = TRAINERS.iter().flat_map(|game| extensions(*game));
        format!("{}: not a {} file", path.display(), join(known))
    })
}

/// Finds the game that a file's extension names, if it is the one of scenarios.
pub fn find_scenario_game(path: &Path) -> Result<&'static dyn Trainer, String> {
    scenario_game(&extension_of(path)).ok_or_else(|| {
        let known = join(TRAINERS.iter().map(|game| game.extension()));
        let path = path.display();
        format!("{path}: only scenarios can be converted, which are {known} files")
    })
}

/// Finds the game whose scenario files have an extension, in any case.
pub fn scenario_game(extension: &str) -> Option<&'static dyn Trainer> {
    let mut games = TRAINERS.iter().copied();
    games.find(|game| game.extension().eq_ignore_ascii_case(extension))
}

/// Joins extensions for an error message.
fn join(extensions: impl Iterator<Item = &'static str>) -> String {
    let extensions: Vec<_> = extensions.map(|it| format!(".{it}")).collect();
    extensions.join(" or ")
}

/// Lists every known game with its extensions.
pub fn list_games() -> String {
    let mut lines = vec!["Scenario files:".to_owned()];
    let list = |game: &&dyn Trainer| format!("  .{}  {}", game.extension(), game.name());
    lines.extend(TRAINERS.iter().map(list));
    lines.push("Other files, which can only be inspected and validated:".to_owned());
    for game in TRAINERS {
        let parts = game.part_extensions().iter();
        lines.extend(parts.map(|part| format!("  .{part}  {}", game.name())));
    }
    lines.join("\n")
}
