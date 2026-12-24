//! aimport-core: the codec, reader and writer of each aim trainer, the scenario
//! model they share, and the conversion between any two of them.

pub mod contracts;
pub mod convert;
pub mod desk;
mod distances;
pub mod draft;
pub mod games;
mod heights;
mod judge;
pub mod model;
pub mod obstacles;
pub mod parallel;
pub mod problem;
mod pushing;
#[cfg(test)]
mod recorded;
pub mod report;
#[cfg(test)]
mod samples;
pub mod scene;
pub mod session;
mod settings;
mod stage;
mod tables;
mod walking;
mod walls;
mod zones;
