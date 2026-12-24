//! TODO: what weapon is.

pub(crate) mod aiming;
pub(crate) mod backfire;
pub(crate) mod fuses;
pub(crate) mod gunfire;
pub(crate) mod hits;
pub(crate) mod misses;
pub(crate) mod read;
pub(crate) mod spread;
pub(crate) mod together;
pub(crate) mod write;

/// Distance at which nearly all real weapons start to lose damage, which is
/// farther than any map is wide.
pub(crate) const OUT_OF_REACH: f64 = 100_000.0;
