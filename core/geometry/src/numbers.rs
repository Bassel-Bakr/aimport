//! The numbers of this crate, which are in `constants/geometry.json` (docs/constants.md).

use constants::Numbers;
use serde::Deserialize;

/// All numbers of this crate.
pub static GEOMETRY: Numbers<Geometry> = Numbers::new("geometry");

/// All numbers of this crate, by the module that uses them.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Geometry {
    /// Those of `mesh`.
    pub mesh: Mesh,
    /// Those of `solid`.
    pub solid: Solid,
    /// Those of `space`.
    pub space: Space,
}

/// The numbers of `mesh`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mesh {
    /// Smallest length of a solid in centimetres. Some blocks are flat.
    pub thinnest: f64,
    /// Largest difference between two corners that count as the same, as a share of
    /// the length of a shape.
    pub near: f64,
}

/// The numbers of `solid`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Solid {
    /// Number of flat sides that stand for a full circle.
    pub circle_sides: usize,
    /// Number of flat sides that stand for a quarter of a large circle.
    pub quarter_sides: usize,
    /// Number of flat rings that stand for a half ball.
    pub dome_rings: usize,
}

/// The numbers of `space`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Space {
    /// Share of the length by which a corner may miss a flat side or a straight edge.
    pub flatness: f64,
    /// Most centimetres by which a corner may miss a long side or edge, so that long thin bodies keep
    /// their sides. No corner of an installed map misses its side by more than 0.72.
    pub most_flatness: f64,
    /// Distance in centimetres by which a corner may always miss a flat side.
    pub rounding: f64,
}
