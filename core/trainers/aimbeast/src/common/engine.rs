//! Numbers of the game's engine that several features count with.
use contracts::SCENARIO;

/// How the world of the game pulls down whatever has the gravity 1, in cm/s² (docs/porting-followup.md, C-096).
const WORLD: f64 = 1350.0;

/// Returns the gravity in the neutral scenario of whatever has the gravity 1 here.
pub(crate) fn pull() -> f64 {
    WORLD / SCENARIO.map.gravity
}

/// Delay in seconds that nobody notices, because it is about one frame long.
pub(crate) const FRAME: f64 = 0.02;
