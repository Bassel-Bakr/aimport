//! Points, turns and convex bodies in the space of a map.

use crate::GEOMETRY;
use crate::maths::Maths;
use std::ops::{Add, Mul, Sub};
use std::sync::Arc;

/// A point, or a step from one to another.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Point {
    /// Distance forward.
    pub x: f64,
    /// Distance to the right.
    pub y: f64,
    /// Distance up.
    pub z: f64,
}

impl Point {
    /// Builds a point.
    #[inline]
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    /// Returns the distances forward, to the right and up.
    #[inline]
    pub fn axes(self) -> [f64; 3] {
        [self.x, self.y, self.z]
    }

    /// Multiplies each distance by that of another point.
    #[inline]
    pub fn scaled(self, by: Self) -> Self {
        Self::new(self.x * by.x, self.y * by.y, self.z * by.z)
    }

    /// Returns the dot product.
    #[inline]
    pub fn dot(self, other: Self) -> f64 {
        self.scaled(other).axes().iter().sum()
    }

    /// Returns the cross product.
    #[inline]
    pub fn cross(self, other: Self) -> Self {
        Self::new(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }

    /// Returns the length.
    #[inline]
    pub fn length(self) -> f64 {
        self.dot(self).sqrt()
    }

    /// Returns the step of length 1 in the same direction. Nothing stays
    /// nothing.
    #[inline]
    pub fn unit(self) -> Self {
        let length = self.length();
        if length > 0.0 {
            self * (1.0 / length)
        } else {
            self
        }
    }
}

impl From<[f64; 3]> for Point {
    /// Takes the distances forward, to the right and up.
    #[inline]
    fn from([x, y, z]: [f64; 3]) -> Self {
        Self::new(x, y, z)
    }
}

impl Add for Point {
    type Output = Self;

    /// Adds each distance.
    #[inline]
    fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y, self.z + other.z)
    }
}

impl Sub for Point {
    type Output = Self;

    /// Returns the step from another point to this one.
    #[inline]
    fn sub(self, other: Self) -> Self {
        self + other * -1.0
    }
}

impl Mul<f64> for Point {
    type Output = Self;

    /// Multiplies each distance.
    #[inline]
    fn mul(self, factor: f64) -> Self {
        Self::new(self.x * factor, self.y * factor, self.z * factor)
    }
}

/// A turn, as a unit quaternion.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rotation {
    /// Part along the axis forward.
    pub x: f64,
    /// Part along the axis to the right.
    pub y: f64,
    /// Part along the axis up.
    pub z: f64,
    /// Part without an axis.
    pub w: f64,
}

impl Default for Rotation {
    /// Returns no turn.
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            w: 1.0,
        }
    }
}

impl Rotation {
    /// Builds a turn from angles in degrees as the Unreal Engine does: a roll
    /// about the axis forward, then a pitch that raises the front, then a yaw
    /// from forward to the right.
    pub fn from_degrees(roll: f64, pitch: f64, yaw: f64) -> Self {
        let [roll, pitch, yaw] =
            [roll, pitch, yaw].map(|angle| (angle.to_radians() / 2.0).sine_cosine());
        let (sr, cr) = roll;
        let (sp, cp) = pitch;
        let (sy, cy) = yaw;
        Self {
            x: cr * sp * sy - sr * cp * cy,
            y: -cr * sp * cy - sr * cp * sy,
            z: cr * cp * sy - sr * sp * cy,
            w: cr * cp * cy + sr * sp * sy,
        }
    }

    /// Builds the turn that moves the axes forward and to the right to two directions of length 1 at right angles.
    pub fn lying(ahead: Point, right: Point) -> Self {
        Self::from_axes([ahead, right, ahead.cross(right)])
    }

    /// Builds the turn that moves the axes forward and up to two directions of length 1 at right angles.
    pub fn standing(ahead: Point, up: Point) -> Self {
        Self::from_axes([ahead, up.cross(ahead), up])
    }

