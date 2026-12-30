//! What does something to characters in a map: launch pads, teleporters, and blocks that kill the player.
//!
//! Nothing in the game hurts bots or only hurts the player, and no teleporter waits. A launch pad gives
//! everybody the same speed, so that is the mean speed that the characters got in the source. Where these
//! differ, several launch pads share the place. Zones that nobody gets into are left out.
//!
//! The player is as big as every other one in Aimbeast. So a zone that only the player gets into moves
//! until the new body touches it at the same moment as the old one.

pub(crate) mod arrivals;
pub(crate) mod doors;
pub(crate) mod mirrors;
pub(crate) mod movers;
pub(crate) mod parts;
pub(crate) mod read;
pub(crate) mod route;
#[cfg(test)]
pub(crate) mod samples;
pub(crate) mod shoves;
pub(crate) mod springs;
#[cfg(test)]
mod tests;
pub(crate) mod things;
pub(crate) mod trapdoors;
pub(crate) mod users;
pub(crate) mod walls;
pub(crate) mod write;
