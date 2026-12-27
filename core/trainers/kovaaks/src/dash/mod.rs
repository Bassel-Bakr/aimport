//! The abilities that change the level speed of a bot: dashes, sprints, and the pushes of bots that drift
//! (docs/porting-followup.md, C-046, C-047 and C-061).

pub(crate) mod drifts;
pub(crate) mod hurts;
pub(crate) mod read;
pub(crate) mod sprints;
pub(crate) mod write;
