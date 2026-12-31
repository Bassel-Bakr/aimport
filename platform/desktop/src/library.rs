//! Finds the files that a scenario needs on this computer.

use std::fs;
use std::path::{Path, PathBuf, absolute};

use contracts::trainer::{FileName, Trainer};

/// Name of the folder that has all games and workshop items of a Steam library.
const STEAM: &str = "steamapps";

/// The folders that may have the files of a scenario.
pub struct Library {
    /// The folders, with the ones to search first at the start.
    folders: Vec<PathBuf>,
    /// The game, if somebody plays the scenario. Only then names can have folders before them.
    game: Option<&'static dyn Trainer>,
    /// Whether nothing but the folder of the scenario counts.
    is_apart: bool,
}

impl Library {
    /// Lists the folders for a scenario: its own, those of the game next to it,
    /// another one, and the one where Steam has the game.
    pub fn new(game: &dyn Trainer, scenario: &Path, other: Option<&Path>) -> Self {
        let scenario = absolute(scenario).unwrap_or_else(|_| scenario.to_owned());
        let own = scenario.parent().unwrap_or(&scenario);
        let mut folders = vec![own.to_owned()];
        let roots = [
            own.parent().map(Path::to_owned),
            other.map(Path::to_owned),
            installed(game, &scenario),
        ];
        for root in roots.into_iter().flatten() {
            let parts = game.part_folders().iter().map(|part| root.join(part));
            folders.extend(parts);
            folders.push(root);
        }
        Self {
            folders,
            game: None,
            is_apart: false,
        }
    }

    /// Finds the files like the game for a run that somebody plays, of a scenario of the workshop or of another one (docs/app.md, "Files that are missing").
    pub fn for_run(mut self, game: &'static dyn Trainer, is_shared: bool) -> Self {
        self.is_apart = is_shared && game.keeps_shared_apart();
        if self.is_apart {
            self.folders.truncate(1);
        }
        self.game = Some(game);
        self
    }

    /// Reads the first file with a name, unless there is none that can be read.
    pub fn find(&self, name: &FileName) -> Option<Vec<u8>> {
        let folders = self.folders.iter();
        let mut folders = folders.filter(|folder| !name.has_folder() || self.is_deep(folder, name));
        folders.find_map(|folder| fs::read(folder.join(name.to_string())).ok())
    }

    /// Tells whether the game looks in a folder for a name with folders before it: only in the one for files of its kind, or beside a scenario of the workshop.
    fn is_deep(&self, folder: &Path, name: &FileName) -> bool {
        let place = self.game.and_then(|game| game.folder_of(name.extension()));
        self.is_apart || place.is_some_and(|place| folder.ends_with(place))
    }
}

/// Returns the folder with the game's own files, if the scenario is in a Steam
/// library.
fn installed(game: &dyn Trainer, scenario: &Path) -> Option<PathBuf> {
    let mut parents = scenario.ancestors();
    let steam = parents.find(|parent| {
        let name = parent.file_name();
        name.is_some_and(|name| name.eq_ignore_ascii_case(STEAM))
    })?;
    Some(steam.join(game.installed_folder()?))
}

#[cfg(test)]
mod tests;