    /// Builds the turn that moves the axes forward, to the right and up to
    /// three others of length 1. The third one is the cross product of the first two.
    pub fn from_axes([x, y, z]: [Point; 3]) -> Self {
        let trace = [
            x.x + y.y + z.z,
            x.x - y.y - z.z,
            y.y - x.x - z.z,
            z.z - x.x - y.y,
        ];
        let largest = (1..4).fold(0, |best, i| if trace[i] > trace[best] { i } else { best });
        let root = (1.0 + trace[largest]).max(0.0).sqrt() * 2.0;
        let part = |sum: f64| sum / root;
        let [x, y, z, w] = match largest {
            0 => [y.z - z.y, z.x - x.z, x.y - y.x, root * root / 4.0],
            1 => [root * root / 4.0, x.y + y.x, z.x + x.z, y.z - z.y],
            2 => [x.y + y.x, root * root / 4.0, y.z + z.y, z.x - x.z],
            _ => [z.x + x.z, y.z + z.y, root * root / 4.0, x.y - y.x],
        }
        .map(part);
        Self { x, y, z, w }
    }

    /// Turns a point about the origin.
    #[inline]
    pub fn apply(self, point: Point) -> Point {
        let axis = Point::new(self.x, self.y, self.z);
        let side = axis.cross(point);
        point + side * (2.0 * self.w) + axis.cross(side) * 2.0
    }

    /// Returns where the axes forward, to the right and up are after the turn.
    #[inline]
    pub fn axes(self) -> [Point; 3] {
        let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        axes.map(|axis| self.apply(axis.into()))
    }

    /// Returns this turn after another one.
    pub fn after(self, first: Self) -> Self {
        Self::from_axes(first.axes().map(|axis| self.apply(axis)))
    }

    /// Returns the opposite turn.
    pub fn inverse(self) -> Self {
        Self {
            x: -self.x,
            y: -self.y,
            z: -self.z,
            w: self.w,
        }
    }

    /// Returns a turn that is some share of the shortest way from this one to another (0x141555880 and 0x142d2f790 in KovaaKs).
    pub fn toward(self, other: Self, share: f64) -> Self {
        let alike = self.x * other.x + self.y * other.y + self.z * other.z + self.w * other.w;
        let near = alike.abs().min(1.0);
        let [own, its] = if near >= GEOMETRY.space.alike {
            [1.0 - share, share]
        } else {
            let angle = near.arccosine();
            [(1.0 - share) * angle, share * angle].map(|part| part.sine() / angle.sine())
        };
        let its = if alike < 0.0 { -its } else { its };
        let mix = |own_part: f64, its_part: f64| own_part * own + its_part * its;
        let [x, y, z, w] = [
            mix(self.x, other.x),
            mix(self.y, other.y),
            mix(self.z, other.z),
            mix(self.w, other.w),
        ];
        let length = (x * x + y * y + z * z + w * w).sqrt();
        let [x, y, z, w] = [x, y, z, w].map(|part| part / length);
        Self { x, y, z, w }
    }

    /// Returns the same direction to look in, without a tilt to a side.
    pub fn upright(self) -> Self {
        let [front, ..] = self.axes();
        let pitch = front.z.clamp(-1.0, 1.0).arcsine().to_degrees();
        Self::from_degrees(0.0, pitch, front.y.arctangent_over(front.x).to_degrees())
    }

    /// Returns the level direction whose right side leads the same way, also if this one looks straight up or down.
    pub fn level(self) -> Self {
        let [_, right, _] = self.axes();
        if right.x == 0.0 && right.y == 0.0 {
            return self.upright();
        }
        let side = right.y.arctangent_over(right.x).to_degrees();
        Self::from_degrees(0.0, 0.0, side - 90.0)
    }

    /// Returns the roll, the pitch and the yaw in degrees that build this turn.
    pub fn degrees(self) -> [f64; 3] {
        let [front, right, _] = self.axes();
        let pitch = front.z.clamp(-1.0, 1.0).arcsine().to_degrees();
        let yaw = front.y.arctangent_over(front.x).to_degrees();
        let [_, level, up] = Self::from_degrees(0.0, pitch, yaw).axes();
        let roll = (-right.dot(up))
            .arctangent_over(right.dot(level))
            .to_degrees();
        [roll, pitch, yaw]
    }
}

/// A flat side of a convex body.
#[derive(Debug, Clone, PartialEq)]
pub struct Face {
    /// Direction away from the body, of length 1.
    pub normal: Point,
    /// Distance from the origin along the normal.
    pub distance: f64,
    /// Corners in their order, at least three. Seen along the normal, they turn
    /// from the axis forward to the one to the right.
    pub corners: Vec<Point>,
}

