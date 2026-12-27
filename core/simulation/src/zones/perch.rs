//! Targets that are away from the bodies that carry them, which is always above or below (docs/app.md).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::Traveler;
use crate::SIMULATION;
use geometry::space::Point;
use physics::PHYSICS;
use physics::obstacles::Near;

/// Where the target of a bot is, seen from its body, and what is around it there.
#[derive(Debug, Default)]
pub(super) struct Perch {
    /// How far its middle is above that of the body.
    pub raised: f64,
    /// The lowest and the highest place that its middle can have.
    levels: [f64; 2],
    /// The outlines that are near it.
    pub near: Near,
    /// Where its middle was when it looked for all that.
    looked: Option<Point>,
}

impl Perch {
    /// Begins with a target that is so far above its body.
    pub fn new(raised: f64) -> Self {
        Self {
            raised,
            ..Self::default()
        }
    }

    /// Returns the middle of the target of a body.
    pub fn middle(&self, body: Point) -> Point {
        body + Point::new(0.0, 0.0, self.raised)
    }

    /// Returns how far the target of a body can get down and up.
    pub fn room(&self, body: Point) -> [f64; 2] {
        let height = self.middle(body).z;
        [height - self.levels[0], self.levels[1] - height]
    }

    /// Looks for the floor, the ceiling and the walls around the target of a body, if it has moved far enough. It looks as far
    /// as it needs to.
    pub fn look(&mut self, traveler: &Traveler, body: Point, reach: f64) {
        let middle = self.middle(body);
        let is_new = self.looked.is_none_or(|place| {
            let way = middle - place;
            way.x.hypot(way.y) >= SIMULATION.zones.pace || way.z.abs() >= PHYSICS.walking.level
        });
        if !is_new {
            return;
        }
        self.looked = Some(middle);
        let half = traveler.half();
        let ends = [middle.z - half, middle.z + half];
        traveler.collect(middle, ends, reach, &mut self.near);
        self.levels = [-1.0, 1.0].map(|way| {
            let far = traveler.obstacles.way(middle, Point::new(0.0, 0.0, way));
            middle.z + way * (far.unwrap_or(SIMULATION.zones.endless) - half)
        });
    }
}

#[cfg(test)]
mod tests;
