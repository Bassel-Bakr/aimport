//! Finds the floor that carries the round lower end of a capsule (docs/app.md).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::{Body, Capsule, Obstacles};
use crate::PHYSICS;
use contracts::SCENARIO;
use contracts::scenario::profiles::Range;
use geometry::space::Point;

/// What somebody can stand on beside the floor right below.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Footing {
    /// How much higher than its lower end a floor may be.
    pub step: f64,
    /// Least part up of the direction out of a floor.
    pub least: f64,
}

/// The upper side of a solid at a place.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Top {
    /// Its height, which falls steeply with the distance from the solid outside of it.
    height: f64,
    /// The part up of the direction out of it.
    up: f64,
}

/// Returns where in a range a function with a single peak is highest, and its value there.
fn highest(range: Range, value: impl Fn(f64) -> f64) -> (f64, f64) {
    let golden = PHYSICS.obstacles_floors.golden;
    let (mut low, mut high) = (range.min, range.max);
    let place = |from: f64, to: f64| to - (to - from) * golden;
    let mut ways = [place(low, high), place(high, low)];
    let mut values = ways.map(&value);
    for _ in 0..PHYSICS.obstacles_floors.searches {
        if values[0] >= values[1] {
            high = ways[1];
            ways = [place(low, high), ways[0]];
            values = [value(ways[0]), values[0]];
        } else {
            low = ways[0];
            ways = [ways[1], place(high, low)];
            values = [values[1], value(ways[1])];
        }
    }
    let best = usize::from(values[1] > values[0]);
    (ways[best], values[best])
}

impl Body {
    /// Returns its upper side at a place.
    fn top(&self, x: f64, y: f64) -> Top {
        let rounding = PHYSICS.obstacles.rounding;
        let (mut top, mut bottom, mut outside) = (f64::INFINITY, f64::NEG_INFINITY, 0.0_f64);
        for (normal, distance) in &self.sides {
            let left = distance - normal.x * x - normal.y * y;
            if normal.z.abs() < rounding {
                outside = outside.max(-left);
            } else if normal.z > 0.0 {
                top = top.min(left / normal.z);
            } else {
                bottom = bottom.max(left / normal.z);
            }
        }
        let outside = outside.max(bottom - top);
        Top {
            height: top - outside * PHYSICS.obstacles_floors.outside,
            up: self.up(x, y, top),
        }
    }

    /// Returns the part up of the direction out of its upper side at a place with this height. On an edge, the flattest side
    /// counts.
    fn up(&self, x: f64, y: f64, top: f64) -> f64 {
        let level = top + SCENARIO.map.touch;
        let sides = self.sides.iter();
        let here = sides.filter(|(normal, distance)| {
            normal.z > 0.0 && distance - normal.x * x - normal.y * y <= level * normal.z
        });
        here.fold(0.0, |up, (normal, _)| up.max(normal.z))
    }

    /// Tells whether it is below a capsule or beside it, but not farther away than its radius.
    fn is_beside(&self, capsule: &Capsule) -> bool {
        let Capsule { middle, radius, .. } = *capsule;
        let is_near = |at: f64, low: f64, high: f64| at + radius > low && at - radius < high;
        is_near(middle.x, self.low.x, self.high.x) && is_near(middle.y, self.low.y, self.high.y)
    }

    /// Returns between which heights the lower end of a capsule is that rests on it, and the side that decides about the highest
    /// one. It never rests on it if one of the sides is too far away.
    fn reach(&self, capsule: &Capsule) -> Option<(Range, Point)> {
        let Capsule { middle, radius, .. } = *capsule;
        let (mut ends, mut out) = (Range::new(f64::INFINITY, f64::INFINITY), Point::default());
        for (normal, distance) in &self.sides {
            let left = distance - normal.x * middle.x - normal.y * middle.y;
            if normal.z < PHYSICS.obstacles.rounding {
                if normal.z > -PHYSICS.obstacles.rounding && left < -radius {
                    return None;
                }
                continue;
            }
            let height = left / normal.z;
            let high = height + radius / normal.z - radius;
            let low = height - radius * normal.x.hypot(normal.y) / normal.z - radius;
            ends.min = ends.min.min(low);
            if high < ends.max {
                (ends.max, out) = (high, *normal);
            }
        }
        Some((ends, out))
    }

    /// Returns how high the lower end of a capsule is that rests on it, if that is between two heights and it is flat enough there.
    /// The capsule touches the side that is in its way first, or else an edge.
    fn rest(&self, capsule: &Capsule, least: f64, wanted: Range) -> Option<f64> {
        let (ends, out) = self.reach(capsule)?;
        if ends.max <= wanted.min || ends.min > wanted.max {
            return None;
        }
        let touched = capsule.middle - out * capsule.radius;
        let round = capsule.radius * out.z;
        let is_side = self.top(touched.x, touched.y).height + round - capsule.radius
            >= ends.max - PHYSICS.obstacles.rounding;
        if is_side {
            return (out.z >= least).then_some(ends.max);
        }
        self.edge(capsule, least)
    }

    /// Returns how high the lower end of a capsule is that rests on an edge of it, if it is flat enough there.
    fn edge(&self, capsule: &Capsule, least: f64) -> Option<f64> {
        let Capsule { middle, radius, .. } = *capsule;
        let around = |at: f64, reach: f64| Range::new(at - reach, at + reach);
        let along = |x: f64| {
            let reach = (radius.powi(2) - (x - middle.x).powi(2)).max(0.0).sqrt();
            highest(around(middle.y, reach), |y| {
                let round = (reach.powi(2) - (y - middle.y).powi(2)).max(0.0).sqrt();
                self.top(x, y).height + round
            })
        };
        let (x, height) = highest(around(middle.x, radius), |x| along(x).1);
        let is_flat = self.top(x, along(x).0).up >= least;
        is_flat.then_some(height - radius)
    }
}

impl Obstacles {
    /// Returns how far below the middle of a capsule the floor is that carries it, and the direction out of it. The floor right
    /// below always counts.
    pub fn floor(&self, capsule: &Capsule, footing: Footing) -> Option<(f64, Point)> {
        let up = Point::new(0.0, 0.0, 1.0);
        let below = self.meet(capsule.middle, up * -1.0);
        let start = below.map_or(f64::NEG_INFINITY, |(way, _)| capsule.middle.z - way);
        let most = capsule.middle.z - capsule.half + footing.step;
        let bodies = self.bodies.iter();
        let near = bodies
            .filter(|body| body.high.z > start && body.low.z < most && body.is_beside(capsule));
        let highest = near.fold(start, |highest, body| {
            let wanted = Range::new(highest + PHYSICS.obstacles.rounding, most);
            let is_higher = body.high.z > wanted.min;
            let rest = is_higher.then(|| body.rest(capsule, footing.least, wanted));
            let rest = rest.flatten().filter(|rest| *rest <= most);
            rest.map_or(highest, |rest| rest.max(highest))
        });
        if highest > start {
            return Some((capsule.middle.z - highest, up));
        }
        below
    }
}

#[cfg(test)]
mod tests;