impl Face {
    /// Builds a side from its corners in their order, if it has any. One without an area has no direction.
    pub fn around(corners: Vec<Point>) -> Option<Self> {
        let first = *corners.first()?;
        let pairs = corners
            .windows(2)
            .map(|pair| (pair[0] - first).cross(pair[1] - first));
        let normal = pairs.fold(Point::default(), |sum, area| sum + area).unit();
        Some(Self {
            normal,
            distance: normal.dot(first),
            corners,
        })
    }
}

/// Which corners each side of a convex body has, in the order of [`Face::corners`], as far as its shape tells that.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Rims(Option<Arc<[Vec<usize>]>>);

impl Rims {
    /// Builds those of a body from the numbers of the corners of all its sides.
    pub fn new(sides: impl Iterator<Item = Vec<usize>>) -> Self {
        Self(Some(sides.collect()))
    }

    /// Returns the sides of the body with these corners that have an area. [`hull`] looks for those that no shape tells.
    pub fn faces(&self, corners: &[Point]) -> Vec<Face> {
        let Some(sides) = &self.0 else {
            return hull(corners);
        };
        let sides = sides.iter().map(|side| {
            let own = side.iter().map(|corner| corners[*corner]);
            own.collect()
        });
        let sides = sides.filter_map(Face::around);
        sides
            .filter(|side| side.normal != Point::default())
            .collect()
    }
}

/// Finds the sides of the smallest convex body around some points. A flat body
/// has the same side twice, and points in a line have none. The time grows with
/// the third power of the number of points, of which there must be at most 64.
pub fn hull(points: &[Point]) -> Vec<Face> {
    assert!(points.len() <= 64, "a body has few corners");
    let (low, high) = bounds(points);
    let margin = tolerance(high - low) + GEOMETRY.space.rounding;
    let mut faces: Vec<Face> = Vec::new();
    let mut members: Vec<Members> = Vec::new();
    for a in 0..points.len() {
        for b in a + 1..points.len() {
            let mut known = Members::around(&members, [a, b]);
            for c in b + 1..points.len() {
                if known.contains(c) {
                    continue;
                }
                let corners = [a, b, c].map(|index| points[index]);
                let Some((normals, member)) = side(points, corners, margin) else {
                    continue;
                };
                members.push(member);
                known = Members::around(&members, [a, b]);
                let corners = member.of(points);
                faces.extend(normals.filter_map(|normal| face(normal, &corners)));
            }
        }
    }
    faces
}

/// Some points of a body, with one bit for each.
#[derive(Debug, Clone, Copy, Default)]
struct Members(u64);

impl Members {
    /// Returns the points that are in one side with both ends of an edge.
    fn around(sides: &[Self], edge: [usize; 2]) -> Self {
        let ends = Self(edge.iter().fold(0, |bits, end| bits | 1 << end));
        let sides = sides.iter().filter(|side| side.0 & ends.0 == ends.0);
        Self(sides.fold(0, |bits, side| bits | side.0))
    }

    /// Tells whether a point is one of them.
    fn contains(self, index: usize) -> bool {
        self.0 >> index & 1 == 1
    }

    /// Returns them in their order.
    fn of(self, points: &[Point]) -> Vec<Point> {
        let own = points.iter().enumerate();
        let own = own.filter(|(index, _)| self.contains(*index));
        own.map(|(_, point)| *point).collect()
    }
}

/// Returns how far a corner may be from a side or an edge that reaches this far.
fn tolerance(reach: Point) -> f64 {
    (reach.length() * GEOMETRY.space.flatness).min(GEOMETRY.space.most_flatness)
}

/// Returns the lowest and highest distance of some points along each axis.
pub fn bounds(points: &[Point]) -> (Point, Point) {
    bounds_of(points.iter().copied())
}

/// Returns the same for points that are in no list.
pub fn bounds_of(points: impl Iterator<Item = Point>) -> (Point, Point) {
    let far = Point::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
    points.fold((far, far * -1.0), |(low, high), point| {
        let low = Point::new(low.x.min(point.x), low.y.min(point.y), low.z.min(point.z));
        let high = Point::new(
            high.x.max(point.x),
            high.y.max(point.y),
            high.z.max(point.z),
        );
        (low, high)
    })
}

