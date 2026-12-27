//! Numbers of the game's engine that several features count with.
use crate::KOVAAKS;
use contracts::SCENARIO;

/// Returns the gravity in the neutral scenario of whatever has the gravity 1 here.
pub(crate) fn pull() -> f64 {
    KOVAAKS.common_engine.world / SCENARIO.map.gravity
}
