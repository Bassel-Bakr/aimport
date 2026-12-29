//! Reads the models of KovaaKs' characters and the bodies of its brushes and props out of the archive of an installed game (docs/app.md, "Models of
//! characters"). The program finds that by itself, and in a browser, somebody shows it to the page (docs/web.md).
//!
//! AimPort has no content of the game. So everything here only knows how the engine writes its files, and any value that it does not expect is
//! an error with a sentence for the player. Nothing is written, and an archive that is encrypted stays closed.

pub mod animations;
pub mod bytes;
pub mod dresses;
pub mod index;
pub mod meshes;
pub mod models;
pub mod numbers;
pub mod package;
pub mod pieces;
#[cfg(test)]
mod samples;
pub mod sequences;
pub mod shapes;
pub mod values;

pub use index::Archive;
use meshes::Shelf;
pub use numbers::ARCHIVE;
use package::Package;
use std::sync::{Arc, LazyLock, Mutex, OnceLock, PoisonError};

/// What the game calls the folder with its own content, and the one with that of the engine.
const CONTENT: [&str; 2] = ["/Game/", "/Engine/"];

/// The archive of the game, or why it cannot be read.
type Opened = Mutex<Result<Archive, String>>;

/// Lets the simulation of KovaaKs ask for the models of its characters and their meshes, and for the bodies of its brushes and props. The archive is only
/// opened when a scenario needs one of them, and stays open then.
pub fn hand_over(open: impl FnOnce() -> Result<Archive, String> + Send + 'static) {
    let archive = Arc::new(LazyLock::new(move || Mutex::new(open())));
    let shelf = OnceLock::new();
    let own = Arc::clone(&archive);
    kovaaks::prepared::offer(move |name| {
        with(&own, |archive| {
            let shelf = shelf.get_or_init(|| Shelf::open(archive)).as_ref();
            shelf.map_err(Clone::clone)?.read(archive, name)
        })
    });
    let own = Arc::clone(&archive);
    kovaaks::dresses::offer(move || with(&own, dresses::read));
    kovaaks::models::offer(move || with(&archive, models::read));
}

/// Does something with the archive if it can be read.
fn with<T>(
    archive: &Opened,
    work: impl FnOnce(&mut Archive) -> Result<T, String>,
) -> Result<T, String> {
    let mut archive = archive.lock().unwrap_or_else(PoisonError::into_inner);
    work(archive.as_mut().map_err(|reason| reason.clone())?)
}

/// Reads a file with objects, which the game knows by its path.
pub fn open(archive: &mut Archive, path: &str) -> Result<Package, String> {
    let folders = CONTENT.iter().zip(&ARCHIVE.content);
    let file = folders
        .filter_map(|(name, folder)| Some(format!("{folder}{}", path.strip_prefix(name)?)))
        .next();
    let file = file.ok_or_else(|| format!("{path} is not in the content of the game"))?;
    let parts = [
        archive.read(&format!("{file}.uasset"))?,
        archive.read(&format!("{file}.uexp"))?,
    ];
    Package::read(parts).map_err(|reason| format!("{path}: {reason}"))
}

/// Returns a setting that has to be there.
fn wanted<T>(value: Result<Option<T>, String>, name: &str) -> Result<T, String> {
    value?.ok_or_else(|| format!("{name} is missing"))
}

/// Splits the path of an object into that of its file and its own name.
fn split(path: &str) -> Result<(&str, &str), String> {
    path.rsplit_once('.')
        .ok_or_else(|| format!("{path} names no object"))
}

#[cfg(test)]
mod tests;
