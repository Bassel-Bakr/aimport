//! What is in the way of characters and shots in a map.

mod capsules;

pub use capsules::Capsule;

use crate::model::map::{Map, TOUCH};
use crate::model::profiles::Range;
use crate::model::solid::{Shape, Solid};
use crate::model::space::{Point, bounds, hull};

/// Number that only differs from 0 because numbers are rounded.
const ROUNDING: f64 = 1e-6;

/// An outline of something solid at some height: the direction out of each of its sides, and how far it
/// reaches there from the origin.
pub type Outline = Vec<([f64; 2], f64)>;

/// Slopes that a character can walk up. They are no walls for it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Walkable {
    /// Least part of the direction out of a slope that leads up.
    pub least: f64,
    /// The height at which slopes begin to stop it.
    pub height: f64,
}

/// Some solids, ready to be searched.
#[derive(Debug, Clone, Default)]
pub struct Obstacles {
    /// The convex bodies that it consists of.
    bodies: Vec<Body>,
}

/// Turns to all sides of a body in which its nearest point to another one is found.
const PROJECTIONS: usize = 40;

/// Steepness of a side below which it counts as a floor or a ceiling, which no outline has.
const FLAT: f64 = 0.01;

/// A convex body.
#[derive(Debug, Clone)]
struct Body {
    /// Lowest distance along each axis.
    low: Point,
    /// Highest distance along each axis.
    high: Point,
    /// Direction of each side, and its distance from the origin.
    sides: Vec<(Point, f64)>,
}

impl Body {
    /// Tells whether it is closer to a point than a distance.
    fn is_within(&self, point: Point, distance: f64) -> bool {
        let gap = |at: f64, low: f64, high: f64| (low - at).max(at - high).max(0.0);
        let to_box = Point::new(
            gap(point.x, self.low.x, self.high.x),
            gap(point.y, self.low.y, self.high.y),
            gap(point.z, self.low.z, self.high.z),
        );
        let mut sides = self.sides.iter();
        to_box.length() < distance
            && sides.all(|(normal, side)| normal.dot(point) - side < distance)
            && (self.nearest(point) - point).length() < distance
    }

    /// Returns its point that is nearest to another one, by turns to all of its sides (Dykstra's projection).
    fn nearest(&self, point: Point) -> Point {
        let mut found = point;
        let mut left_over = vec![0.0_f64; self.sides.len()];
        for _ in 0..PROJECTIONS {
            for ((normal, side), left) in self.sides.iter().zip(&mut left_over) {
                let beyond = normal.dot(found) + *left - side;
                found = found + *normal * (*left - beyond.max(0.0));
                *left = beyond.max(0.0);
            }
        }
        found
    }

    /// Builds the smallest body around some points.
    fn new(corners: &[Point]) -> Self {
        let (low, high) = bounds(corners);
        let sides = hull(corners).into_iter();
        Self {
            low,
            high,
            sides: sides.map(|side| (side.normal, side.distance)).collect(),
        }
    }

    /// Builds the body of a box.
    fn cuboid(solid: &Solid) -> Self {
        let axes = solid.rotation.axes();
        let half = (solid.size * 0.5).axes().map(f64::abs);
        let sides = axes.into_iter().zip(half).flat_map(|(axis, half)| {
            let middle = axis.dot(solid.position);
            [(axis, half + middle), (axis * -1.0, half - middle)]
        });
        let edges = axes.into_iter().zip(half);
        let reach = edges.fold(Point::default(), |sum, (axis, half)| {
            sum + Point::from(axis.axes().map(f64::abs)) * half
        });
        Self {
            low: solid.position - reach,
            high: solid.position + reach,
            sides: sides.collect(),
        }
    }

    /// Builds the bodies of a solid.
    fn all(solid: &Solid) -> Vec<Self> {
        if solid.shape == Shape::Box {
            return vec![Self::cuboid(solid)];
        }
        let bodies = solid.bodies().into_iter();
        bodies.map(|corners| Self::new(&corners)).collect()
    }

    /// Returns the heights between which the body is above a point.
    fn column(&self, x: f64, y: f64) -> Option<Range> {
        let is_near =
            (self.low.x..=self.high.x).contains(&x) && (self.low.y..=self.high.y).contains(&y);
        if !is_near {
            return None;
        }
        let mut heights = Range::new(self.low.z, self.high.z);
        for (normal, distance) in &self.sides {
            let left = distance - normal.x * x - normal.y * y;
            if normal.z.abs() < ROUNDING {
                if left < -ROUNDING {
                    return None;
                }
            } else if normal.z > 0.0 {
                heights.max = heights.max.min(left / normal.z);
            } else {
                heights.min = heights.min.max(left / normal.z);
            }
        }
        (heights.min <= heights.max).then_some(heights)
    }

