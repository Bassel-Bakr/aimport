//! The numbers of this crate, which are in `constants/scenario.json` (docs/constants.md).

use constants::Numbers;
use serde::Deserialize;

/// All numbers of this crate.
pub static SCENARIO: Numbers<Scenario> = Numbers::new("scenario");

/// All numbers of this crate, by the module that uses them.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    /// Those of `scenario::map`.
    pub map: Map,
    /// Those of `scenario::profiles`.
    pub profiles: Profiles,
    /// Those of `score`.
    pub score: Score,
}

/// The numbers of `scenario::map`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Map {
    /// Gap in centimetres that still counts as no gap.
    pub touch: f64,
    /// Acceleration in cm/s² of a fall with the gravity 1. The worlds of the games have others, which their trainers know.
    pub gravity: f64,
    /// Size in centimetres of the floor that a map without anything solid gets.
    pub floor: [f64; 3],
}

/// The numbers of `scenario::profiles`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profiles {
    /// Distance from the player from which on no bot is too far away, because hardly any
    /// map is that wide.
    pub farthest: f64,
    /// Shortest time in seconds that a bot takes a pattern, because it only changes it once in a
    /// frame.
    pub shortest_pattern: f64,
}

/// The numbers of `score`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Score {
    /// Real seconds of hits within which a bot dies whose hits are clicks and no tracking.
    pub click: f64,
}
