//! Codecs for the games' scenario files, and the problem type they share.

use std::error::Error;
use std::fmt;

pub mod aimbeast;
pub mod kovaaks;

/// Something wrong in a scenario file, and where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// Where the problem is.
    pub location: Location,
    /// What is wrong there.
    pub message: String,
}

impl Problem {
    /// Builds a problem from its location and message.
    pub(crate) fn new(location: Location, message: impl Into<String>) -> Self {
        Self {
            location,
            message: message.into(),
        }
    }
}

impl fmt::Display for Problem {
    /// Writes the location, a colon and the message.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.location, self.message)
    }
}

impl Error for Problem {}

/// A place in a scenario file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Location {
    /// One-based line number in the decoded text.
    Line(usize),
    /// Byte offset in the file as stored on disk.
    FileOffset(usize),
    /// Byte offset in the decompressed payload.
    PayloadOffset(usize),
}

impl fmt::Display for Location {
    /// Writes line numbers in decimal and byte offsets in hexadecimal.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Line(number) => write!(f, "line {number}"),
            Self::FileOffset(offset) => write!(f, "file offset {offset:#x}"),
            Self::PayloadOffset(offset) => write!(f, "payload offset {offset:#x}"),
        }
    }
}
