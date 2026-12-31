//! Bots, the player, zones and whole scenes, by rules whose settings a trainer chooses.

pub mod arena;
pub mod clocks;
mod course;
mod growth;
pub mod judge;
pub mod numbers;
pub mod poses;
pub mod renewals;
pub mod rooms;
#[cfg(any(test, feature = "samples"))]
pub mod samples;
pub mod scene;
pub mod score;
pub mod session;
pub mod stage;
pub mod traits;
pub mod zones;

pub use numbers::SIMULATION;
