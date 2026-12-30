//! Where bots go by themselves: the directions of their movement profiles with their times, what stops
//! them or changes their speed meanwhile, and how they wait for a hit before they move.

pub(crate) mod coupled;
pub(crate) mod draws;
pub(crate) mod drifts;
pub(crate) mod freezes;
pub(crate) mod limits;
pub(crate) mod penalty;
pub(crate) mod read;
pub(crate) mod recordings;
pub(crate) mod renewals;
pub(crate) mod restarts;
pub(crate) mod rules;
pub(crate) mod speeds;
pub(crate) mod stops;
pub(crate) mod takes;
#[cfg(test)]
mod tests;
pub(crate) mod waiting;
pub(crate) mod write;
