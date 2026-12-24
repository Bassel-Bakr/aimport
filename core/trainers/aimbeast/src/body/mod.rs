//! The body of a character: its size and shape, its health, and what moves or stops it whatever its
//! movement profile is. A bot may also grow in its place instead of flying at the player.

pub(crate) mod growth;
pub(crate) mod read;
#[cfg(test)]
mod tests;
pub(crate) mod write;
