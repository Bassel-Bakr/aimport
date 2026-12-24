//! Finds the files that a scenario needs on this computer.

use std::fs;
use std::path::{Path, PathBuf, absolute};

use aimport_core::contracts::trainer::{FileName, Trainer};

/// Name of the folder that has all games and workshop items of a Steam library.
const STEAM: &str = "steamapps";

/// The folders that may have the files of a scenario.
pub struct Library {
    /// The folders, with the ones to search first at the start.
    folders: Vec<PathBuf>,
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
        Self { folders }
    }

    /// Reads the first file with a name, unless there is none that can be read.
    pub fn find(&self, name: &FileName) -> Option<Vec<u8>> {
        let mut folders = self.folders.iter();
        folders.find_map(|folder| fs::read(folder.join(name.to_string())).ok())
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

/// Tests for the folders.
#[cfg(test)]
mod tests {
    use super::*;
    use aimport_core::convert::find;

    /// A file that is in several folders comes from the nearest one.
    #[test]
    fn nearest_files_are_found() {
        let game = find("scen").expect("the game is known");
        let root = std::env::temp_dir().join(format!("aimport-library-{}", std::process::id()));
        let steam = root.join("SteamApps");
        let scenario = steam.join("workshop/content/1/2/A.scen");
        let installed = steam.join(game.installed_folder().expect("Steam has the game"));
        let other = root.join("other");
        let places = [
            installed.join("Weapons"),
            other.join("Weapons"),
            other.clone(),
            steam.join("workshop/content/1/Weapons"),
            steam.join("workshop/content/1/2"),
        ];
        let library = Library::new(game, &scenario, Some(&other));
        let name = FileName::new("B", "weap").expect("the name is valid");
        assert_eq!(library.find(&name), None);
        for (index, place) in (0..).zip(&places) {
            fs::create_dir_all(place).expect("the folder is new");
            fs::write(place.join("B.weap"), [index]).expect("the folder is there");
            let expected = if index == 2 { 1 } else { index };
            assert_eq!(library.find(&name), Some(vec![expected]));
        }
        let outside = Library::new(game, &root.join("x/A.scen"), None);
        assert_eq!(outside.find(&name), None);
        fs::remove_dir_all(&root).expect("only this test uses the folder");
    }
}
