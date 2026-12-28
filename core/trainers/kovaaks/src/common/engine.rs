//! Numbers of the game's engine that several features count with.
use crate::KOVAAKS;

/// Returns the acceleration in cm/s² of the fall of whatever has the multiplier 1 in this game.
pub(crate) fn pull() -> f64 {
    KOVAAKS.common_engine.world
}
