//! How bots move up and down over time, and how to make one move like another one.
//!
//! A run is played from event to event, and its heights are written down at fixed times. That is its
//! pattern. All chance comes from fixed seeds, so everything here gives the same result each time
//! and on each computer.

pub mod body;
pub mod dice;
pub mod look;
pub mod memory;
pub mod pushed;
pub mod search;

/// Seconds between two heights of a pattern.
pub const STEP: f64 = 0.2;

/// Number of heights in the pattern of one run.
pub const LENGTH: usize = 300;

/// Shortest time to the next event, so that a run always goes on.
pub const SOON: f64 = 1e-9;

/// Highest speed of a fall without another limit, which is that of the Unreal Engine.
pub const FASTEST_FALL: f64 = 4000.0;

/// Returns the lowest and the highest place of the middle of a body in a room. It stays at the floor
/// if it does not fit.
pub fn bounds(room: f64, height: f64) -> [f64; 2] {
    let half = height / 2.0;
    [half, (room - half).max(half)]
}
