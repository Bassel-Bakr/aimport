//! The run itself: how long it lasts, what else ends it, how many lives everybody has, and what the player sees.

pub(crate) mod read;

/// Time limit in game seconds from which KovaaKs authors mean "no time limit".
pub(crate) const INFINITE_TIME: f64 = 100_000.0;
