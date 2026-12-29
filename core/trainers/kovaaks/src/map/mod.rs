//! The map: its solids, props and spawn points, as a JSON object or a Reflex map (docs/kovaaks-sce-format.md,
//! section 5), and its pieces for the builder.

pub(crate) mod bends;
pub(crate) mod bodies;
pub(crate) mod colours;
pub(crate) mod drawings;
pub(crate) mod json;
pub(crate) mod labels;
pub(crate) mod light;
pub(crate) mod meshes;
pub(crate) mod objects;
pub(crate) mod pieces;
pub mod prepared;
pub(crate) mod props;
pub(crate) mod read;
pub(crate) mod reflex;
pub(crate) mod shells;
pub(crate) mod turns;
pub(crate) mod write;
