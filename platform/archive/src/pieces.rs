//! What an archive is read from. It has several GB, so it never is in memory as a whole.

use std::fmt::Debug;

/// Something that gives pieces of a file: a file on this computer, or one that somebody has shown to a page in a browser.
pub trait Pieces: Debug + Send {
    /// Returns how many bytes the file has.
    fn length(&self) -> u64;

    /// Fills a piece with the bytes from a place on, or says why that is not possible. The file has all of them.
    fn read(&mut self, place: u64, piece: &mut [u8]) -> Result<(), String>;
}
