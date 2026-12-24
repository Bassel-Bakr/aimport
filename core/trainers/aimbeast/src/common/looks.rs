//! The records for how far a bot looks for walls, floors and ceilings.

/// How far a bot looks to its left and its right.
pub(crate) const SIDES: [&str; 2] = ["Left Wall Detection Range", "Right Wall Detection Range"];

/// How far it looks ahead and back.
pub(crate) const ENDS: [&str; 2] = ["Forward Wall Detection Range", "Back Wall Detection Range"];

/// How far it looks up and down.
pub(crate) const HEIGHTS: [&str; 2] = ["Up Wall Detection Range", "Down Wall Detection Range"];

/// The share of these ranges in which a wall turns the bot around even if its time is not over.
pub(crate) const SHARE: &str = "Wall Detection Horizontal Force Swap Threshold";