    /// Tells whether a point is in the box around the body, or nearly.
    fn is_near(&self, point: Point) -> bool {
        let [low, high] = [point - self.low, self.high - point].map(Point::axes);
        low.iter().chain(&high).all(|distance| *distance >= -TOUCH)
    }

    /// Tells whether a point is in the body.
    fn contains(&self, point: Point) -> bool {
        let mut sides = self.sides.iter();
        self.is_near(point) && sides.all(|(normal, distance)| normal.dot(point) <= *distance)
    }

    /// Returns how far a point is at least from anything that counts as near the body, in a direction
    /// that is given by the inverse of each of its parts. It is not a number if the way misses that.
    fn way_to_box(&self, from: Point, inverse: Point) -> f64 {
        let margin = Point::new(TOUCH, TOUCH, TOUCH) * 2.0;
        let low = (self.low - margin - from).scaled(inverse).axes();
        let high = (self.high + margin - from).scaled(inverse).axes();
        let ends = low.into_iter().zip(high);
        let (start, end) = ends.fold((0.0_f64, f64::INFINITY), |(start, end), (low, high)| {
            (start.max(low.min(high)), end.min(low.max(high)))
        });
        if start <= end { start } else { f64::NAN }
    }

    /// Returns how far a point is from the body in a direction, and the direction out of the side that it meets,
    /// unless it is inside.
    fn meet(&self, from: Point, direction: Point) -> Option<(f64, Point)> {
        let mut way = Range::new(f64::NEG_INFINITY, f64::INFINITY);
        let mut out = Point::default();
        for (normal, distance) in &self.sides {
            let left = distance - normal.dot(from);
            let speed = normal.dot(direction);
            if speed.abs() < ROUNDING {
                if left < 0.0 {
                    return None;
                }
            } else if speed > 0.0 {
                way.max = way.max.min(left / speed);
            } else if left / speed > way.min {
                (way.min, out) = (left / speed, *normal);
            }
        }
        let is_hit = way.min > 0.0 && way.min <= way.max + ROUNDING;
        (is_hit && self.is_near(from + direction * way.min)).then_some((way.min, out))
    }

    /// Returns its outline at a height, or at the nearest one that it has. Slopes that somebody can walk up have
    /// their own height.
    fn outline(&self, height: f64, walkable: Option<Walkable>) -> Outline {
        let level = height.clamp(self.low.z, self.high.z);
        let sides = self.sides.iter().filter_map(|(normal, distance)| {
            let own = walkable.filter(|slopes| normal.z >= slopes.least);
            let height = own.map_or(level, |slopes| slopes.height);
            let length = normal.x.hypot(normal.y);
            let direction = [normal.x / length, normal.y / length];
            (length > FLAT).then(|| (direction, (distance - normal.z * height) / length))
        });
        sides.collect()
    }

    /// Tells whether one flat side has all points in front of it.
    fn is_behind(&self, points: &[Point]) -> bool {
        self.sides.iter().any(|(normal, distance)| {
            let mut points = points.iter();
            points.all(|point| normal.dot(*point) >= distance - TOUCH)
        })
    }
}

impl Obstacles {
    /// Returns everything in a map that stops characters.
    pub fn of(map: &Map) -> Self {
        let solids = map.solids.iter();
        Self::new(solids.filter(|solid| solid.surface.stops_characters()))
    }

    /// Returns everything in a map that nobody can see or shoot through.
    pub fn screens(map: &Map) -> Self {
        let solids = map.solids.iter();
        Self::new(solids.filter(|solid| solid.surface.stops_shots()))
    }

