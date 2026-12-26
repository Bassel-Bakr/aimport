//! Numbers of the game's engine that several features count with.

use contracts::scenario::map::GRAVITY;

/// Gravity in the neutral scenario of whatever has the gravity 1 here. The world of the game pulls it down with
/// 800 cm/s² (docs/porting-followup.md, C-096).
pub(crate) const PULL: f64 = 800.0 / GRAVITY;
