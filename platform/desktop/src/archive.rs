//! Gives the archive of the game that is installed on this computer to its reader (docs/app.md, "Models of characters").

use crate::steam::Steam;
use archive::pieces::Pieces;
use archive::{ARCHIVE, Archive};
use kovaaks::Kovaaks;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// Why nothing of the game can be read if its archive is missing.
const MISSING: &str =
    "KovaaKs is not installed on this computer, or its archive is not where it was";

/// A file on this computer.
#[derive(Debug)]
struct Installed {
    /// The file.
    file: File,
    /// How many bytes it has.
    length: u64,
}

impl Pieces for Installed {
    /// Returns how many bytes the file had when it was opened.
    fn length(&self) -> u64 {
        self.length
    }

    /// Reads a piece of the file.
    fn read(&mut self, place: u64, piece: &mut [u8]) -> Result<(), String> {
        let found = self.file.seek(SeekFrom::Start(place));
        found
            .and_then(|_| self.file.read_exact(piece))
            .map_err(|error| error.to_string())
    }
}

/// Lets the simulation of KovaaKs ask for the shapes of the installed game.
pub fn hand_over(steam: &Steam) {
    let file = steam.of(&Kovaaks).join(&ARCHIVE.file);
    archive::hand_over(move || unlock(&file));
}

/// Opens the archive of the game.
pub fn unlock(path: &Path) -> Result<Archive, String> {
    if !path.is_file() {
        return Err(MISSING.to_owned());
    }
    let open = || {
        let file = File::open(path).map_err(|error| error.to_string())?;
        let length = file.metadata().map_err(|error| error.to_string())?.len();
        Archive::open(Installed { file, length })
    };
    open().map_err(|reason| format!("{}: {reason}", path.display()))
}

#[cfg(test)]
mod tests;
