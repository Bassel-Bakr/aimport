//! Lists the scenarios that are on this computer.

use std::path::PathBuf;

use super::steam::Steam;
use super::stem;
use crate::convert_all::collect;
use crate::game_file::extension_of;
use aimport_core::contracts::trainer::Trainer;
use aimport_core::convert::TRAINERS;

/// A scenario on this computer.
pub struct Found {
    /// Its file.
    pub path: PathBuf,
    /// Its name.
    pub name: String,
    /// Its game.
    pub game: &'static dyn Trainer,
    /// Whether it is from the workshop.
    pub is_shared: bool,
}

/// Lists the scenarios of all games in their Steam libraries by their names. Folders that cannot be read have none.
pub fn list(steam: &Steam) -> Vec<Found> {
    let mut all = Vec::new();
    for game in TRAINERS {
        for (index, folder) in game.scenario_folders().iter().enumerate() {
            let mut files = Vec::new();
            _ = collect(&steam.of(*game).join(folder), &mut files);
            files.retain(|path| extension_of(path).eq_ignore_ascii_case(game.extension()));
            all.extend(files.into_iter().map(|path| Found {
                name: stem(&path),
                path,
                game: *game,
                is_shared: index > 0,
            }));
        }
    }
    all.sort_by_cached_key(|found| (found.name.to_lowercase(), found.path.clone()));
    all
}
