//! What of a character has changed since others have been told how it is, as one bit for each part of it. So nobody has to compare all of it to know that.

/// Some parts of a character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Changes(u8);

impl Changes {
    /// No part.
    pub const NONE: Self = Self(0);
    /// The sizes of the pieces of its body.
    pub const PIECES: Self = Self(1);
    /// How the shapes of it move.
    pub const HULLS: Self = Self(2);
    /// All parts.
    pub const ALL: Self = Self(3);

    /// Adds some parts.
    pub fn add(&mut self, parts: Self) {
        self.0 |= parts.0;
    }

    /// Tells whether any of some parts is among them.
    pub fn has(self, parts: Self) -> bool {
        self.0 & parts.0 != 0
    }
}
