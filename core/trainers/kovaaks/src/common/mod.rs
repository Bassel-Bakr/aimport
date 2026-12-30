//! What several features share: how bots use their abilities and take turns with their keys, where characters
//! appear, and which bots, teams and waypoints there are.
//!
//! This layer knows the format and no feature. What only one feature needs belongs into that feature.

pub(crate) mod ability;
pub(crate) mod charges;
pub(crate) mod ends;
pub(crate) mod engine;
pub(crate) mod explosion;
pub(crate) mod fuse;
pub(crate) mod heading;
pub(crate) mod installed;
pub(crate) mod kinds;
pub(crate) mod rise;
pub(crate) mod slots;
pub(crate) mod step;
pub(crate) mod teams;
pub(crate) mod times;
pub(crate) mod tries;
pub(crate) mod turns;
pub(crate) mod waypoints;
