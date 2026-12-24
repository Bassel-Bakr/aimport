//! The launch pads that lead a bot along a path.

use geometry::space::Point;
use geometry::space::Rotation;

/// A launch pad of a track, in the coordinates of the model: a gate across the way to a point, which sends
/// the bot on to the next one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TrackPad {
    /// Middle of its box.
    pub middle: Point,
    /// How it is turned: its first axis leads along the way to its point.
    pub rotation: Rotation,
    /// Thickness of its box along that way, and its width and height.
    pub size: Point,
    /// Speed that it gives along the way to the next point.
    pub speed: Point,
}