/// Checks whether three corners are in one side of the body around some points.
/// It returns the directions away from the body, of which a flat one has two,
/// and the points in that side.
fn side(
    points: &[Point],
    corners: [Point; 3],
    margin: f64,
) -> Option<(impl Iterator<Item = Point>, Members)> {
    let [a, b, c] = corners;
    let edges = [b - a, c - a, c - b].map(Point::length);
    let longest = edges.into_iter().fold(0.0, f64::max);
    let normal = (b - a).cross(c - a);
    if normal.length() <= margin * longest {
        return None;
    }
    let normal = normal.unit();
    let mut member = Members::default();
    let (mut is_below, mut is_above) = (false, false);
    for (index, point) in points.iter().enumerate() {
        let height = (*point - a).dot(normal);
        is_below |= height < -margin;
        is_above |= height > margin;
        if is_below && is_above {
            return None;
        }
        if height.abs() <= margin {
            member.0 |= 1 << index;
        }
    }
    let normals = match (is_below, is_above) {
        (true, _) => [Some(normal), None],
        (_, true) => [Some(normal * -1.0), None],
        _ => [Some(normal), Some(normal * -1.0)],
    };
    Some((normals.into_iter().flatten(), member))
}

/// Builds a side from its corners in any order.
fn face(normal: Point, points: &[Point]) -> Option<Face> {
    let centre = points
        .iter()
        .fold(Point::default(), |sum, point| sum + *point);
    let centre = centre * (1.0 / points.len() as f64);
    let steps = points.iter().map(|point| *point - centre);
    let farthest = steps.fold(Point::default(), |best, step| {
        if step.length() > best.length() {
            step
        } else {
            best
        }
    });
    let right = farthest.unit();
    let up = normal.cross(right);
    let angle = |point: &Point| {
        let step = *point - centre;
        step.dot(up).arctangent_over(step.dot(right))
    };
    let mut corners = points.to_vec();
    corners.sort_by(|a, b| angle(a).total_cmp(&angle(b)));
    while let Some(index) = needless_corner(&corners, normal) {
        corners.remove(index);
    }
    (corners.len() >= 3).then_some(Face {
        normal,
        distance: centre.dot(normal),
        corners,
    })
}

/// Finds a corner that is on the line between its neighbours, or inside it.
fn needless_corner(corners: &[Point], normal: Point) -> Option<usize> {
    let count = corners.len();
    (0..count).find(|index| {
        let [before, here, after] = [count - 1, 0, 1].map(|step| corners[(index + step) % count]);
        let edge = after - before;
        let distance = (here - before).cross(edge).dot(normal);
        distance <= edge.length() * tolerance(edge)
    })
}

/// Returns the points of a closed path that it needs: the first one, and those where it bends. A point that lies within
/// a tolerance of the straight line between points that stay is left out (Douglas–Peucker).
pub fn thin(points: &[Point], tolerance: f64) -> Vec<Point> {
    let found = bends(points, tolerance).into_iter();
    found.map(|index| points[index]).collect()
}

/// Returns the numbers of the points that [`thin`] keeps.
pub fn bends(points: &[Point], tolerance: f64) -> Vec<usize> {
    let Some(&first) = points.first() else {
        return Vec::new();
    };
    let mut closed = points.to_vec();
    closed.push(first);
    let last = closed.len() - 1;
    let mut kept = vec![false; closed.len()];
    kept[0] = true;
    kept[last] = true;
    keep_bends(&closed, tolerance, 0, last, &mut kept);
    (0..last).filter(|&index| kept[index]).collect()
}

/// Marks the points between two kept ones that stay.
fn keep_bends(points: &[Point], tolerance: f64, first: usize, last: usize, kept: &mut [bool]) {
    let between = (first + 1..last)
        .map(|index| (index, off_line(points[index], points[first], points[last])));
    let Some((farthest, distance)) = between.max_by(|one, other| one.1.total_cmp(&other.1)) else {
        return;
    };
    if distance > tolerance {
        kept[farthest] = true;
        keep_bends(points, tolerance, first, farthest, kept);
        keep_bends(points, tolerance, farthest, last, kept);
    }
}

/// Returns the distance of a point from the stretch between two others.
pub fn off_line(point: Point, start: Point, end: Point) -> f64 {
    let way = end - start;
    let length = way.dot(way);
    let share = if length > 0.0 {
        ((point - start).dot(way) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (point - (start + way * share)).length()
}

#[cfg(test)]
mod tests;
