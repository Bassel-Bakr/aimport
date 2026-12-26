//! Numbers of the game's engine that several features count with.

use contracts::scenario::map::GRAVITY;

/// Gravity in the neutral scenario of whatever has the gravity 1 here. The world of the game pulls it down with
/// 1350 cm/s² (docs/porting-followup.md, C-096).
pub(crate) const PULL: f64 = 1350.0 / GRAVITY;

/// Delay in seconds that nobody notices, because it is about one frame long.
pub(crate) const FRAME: f64 = 0.02;
