//! How bots move up and down over time, and how to make one move like another one.
//!
//! A run is played from event to event, and its heights are written down at fixed times. That is its
//! pattern. All chance comes from fixed seeds, so everything here gives the same result each time
//! and on each computer.

pub mod body;
pub mod dice;
pub mod look;
pub mod lots;
pub mod memory;
mod pace;
pub mod pushed;
pub mod search;

/// Returns the lowest and the highest place of the middle of a body in a room. It stays at the floor
/// if it does not fit.
pub fn bounds(room: f64, height: f64) -> [f64; 2] {
    let half = height / 2.0;
    [half, (room - half).max(half)]
}