    /// Collects some solids.
    pub fn new<'a>(solids: impl IntoIterator<Item = &'a Solid>) -> Self {
        Self {
            bodies: solids.into_iter().flat_map(Body::all).collect(),
        }
    }

    /// Returns how far a point can move in a direction of length 1 until it gets into something.
    /// What it is already in does not count.
    pub fn way(&self, from: Point, direction: Point) -> Option<f64> {
        self.meet(from, direction).map(|(way, _)| way)
    }

    /// Returns the same, and the direction out of the side that the point meets.
    pub fn meet(&self, from: Point, direction: Point) -> Option<(f64, Point)> {
        let inverse = Point::from(direction.axes().map(f64::recip));
        self.bodies.iter().fold(None, |nearest, body| {
            let most = nearest.map_or(f64::INFINITY, |(way, _)| way);
            let is_open = body.way_to_box(from, inverse) <= most;
            let found = is_open.then(|| body.meet(from, direction)).flatten();
            found.filter(|(way, _)| *way < most).or(nearest)
        })
    }

    /// Returns the outlines of everything between two heights, each at some height or the nearest one that
    /// it has.
    pub fn outlines(&self, ends: [f64; 2], height: f64) -> Vec<Outline> {
        self.outlines_for(ends, height, None)
    }

    /// Returns the same for somebody who can walk up some slopes.
    pub fn outlines_for(
        &self,
        [low, high]: [f64; 2],
        height: f64,
        walkable: Option<Walkable>,
    ) -> Vec<Outline> {
        let bodies = self.bodies.iter();
        let near = bodies.filter(|body| body.low.z < high && body.high.z > low);
        near.map(|body| body.outline(height, walkable)).collect()
    }

    /// Tells whether the upper side of something is steeper than one angle in degrees, but not than another.
    pub fn has_slope(&self, [low, high]: [f64; 2]) -> bool {
        let heights = [high, low].map(|angle| angle.to_radians().cos());
        let mut sides = self.bodies.iter().flat_map(|body| &body.sides);
        sides.any(|(normal, _)| (heights[0]..heights[1]).contains(&normal.z))
    }

    /// Tells whether something is around a point.
    pub fn contains(&self, point: Point) -> bool {
        self.bodies.iter().any(|body| body.contains(point))
    }

    /// Tells whether a ball around a point touches anything.
    pub fn touch(&self, middle: Point, radius: f64) -> bool {
        self.bodies
            .iter()
            .any(|body| body.is_within(middle, radius))
    }

    /// Tells whether everything has a flat side with all points in front of it, so that nobody who
    /// only gets to these points and between them touches anything.
    pub fn is_behind(&self, points: &[Point]) -> bool {
        self.bodies.iter().all(|body| body.is_behind(points))
    }

    /// Returns the heights at which something is above or below a point, with
    /// the lowest first. Touching bodies count as one.
    pub fn column(&self, x: f64, y: f64) -> Vec<Range> {
        let bodies = self.bodies.iter();
        let mut found: Vec<_> = bodies.filter_map(|body| body.column(x, y)).collect();
        found.sort_by(|a, b| a.min.total_cmp(&b.min));
        let mut merged: Vec<Range> = Vec::new();
        for next in found {
            match merged.last_mut() {
                Some(last) if next.min <= last.max + TOUCH => last.max = last.max.max(next.max),
                _ => merged.push(next),
            }
        }
        merged
    }
}

