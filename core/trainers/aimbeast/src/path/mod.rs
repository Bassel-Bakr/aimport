//! How bots follow a path, which the game does not have. They do so on an invisible block that
//! moves ([`rides`]), or along a track of launch pads ([`write`](mod@write)).

pub(crate) mod flights;
pub(crate) mod gates;
pub(crate) mod layers;
pub(crate) mod read;
pub(crate) mod rides;
#[cfg(test)]
pub(crate) mod samples;
pub(crate) mod shuttles;
pub(crate) mod track;
pub(crate) mod ways;
pub(crate) mod write;
