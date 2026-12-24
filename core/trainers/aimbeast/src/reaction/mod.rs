//! What hits and other bots do to a bot: hits turn it around, slow it down or push it, and other bots
//! keep it off the floor and the ceiling.

pub(crate) mod hits;
pub(crate) mod jetpack;
pub(crate) mod knockback;
pub(crate) mod pushes;
pub(crate) mod read;
pub(crate) mod replacement;
#[cfg(test)]
pub(crate) mod samples;
pub(crate) mod slowing;
#[cfg(test)]
mod tests;
pub(crate) mod tuning;
pub(crate) mod write;
