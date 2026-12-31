//! Targets that are away from the bodies that carry them, which is always above or below (docs/app.md).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::Traveler;
use crate::SIMULATION;
use geometry::maths::Maths;
use geometry::space::Point;
use physics::PHYSICS;
use physics::obstacles::Near;

/// Where the target of a bot is, seen from its body, and what is around it there.
#[derive(Debug, Default)]
pub(super) struct Perch {
    /// How far its middle is above that of the body, along the body.
    pub raised: f64,
    /// The same as its life begins (`HeightFromGround` in `AB_M_BOT`).
    first: f64,
    /// How far it is ahead of the body. Only a target that flies up while its body leans gets there.
    ahead: f64,
    /// The lowest and the highest place that its middle can have.
    levels: [f64; 2],
    /// The place of the map over which it was then, and how far down and up it reached from its middle, unless one of its ends was in something.
    measured: Option<[[f64; 2]; 2]>,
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
            first: raised,
            ..Self::default()
        }
    }

    /// Puts the target back to where it is as its life begins.
    pub fn settle(&mut self) {
        (self.ahead, self.raised) = (0.0, self.first);
    }

    /// Returns the middle of the target of a body, with the directions ahead and up of one that leans.
    pub fn middle(&self, body: Point, axes: Option<[Point; 2]>) -> Point {
        match axes {
            Some([ahead, up]) => body + ahead * self.ahead + up * self.raised,
            None => body + Point::new(0.0, 0.0, self.raised),
        }
    }

    /// Returns how far the target of a body can get down and up.
    pub fn room(&self, body: Point, axes: Option<[Point; 2]>) -> [f64; 2] {
        let middle = self.middle(body, axes);
        let height = axes.map_or(middle.z, |[_, up]| middle.dot(up));
        [height - self.levels[0], self.levels[1] - height]
    }

    /// Moves the target straight up on the map. The game then keeps where it is seen from its body (`AB_M_BOT` 78277).
    pub fn lift(&mut self, way: f64, axes: Option<[Point; 2]>) {
        let [ahead, up] = axes.map_or([0.0, 1.0], |axes| axes.map(|axis| axis.z));
        self.ahead += way * ahead;
        self.raised += way * up;
    }

    /// Looks for the walls around the target of a body, if it has moved far enough. It looks as far
    /// as it needs to.
    pub fn look(
        &mut self,
        traveler: &Traveler,
        (body, axes): (Point, Option<[Point; 2]>),
        reach: f64,
    ) {
        let middle = self.middle(body, axes);
        let is_new = self.looked.is_none_or(|place| {
            let way = middle - place;
            way.x.hypotenuse(way.y) >= SIMULATION.zones.pace || way.z.abs() >= PHYSICS.walking.level
        });
        if !(is_new || traveler.obstacles.can_change()) {
            return;
        }
        self.looked = Some(middle);
        let half = traveler.half();
        let ends = [middle.z - half, middle.z + half];
        traveler.collect(middle, ends, reach, &mut self.near);
    }

    /// Looks for the floor and the ceiling around the target of a body along that, as its game does in each frame (`CheckWallDistance`, 76240 in `AB_M_BOT`).
    /// It looks from the lower and from the upper end of the target, which are so far from its middle, so nothing between these counts (`Get Wall Detection
    /// Vectors New` 2875 and 3424). Both stay the same as long as the target of an upright body is between them at the same place of the map, with no end in
    /// something.
    pub fn measure(
        &mut self,
        traveler: &Traveler,
        (body, axes): (Point, Option<[Point; 2]>),
        ends: [f64; 2],
    ) {
        let middle = self.middle(body, axes);
        let up = axes.map_or(Point::new(0.0, 0.0, 1.0), |[_, up]| up);
        let height = axes.map_or(middle.z, |[_, up]| middle.dot(up));
        let is_between = self.levels[0] < height && height < self.levels[1];
        let measured = Some([[middle.x, middle.y], ends]);
        let is_same = axes.is_none() && self.measured == measured && is_between;
        if is_same && !traveler.obstacles.can_change() {
            return;
        }
        self.measured = measured;
        for ((level, way), end) in self.levels.iter_mut().zip([-1.0, 1.0]).zip(ends) {
            let start = middle + up * (way * end);
            if traveler.obstacles.contains(start) {
                self.measured = None;
            }
            let far = traveler.obstacles.way(start, up * way);
            *level = height + way * far.unwrap_or(SIMULATION.zones.endless);
        }
    }
}

#[cfg(test)]
mod tests;
