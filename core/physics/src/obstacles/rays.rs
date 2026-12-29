//! Lines against full bodies, such as blocks and the shapes of a character, by the rules of the library of shapes of KovaaKs (docs/porting-followup.md, C-114): against a ball
//! (0x18002efb0 and 0x1800c3e30 in its `PhysX3Common_x64.dll`), something with round ends (0x18002f150 and 0x1800c35b0), a box (0x18002e980 and
//! 0x1800c2e30) and a convex body (0x18002f7d0). They give the exact place, and need no steps towards it.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use crate::PHYSICS;
use geometry::space::Point;

/// A line that begins at a place and goes some way in a direction of the length 1.
#[derive(Debug, Clone, Copy)]
pub struct Ray {
    /// Where it begins.
    pub from: Point,
    /// Where it leads.
    pub direction: Point,
    /// How long it is.
    pub length: f64,
}

/// What a line meets: how far away that is, and the direction out of it. If the line begins in it, that is nothing and leads back.
pub type Met = Option<(f64, Point)>;

impl Ray {
    /// Returns the line along a way.
    pub fn new(from: Point, way: Point) -> Self {
        Self {
            from,
            direction: way.unit(),
            length: way.length(),
        }
    }

    /// Returns what a line tells that begins in something.
    pub fn inside(&self) -> Met {
        Some((0.0, self.direction * -1.0))
    }

    /// Returns where it is after some way.
    fn after(&self, far: f64) -> Point {
        self.from + self.direction * far
    }

    /// Returns where it meets a ball.
    pub fn ball(&self, middle: Point, radius: f64) -> Met {
        let away = middle - self.from;
        if away.dot(away) <= radius * radius {
            return self.inside();
        }
        let along = away.dot(self.direction);
        let left = radius * radius - (away.dot(away) - along * along);
        if along <= 0.0 || left < 0.0 {
            return None;
        }
        let far = along - left.sqrt();
        (far <= self.length).then(|| (far, (self.after(far) - middle).unit()))
    }

    /// Returns where it meets something with round ends, by the middles of these.
    pub fn round(&self, [low, high]: [Point; 2], radius: f64) -> Met {
        let length = (high - low).length();
        if length <= 0.0 {
            return self.ball(low, radius);
        }
        let (start, up) = (low, (high - low) * length.recip());
        let nearest = |place: Point| start + up * (place - start).dot(up).clamp(0.0, length);
        if (self.from - nearest(self.from)).length() <= radius {
            return self.inside();
        }
        let ends = [low, high].map(|end| self.ball(end, radius).map(|(far, _)| far));
        let [low, high] = ends;
        let tube = self
            .tube([start, up], radius)
            .filter(|far| (0.0..=length).contains(&(self.after(*far) - start).dot(up)));
        let far = low
            .into_iter()
            .chain(high)
            .chain(tube)
            .fold(f64::INFINITY, f64::min);
        (far <= self.length).then(|| (far, (self.after(far) - nearest(self.after(far))).unit()))
    }

    /// Returns how far away it meets a tube without ends around an axis, which has a place and a direction.
    fn tube(&self, [place, up]: [Point; 2], radius: f64) -> Option<f64> {
        let level = |way: Point| way - up * way.dot(up);
        let (away, aside) = (level(self.from - place), level(self.direction));
        let square = aside.dot(aside);
        let along = away.dot(aside);
        let left = along * along - square * (away.dot(away) - radius * radius);
        if square <= 0.0 || left < 0.0 {
            return None;
        }
        let far = (-along - left.sqrt()) / square;
        (far >= 0.0).then_some(far)
    }

    /// Returns where it meets a box. It comes in through the side that it reaches last, and has to be between all others there, or hardly beside
    /// them.
    pub fn block(&self, corners: &[Point; 8]) -> Met {
        let middle = (corners[0] + corners[7]) * 0.5;
        let sides = [1, 2, 4].map(|corner| (corners[corner] - corners[0]) * 0.5);
        let halves = sides.map(Point::length);
        let axes = [0, 1, 2].map(|axis| sides[axis] * halves[axis].max(f64::MIN_POSITIVE).recip());
        let from = axes.map(|axis| axis.dot(self.from - middle));
        if (0..3).all(|axis| from[axis].abs() <= halves[axis]) {
            return self.inside();
        }
        let speeds = axes.map(|axis| axis.dot(self.direction));
        let reach = |axis: usize| {
            let is_beside = from[axis].abs() > halves[axis] && speeds[axis] != 0.0;
            if is_beside {
                (halves[axis].copysign(from[axis]) - from[axis]) / speeds[axis]
            } else {
                -1.0
            }
        };
        let ways = [reach(0), reach(1), reach(2)];
        let first = usize::from(ways[0] < ways[1]);
        let last = if ways[2] > ways[first] { 2 } else { first };
        let far = ways[last];
        let near = PHYSICS.obstacles_rays.near;
        let is_between = |axis: usize| {
            axis == last || (from[axis] + speeds[axis] * far).abs() <= halves[axis] + near
        };
        let is_met = (0.0..=self.length).contains(&far) && (0..3).all(is_between);
        is_met.then(|| (far, axes[last] * 1.0_f64.copysign(from[last])))
    }

    /// Returns how far away it meets a convex body, and the number of the side there, or nothing for that if it begins in the body. It has the
    /// directions out of all sides, how far away these are, and how many times as fast the line gets towards each in the mesh of the body before anything
    /// stretches that. It is as long as the way that it takes there. A side that it goes along in the mesh only counts if it begins outside of that.
    pub fn convex(
        &self,
        sides: impl Iterator<Item = (Point, f64, f64)>,
    ) -> Option<(f64, Option<usize>)> {
        let numbers = &PHYSICS.obstacles_rays;
        let (mut enters, mut leaves) = ((f64::NEG_INFINITY, None), f64::INFINITY);
        let mut is_inside = true;
        for (index, (out, distance, share)) in sides.enumerate() {
            let (away, speed) = (out.dot(self.from) - distance, out.dot(self.direction));
            is_inside &= away <= 0.0;
            let (far, pace) = (-away / speed, speed * share);
            if pace > numbers.along {
                leaves = leaves.min(far);
            } else if pace >= -numbers.along {
                if away > 0.0 {
                    return None;
                }
            } else if far > enters.0 {
                enters = (far, Some(index));
            }
        }
        if is_inside {
            return Some((0.0, None));
        }
        let far = enters.0;
        (far < leaves && far > 0.0 && far < self.length - numbers.near).then_some(enters)
    }
}
