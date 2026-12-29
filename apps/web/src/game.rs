//! The archive of the installed game that somebody has shown to the page (docs/web.md, "The folder of KovaaKs"). The page keeps the file, and the
//! converter asks it for pieces.

use archive::Archive;
use archive::pieces::Pieces;

/// Why a piece cannot be read any more, for example because the game was updated.
const LOST: &str =
    "The browser cannot read the archive of the game any more. Please choose it again.";

/// What the page can do for the converter.
#[cfg(target_arch = "wasm32")]
mod page {
    #[link(wasm_import_module = "page")]
    unsafe extern "C" {
        /// Writes the bytes of the file from a place on into the memory, and returns 1 if that worked.
        pub fn read(place: f64, size: usize, piece: *mut u8) -> u32;
    }
}

/// The file that the page keeps.
#[derive(Debug)]
struct Shown {
    /// How many bytes it has.
    length: u64,
}

impl Pieces for Shown {
    /// Returns how many bytes the page has counted.
    fn length(&self) -> u64 {
        self.length
    }

    /// Asks the page for a piece.
    fn read(&mut self, place: u64, piece: &mut [u8]) -> Result<(), String> {
        fill(place as f64, piece)
            .then_some(())
            .ok_or_else(|| LOST.to_owned())
    }
}

/// Lets the page fill a piece, and tells whether that worked.
#[cfg(target_arch = "wasm32")]
fn fill(place: f64, piece: &mut [u8]) -> bool {
    // SAFETY: the page writes as many bytes as the piece has, and only while this function waits for it.
    unsafe { page::read(place, piece.len(), piece.as_mut_ptr()) == 1 }
}

/// Fails, because only a browser has a page.
#[cfg(not(target_arch = "wasm32"))]
fn fill(_: f64, _: &mut [u8]) -> bool {
    false
}

/// Takes the archive that the page has, of which it knows the length, and lets the simulation of KovaaKs use it. If it cannot be read, everything stays as
/// it was.
pub fn take(length: Option<f64>) -> Result<(), String> {
    let length = length.ok_or("the archive has no length")? as u64;
    let archive = Archive::open(Shown { length })
        .map_err(|reason| format!("This file is of no use: {reason}."))?;
    archive::hand_over(move || Ok(archive));
    Ok(())
}
