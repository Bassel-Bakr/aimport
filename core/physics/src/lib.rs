//! How a body walks, jumps, falls, is pushed and meets walls, whatever the game.

pub mod distances;
pub mod drag;
pub mod heights;
pub mod jet;
pub mod keys;
pub mod numbers;
pub mod obstacles;
pub mod pushing;
pub mod walking;
pub mod walls;

pub use numbers::PHYSICS;