/// Tests for obstacles.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::solid::Surface;
    use crate::model::space::Rotation;

    /// A ball touches a box at its sides as soon as it is close enough, and at a corner only if that is close enough.
    #[test]
    fn balls_touch_corners_late() {
        let solid = Solid {
            shape: Shape::Box,
            position: Point::default(),
            rotation: Rotation::default(),
            size: Point::new(20.0, 20.0, 20.0),
            surface: Surface::Wall,
        };
        let walls = Obstacles::new([&solid]);
        let touches = |x, y| walls.touch(Point::new(x, y, 0.0), 10.0);
        assert!(touches(19.0, 0.0) && touches(0.0, 0.0) && !touches(21.0, 0.0));
        assert!(touches(16.5, 16.5) && !touches(17.5, 17.5));
    }

    /// Builds a map with one solid that is 200 long, 100 wide and 40 high.
    fn map(shape: Shape, rotation: Rotation) -> Map {
        Map {
            solids: vec![Solid {
                shape,
                position: Point::new(1000.0, 0.0, 20.0),
                rotation,
                size: Point::new(200.0, 100.0, 40.0),
                surface: Surface::Wall,
            }],
            ..Map::default()
        }
    }

    /// Asserts that the solids of a map are at these heights above a point.
    #[track_caller]
    fn assert_column(map: &Map, [x, y]: [f64; 2], expected: &[[f64; 2]]) {
        let found = Obstacles::of(&map).column(x, y);
        let is_near = |(found, expected): (&Range, &[f64; 2])| {
            (found.min - expected[0]).abs() < 0.5 && (found.max - expected[1]).abs() < 0.5
        };
        assert_eq!(found.len(), expected.len(), "{found:?} {expected:?}");
        assert!(
            found.iter().zip(expected).all(is_near),
            "{found:?} {expected:?}"
        );
    }

    /// A box is where its size and turn say.
    #[test]
    fn boxes_are_placed() {
        let straight = map(Shape::Box, Rotation::default());
        assert_column(&straight, [1090.0, 40.0], &[[0.0, 40.0]]);
        assert_column(&straight, [1040.0, 90.0], &[]);
        let turned = map(Shape::Box, Rotation::from_degrees(0.0, 0.0, 90.0));
        assert_column(&turned, [1090.0, 40.0], &[]);
        assert_column(&turned, [1040.0, 90.0], &[[0.0, 40.0]]);
    }

    /// Each round shape fills the right part of its box.
    #[test]
    fn round_shapes_are_filled() {
        let none = Rotation::default();
        let full = [[0.0, 40.0]];
        for (shape, points, expected) in [
            (Shape::Cylinder, [1000.0, 0.0], &full[..]),
            (Shape::Cylinder, [1090.0, 45.0], &[]),
            (Shape::Tube(0.5), [1000.0, 0.0], &[]),
            (Shape::Tube(0.5), [1075.0, 0.0], &full),
            (Shape::Tube(0.5), [1000.0, -37.0], &full),
            (Shape::Cone, [1000.0, 0.0], &full),
            (Shape::Cone, [1050.0, 0.0], &[[0.0, 20.0]]),
            (Shape::Ball, [1000.0, 0.0], &full),
            (Shape::Ball, [1090.0, 45.0], &[]),
            (Shape::Quarter, [910.0, -45.0], &full),
            (Shape::Quarter, [1090.0, 45.0], &[]),
            (Shape::Quarter, [1090.0, -45.0], &full),
            (Shape::Cove, [910.0, -45.0], &full),
            (Shape::Cove, [1000.0, 0.0], &[]),
            (Shape::Cove, [1090.0, 45.0], &[]),
            (Shape::Cove, [902.0, 30.0], &full),
        ] {
            assert_column(&map(shape, none), points, expected);
        }
    }

    /// A ramp is high at its back, and solids that stop only shots are no
    /// obstacles.
    #[test]
    fn convex_shapes_have_slopes() {
        let outline = [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5)];
        let corners = outline
            .into_iter()
            .flat_map(|(x, z)| [-0.5, 0.5].map(|y| Point::new(x, y, z)));
        let mut ramp = map(Shape::Convex(corners.collect()), Rotation::default());
        assert_column(&ramp, [925.0, 10.0], &[[0.0, 35.0]]);
        assert_column(&ramp, [1075.0, 10.0], &[[0.0, 5.0]]);
        ramp.solids[0].surface = Surface::ShotClip;
        assert_column(&ramp, [925.0, 10.0], &[]);
    }

    /// A straight way ends at the nearest solid that the point is not in, and only points around
    /// which something is are in it.
    #[test]
    fn ways_end_at_solids() {
        let mut two = map(Shape::Box, Rotation::from_degrees(0.0, 0.0, 90.0));
        let mut far = two.solids[0].clone();
        far.position.x = 2000.0;
        two.solids.push(far);
        let obstacles = Obstacles::of(&two);
        let way = |x, y, forward| {
            let found = obstacles.way(Point::new(x, y, 20.0), Point::new(forward, 0.0, 0.0));
            found.map(f64::round)
        };
        assert_eq!(way(0.0, 0.0, 1.0), Some(950.0));
        assert_eq!(way(0.0, 110.0, 1.0), None);
        assert_eq!(way(1000.0, 0.0, 1.0), Some(950.0));
        assert_eq!(way(1500.0, 0.0, -1.0), Some(450.0));
        assert_eq!(way(0.0, 0.0, -1.0), None);
        assert!(obstacles.contains(Point::new(2040.0, 90.0, 30.0)));
        assert!(!obstacles.contains(Point::new(2060.0, 90.0, 30.0)));
    }

    /// Something is behind some points if they are all on the outer side of one of its sides, which
    /// may touch it.
    #[test]
    fn solids_are_behind_points() {
        let obstacles = Obstacles::of(&map(Shape::Box, Rotation::default()));
        let [before, above, beyond] =
            [[0.0, 20.0], [1000.0, 40.0], [2000.0, 20.0]].map(|[x, z]| Point::new(x, 0.0, z));
        assert!(obstacles.is_behind(&[before]));
        assert!(obstacles.is_behind(&[above, Point::new(0.0, 0.0, 41.0)]));
        assert!(!obstacles.is_behind(&[before, above]));
        assert!(!obstacles.is_behind(&[before, beyond]));
        assert!(!obstacles.is_behind(&[Point::new(1000.0, 0.0, 20.0)]));
    }

    /// Solids that touch count as one, and others are in their order.
    #[test]
    fn columns_are_merged() {
        let mut tower = map(Shape::Box, Rotation::default());
        for height in [200.0, 60.0] {
            let mut next = tower.solids[0].clone();
            next.position.z = height;
            tower.solids.push(next);
        }
        assert_column(&tower, [1000.0, 0.0], &[[0.0, 80.0], [180.0, 220.0]]);
    }
}
