//! Finds the ways out of the solids that an upright capsule reaches into (docs/porting-followup.md,
//! C-063).

use super::{Body, Obstacles};
use crate::PHYSICS;
use contracts::scenario::profiles::Range;
use geometry::space::Point;

/// An upright capsule.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Capsule {
    /// Its middle.
    pub middle: Point,
    /// Its radius.
    pub radius: f64,
    /// Half of its height with its round ends.
    pub half: f64,
}

impl Capsule {
    /// Returns how far the line between the middles of its round ends is outside of a side with this
    /// direction and distance from the origin. It is less than 0 inside.
    fn gap(&self, normal: Point, distance: f64) -> f64 {
        let straight = (self.half - self.radius).max(0.0);
        normal.dot(self.middle) - distance - straight * normal.z.abs()
    }
}

impl Body {
    /// Returns the part of a way after which a capsule meets the body, if it does and is not in it before. Each flat side and
    /// each side of the box around the body stops it, which is exact but for the edges, where it stops a little too early.
    fn stop(&self, capsule: &Capsule, way: Point) -> Option<f64> {
        let [x, y, z] = [
            Point::new(1.0, 0.0, 0.0),
            Point::new(0.0, 1.0, 0.0),
            Point::new(0.0, 0.0, 1.0),
        ];
        let highest = [(x, self.high.x), (y, self.high.y), (z, self.high.z)];
        let lowest = [(x, self.low.x), (y, self.low.y), (z, self.low.z)];
        let lowest = lowest.map(|(normal, distance)| (normal * -1.0, -distance));
        let sides = self.sides.iter().copied().chain(highest).chain(lowest);
        let mut parts = Range::new(f64::NEG_INFINITY, f64::INFINITY);
        for (normal, distance) in sides {
            let left = capsule.radius - capsule.gap(normal, distance);
            let speed = normal.dot(way);
            if speed.abs() < PHYSICS.obstacles.rounding {
                if left <= 0.0 {
                    return None;
                }
            } else if speed > 0.0 {
                parts.max = parts.max.min(left / speed);
            } else {
                parts.min = parts.min.max(left / speed);
            }
        }
        let is_hit = (0.0..=1.0).contains(&parts.min) && parts.min <= parts.max;
        is_hit.then_some(parts.min)
    }

    /// Returns the shortest way that moves a capsule out of the body, if it reaches into it. Its
    /// distance comes from the sides at right angles that it is farthest outside of, which is exact
    /// for an upright box and never too long.
    fn way_out(&self, capsule: &Capsule) -> Option<Point> {
        let gaps = self.sides.iter();
        let gaps = gaps.map(|(normal, distance)| (*normal, capsule.gap(*normal, *distance)));
        let mut gaps = Vec::from_iter(gaps);
        gaps.sort_by(|(_, one), (_, other)| other.total_cmp(one));
        let mut chosen: Vec<(Point, f64)> = Vec::new();
        for (normal, gap) in &gaps {
            let mut others = chosen.iter();
            if others
                .all(|(other, _)| other.dot(*normal).abs() < PHYSICS.obstacles_capsules.right_angle)
            {
                chosen.push((*normal, gap.max(0.0)));
            }
        }
        let outside = chosen.iter().map(|(_, gap)| gap * gap).sum::<f64>().sqrt();
        let (normal, gap) = gaps.first()?;
        (capsule.radius - outside > PHYSICS.obstacles_capsules.allowed)
            .then(|| *normal * (capsule.radius - gap))
    }
}

impl Obstacles {
    /// Returns the part of a way that a capsule can move until it meets something. What it is already in does not count.
    pub fn free_part(&self, capsule: &Capsule, way: Point) -> f64 {
        let stops = self
            .bodies
            .iter()
            .filter_map(|body| body.stop(capsule, way));
        stops.fold(1.0, f64::min)
    }

    /// Returns the shortest way out of each body that a capsule reaches into.
    pub fn ways_out(&self, capsule: &Capsule) -> Vec<Point> {
        let bodies = self.bodies.iter();
        bodies.filter_map(|body| body.way_out(capsule)).collect()
    }
}

#[cfg(test)]
mod tests;
