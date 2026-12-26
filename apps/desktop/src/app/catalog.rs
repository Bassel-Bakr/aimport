//! Lists the scenarios that are on this computer.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use super::stem;
use crate::convert_all::collect;
use crate::game_file::extension_of;
use contracts::trainer::Trainer;
use convert::TRAINERS;
use platform::steam::Steam;

/// A scenario on this computer.
#[derive(Clone)]
pub struct Found {
    /// Its file.
    pub path: PathBuf,
    /// Its name.
    pub name: String,
    /// Its game.
    pub game: &'static dyn Trainer,
    /// Whether it is from the workshop.
    pub is_shared: bool,
    /// Whether its file was not there anymore when the folders were read again.
    pub is_gone: bool,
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
                is_gone: false,
            }));
        }
    }
    all.sort_by_cached_key(|found| (found.name.to_lowercase(), found.path.clone()));
    all
}

/// Puts scenarios behind the others. Those that are in the list keep their place there.
pub fn merge(all: &mut Vec<Arc<Found>>, new: Vec<Found>) {
    let places = all.iter().map(|found| found.path.clone()).zip(0..);
    let places: HashMap<PathBuf, usize> = places.collect();
    for found in new {
        match places.get(&found.path) {
            Some(index) => all[*index] = Arc::new(found),
            None => all.push(Arc::new(found)),
        }
    }
}
