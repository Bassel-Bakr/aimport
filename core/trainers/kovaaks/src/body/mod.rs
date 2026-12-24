//! TODO: what body is.

pub(crate) mod read;
pub(crate) mod write;

/// Seconds between two steps of the health that a character gains or loses by itself.
const HEALTH_STEP: f64 = 0.1;
