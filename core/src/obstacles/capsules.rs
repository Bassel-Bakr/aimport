//! Finds the ways out of the solids that an upright capsule reaches into (docs/porting-followup.md,
//! C-063).

use super::{Body, Obstacles};
use crate::model::space::Point;

/// How far in centimetres a capsule may reach into something without touching it.
const ALLOWED: f64 = 1.0;

/// Highest cosine of the angle between two directions that count as at right angles.
const RIGHT_ANGLE: f64 = 1e-6;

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
            if others.all(|(other, _)| other.dot(*normal).abs() < RIGHT_ANGLE) {
                chosen.push((*normal, gap.max(0.0)));
            }
        }
        let outside = chosen.iter().map(|(_, gap)| gap * gap).sum::<f64>().sqrt();
        let (normal, gap) = gaps.first()?;
        (capsule.radius - outside > ALLOWED).then(|| *normal * (capsule.radius - gap))
    }
}

impl Obstacles {
    /// Returns the shortest way out of each body that a capsule reaches into.
    pub fn ways_out(&self, capsule: &Capsule) -> Vec<Point> {
        let bodies = self.bodies.iter();
        bodies.filter_map(|body| body.way_out(capsule)).collect()
    }
}

/// Tests for the ways out of solids.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::solid::{Shape, Solid, Surface};
    use crate::model::space::Rotation;

    /// A capsule touches a box only where its round body reaches it, and moves out over the nearest
    /// side.
    #[test]
    fn capsules_move_out_of_boxes() {
        let solid = Solid {
            shape: Shape::Box,
            position: Point::default(),
            rotation: Rotation::default(),
            size: Point::new(200.0, 200.0, 200.0),
            surface: Surface::Wall,
        };
        let obstacles = Obstacles::new([&solid]);
        for (middle, expected) in [
            ([120.0, 0.0, 0.0], Some([10.0, 0.0, 0.0])),
            ([129.5, 0.0, 0.0], None),
            ([125.0, 125.0, 0.0], None),
            ([120.0, 120.0, 0.0], Some([10.0, 0.0, 0.0])),
            ([0.0, 0.0, 150.0], Some([0.0, 0.0, 10.0])),
            ([0.0, 0.0, 160.0], None),
        ] {
            let capsule = Capsule {
                middle: Point::from(middle),
                radius: 30.0,
                half: 60.0,
            };
            let found = obstacles.ways_out(&capsule);
            let expected = Vec::from_iter(expected.map(Point::from));
            assert_eq!(found.len(), expected.len(), "{middle:?}: {found:?}");
            let lengths = [&found, &expected].map(|ways| ways.first().map(|way| way.length()));
            let [found, expected] = lengths.map(Option::unwrap_or_default);
            assert!((found - expected).abs() < 1e-9, "{middle:?}");
        }
    }
}
