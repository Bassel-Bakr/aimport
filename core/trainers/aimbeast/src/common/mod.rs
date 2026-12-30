//! What several features need: the shapes of blocks and bodies, records that more than one feature reads
//! or writes, and rules of the game that more than one follows.
//!
//! Features use this and the format of the files, but not each other. What only one of them needs stays
//! with it.

pub(crate) mod blocks;
pub(crate) mod bodies;
pub(crate) mod engine;
pub(crate) mod events;
pub(crate) mod free;
pub(crate) mod hole;
pub(crate) mod kinds;
pub(crate) mod lifts;
pub(crate) mod listed;
pub(crate) mod looks;
pub(crate) mod meshes;
pub(crate) mod pads;
pub(crate) mod places;
pub(crate) mod portals;
pub(crate) mod profiles;
pub(crate) mod rides;
pub(crate) mod room;
pub(crate) mod steering;
pub(crate) mod trials;
pub(crate) mod ways;
pub(crate) mod weapons;
