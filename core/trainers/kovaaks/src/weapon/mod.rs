//! The weapons of the player and the bots: their hits, spread and explosions, and how bots shoot
//! (docs/kovaaks-sce-format.md, section 4.6).

pub(crate) mod aiming;
pub(crate) mod backfire;
pub(crate) mod fuses;
pub(crate) mod gunfire;
pub(crate) mod hits;
pub(crate) mod misses;
pub(crate) mod read;
pub(crate) mod spread;
pub(crate) mod strikes;
pub(crate) mod together;
pub(crate) mod write;

/// Distance at which nearly all real weapons start to lose damage, which is
/// farther than any map is wide.
const OUT_OF_REACH: f64 = 100_000.0;
