//! How bots follow a path, which the game does not have. They do so along a track of launch pads
//! ([`write`](mod@write)), or by hopping along spawn points ([`hops`]).

pub(crate) mod gates;
pub(crate) mod hops;
pub(crate) mod layers;
pub(crate) mod read;
#[cfg(test)]
pub(crate) mod samples;
pub(crate) mod track;
pub(crate) mod ways;
pub(crate) mod write;
