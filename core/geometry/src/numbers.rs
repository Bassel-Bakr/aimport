//! The numbers of this crate, which are in `constants/geometry.json` (docs/constants.md).

use constants::Numbers;
use serde::Deserialize;

/// All numbers of this crate.
pub static GEOMETRY: Numbers<Geometry> = Numbers::new("geometry");

/// All numbers of this crate, by the module that uses them.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Geometry {
    /// Those of `gaps`.
    pub gaps: Gaps,
    /// Those of `mesh`.
    pub mesh: Mesh,
    /// Those of `rounds`.
    pub rounds: Rounds,
    /// Those of `solid`.
    pub solid: Solid,
    /// Those of `space`.
    pub space: Space,
    /// Those of `turns`.
    pub turns: Turns,
}

/// The numbers of `gaps`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gaps {
    /// The most steps to better corners.
    pub rounds: usize,
    /// How much shorter in centimetres a gap may still get when it counts as the shortest one.
    pub rounding: f64,
    /// Below what a share counts as nothing, also that of a length that is not along the others.
    pub flat: f64,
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

/// The numbers of `rounds`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rounds {
    /// How far apart in centimetres two places of an outline can be that are the same.
    pub same: f64,
}

/// The numbers of `solid`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Solid {
    /// Number of flat sides that stand for a full circle.
    pub circle_sides: usize,
    /// The same for a tube. Its inner side can guide a player, so it has as many as the mesh of KovaaKs.
    pub tube_sides: usize,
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
    /// How alike two turns are, from 0 to 1, when the way between them counts as straight (0x141555880 in KovaaKs).
    pub alike: f64,
}

/// The numbers of `turns`, which are those of KovaaKs with 32 bits.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Turns {
    /// A whole round in degrees (0x143babca0).
    pub whole: f32,
    /// From which number on none has a part behind the point (0x143babcb0).
    pub large: f32,
    /// Half of a degree in radians (0x143babb60).
    pub half_degree: f32,
    /// How many rounds a radian is (0x143babb90).
    pub per_round: f32,
    /// A round in radians (0x143babc50).
    pub round: f32,
    /// Half of one (0x143babc40).
    pub half_round: f32,
    /// A quarter of one (0x143babc10).
    pub quarter_round: f32,
    /// The factors of the powers of an angle for its sine, from the first to the eleventh (0x143c8de00 and 0x143c8ddd0).
    pub sine: [f32; 6],
    /// Those for its cosine, from none to the tenth (0x143c8de10 and 0x143c8dde0).
    pub cosine: [f32; 6],
    /// Those of a sine for the angle that is left to a quarter of a round, before that is multiplied with a root (0x143f6cd0c to 0x143f6ccd0).
    pub arc_sine: [f32; 8],
    /// Those of a tangent for its angle, from the first power to the thirteenth (0x143baf340 and 0x143f51b2c to 0x143f51b18).
    pub arc_tangent: [f32; 7],
    /// A radian in degrees (0x143bb2a28).
    pub degrees: f32,
    /// Twice that (0x143bb2a2c).
    pub two_degrees: f32,
    /// How far something must look up or down to have no yaw of its own, as half of the sine of its pitch (0x143f6ccf8).
    pub steep: f32,
    /// The pitch that it has then, in degrees.
    pub upright: f32,
}
