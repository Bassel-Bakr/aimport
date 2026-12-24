//! The body of a character: its hitboxes, its eyes and its health (docs/kovaaks-sce-format.md, section 4.4).

pub(crate) mod read;
pub(crate) mod write;

/// Seconds between two steps of the health that a character gains or loses by itself.
const HEALTH_STEP: f64 = 0.1;
