//! What a search for ends of a distance changes.

use serde::Deserialize;

/// What a bot can have other values of, to turn around before walls.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Setting {
    /// The far end of its distance: by which share of the room that it uses it is closer than the end of that.
    Far,
    /// The near end, in the same way.
    Near,
    /// The share of its times ahead and back.
    Times,
    /// How many times longer its time back is than before.
    Longer,
}
