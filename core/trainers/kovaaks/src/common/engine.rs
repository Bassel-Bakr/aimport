//! Numbers of the game's engine that several features count with.
use contracts::SCENARIO;

/// How the world of the game pulls down whatever has the gravity 1, in cm/s² (docs/porting-followup.md, C-096).
const WORLD: f64 = 800.0;

/// Returns the gravity in the neutral scenario of whatever has the gravity 1 here.
pub(crate) fn pull() -> f64 {
    WORLD / SCENARIO.map.gravity
}

/// Factor for the friction of any character while it stops. The game never uses the one of a profile
/// (docs/porting-followup.md, C-096).
pub(crate) const BRAKING: f64 = 1.0;
