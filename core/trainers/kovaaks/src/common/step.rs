//! Reads where a character appears next to its spawn point.

use crate::common::rise::Rise;
use crate::file::text::parse_vector;
use geometry::space::Point;
use support::settings::Settings;

/// Where a character appears next to its spawn point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Step {
    /// Distance to the middle of a box.
    middle: Point,
    /// Size of the box, in which the character appears at random.
    pub(crate) size: Point,
    /// How far the middle of the body is above that.
    rise: f64,
}

impl Step {
    /// Reads the random distance, or the fixed one of older files if an end of it is missing.
    pub(crate) fn read(profile: &Settings) -> Self {
        let ends =
            ["SpawnOffsetMin", "SpawnOffsetMax"].map(|key| profile.get(key).map(parse_vector));
        let fixed = ["SpawnXOffset", "SpawnYOffset", "VerticalSpawnOffset"];
        let fixed = Point::from(fixed.map(|key| profile.signed(key)));
        let [low, high] = match ends {
            [Some(low), Some(high)] => [low, high],
            _ => [fixed; 2],
        };
        Self {
            middle: (low + high) * 0.5,
            size: Point::from((high - low).axes().map(f64::abs)),
            rise: Rise::read(profile).body(),
        }
    }

    /// Returns the distance from the spawn point to the middle of the body.
    pub(crate) fn to_body(self) -> Point {
        self.middle + Point::new(0.0, 0.0, self.rise)
    }
}

/// Returns how far the middle of a body is from its spawn point on average.
pub(crate) fn distance_to_body(profile: &Settings) -> f64 {
    Step::read(profile).to_body().length()
}
