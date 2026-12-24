//! Points, turns and convex bodies in the space of a map.

use std::ops::{Add, Mul, Sub};

/// Share of the length by which a corner may miss a flat side or a straight edge.
const FLATNESS: f64 = 1e-3;

/// Most centimetres by which a corner may miss a long side or edge, so that long thin bodies keep
/// their sides. No corner of an installed map misses its side by more than 0.72.
const MOST_FLATNESS: f64 = 1.0;

/// Distance in centimetres by which a corner may always miss a flat side.
const ROUNDING: f64 = 0.02;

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
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    /// Returns the distances forward, to the right and up.
    pub fn axes(self) -> [f64; 3] {
        [self.x, self.y, self.z]
    }

    /// Multiplies each distance by that of another point.
    pub fn scaled(self, by: Self) -> Self {
        Self::new(self.x * by.x, self.y * by.y, self.z * by.z)
    }

    /// Returns the dot product.
    pub fn dot(self, other: Self) -> f64 {
        self.scaled(other).axes().iter().sum()
    }

    /// Returns the cross product.
    pub fn cross(self, other: Self) -> Self {
        Self::new(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }

    /// Returns the length.
    pub fn length(self) -> f64 {
        self.dot(self).sqrt()
    }

    /// Returns the step of length 1 in the same direction. Nothing stays
    /// nothing.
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
    fn from([x, y, z]: [f64; 3]) -> Self {
        Self::new(x, y, z)
    }
}

impl Add for Point {
    type Output = Self;

    /// Adds each distance.
    fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y, self.z + other.z)
    }
}

impl Sub for Point {
    type Output = Self;

    /// Returns the step from another point to this one.
    fn sub(self, other: Self) -> Self {
        self + other * -1.0
    }
}

impl Mul<f64> for Point {
    type Output = Self;

    /// Multiplies each distance.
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
            [roll, pitch, yaw].map(|angle| (angle.to_radians() / 2.0).sin_cos());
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

    /// Builds the turn that moves the axes forward, to the right and up to
    /// three others, which must be at right angles and of length 1. The third
    /// one must be the cross product of the first two.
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
    pub fn apply(self, point: Point) -> Point {
        let axis = Point::new(self.x, self.y, self.z);
        let side = axis.cross(point);
        point + side * (2.0 * self.w) + axis.cross(side) * 2.0
    }

    /// Returns where the axes forward, to the right and up are after the turn.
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

    /// Returns the same direction to look in, without a tilt to a side.
    pub fn upright(self) -> Self {
        let [front, ..] = self.axes();
        let pitch = front.z.clamp(-1.0, 1.0).asin().to_degrees();
        Self::from_degrees(0.0, pitch, front.y.atan2(front.x).to_degrees())
    }

    /// Returns the roll, the pitch and the yaw in degrees that build this turn.
    pub fn degrees(self) -> [f64; 3] {
        let [front, right, _] = self.axes();
        let pitch = front.z.clamp(-1.0, 1.0).asin().to_degrees();
        let yaw = front.y.atan2(front.x).to_degrees();
        let [_, level, up] = Self::from_degrees(0.0, pitch, yaw).axes();
        let roll = (-right.dot(up)).atan2(right.dot(level)).to_degrees();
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

/// Finds the sides of the smallest convex body around some points. A flat body
/// has the same side twice, and points in a line have none. The time grows with
/// the third power of the number of points, of which there must be at most 64.
pub fn hull(points: &[Point]) -> Vec<Face> {
    assert!(points.len() <= 64, "a body has few corners");
    let (low, high) = bounds(points);
    let margin = tolerance(high - low) + ROUNDING;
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
    (reach.length() * FLATNESS).min(MOST_FLATNESS)
}

/// Returns the lowest and highest distance of some points along each axis.
pub fn bounds(points: &[Point]) -> (Point, Point) {
    let far = Point::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
    points.iter().fold((far, far * -1.0), |(low, high), point| {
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
        step.dot(up).atan2(step.dot(right))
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

/// Tests for turns and convex bodies.
#[cfg(test)]
mod tests {
    use super::*;

    /// The axis forward.
    const X: Point = Point::new(1.0, 0.0, 0.0);

    /// The axis to the right.
    const Y: Point = Point::new(0.0, 1.0, 0.0);

    /// The axis up.
    const Z: Point = Point::new(0.0, 0.0, 1.0);

    /// Asserts that two points are nearly the same.
    #[track_caller]
    fn assert_near(found: Point, expected: Point) {
        assert!((found - expected).length() < 1e-9, "{found:?} {expected:?}");
    }

    /// Each angle turns the way that the engine documents, and they are applied
    /// in its order.
    #[test]
    fn angles_turn_like_the_engine() {
        let yaw = Rotation::from_degrees(0.0, 0.0, 90.0);
        assert_near(yaw.apply(X), Y);
        assert_near(yaw.apply(Y), X * -1.0);
        let pitch = Rotation::from_degrees(0.0, 90.0, 0.0);
        assert_near(pitch.apply(X), Z);
        let roll = Rotation::from_degrees(90.0, 0.0, 0.0);
        assert_near(roll.apply(Y), Z * -1.0);
        let all = Rotation::from_degrees(30.0, 40.0, 50.0);
        let steps = [(0.0, 0.0, 50.0), (0.0, 40.0, 0.0), (30.0, 0.0, 0.0)];
        let [yaw, pitch, roll] = steps.map(|(r, p, y)| Rotation::from_degrees(r, p, y));
        let point = Point::new(1.0, 2.0, 3.0);
        assert_near(all.apply(point), yaw.apply(pitch.apply(roll.apply(point))));
    }

    /// A turn can be rebuilt from its axes, combined and undone.
    #[test]
    fn turns_can_be_combined() {
        for angles in [
            [0.0, 0.0, 0.0],
            [180.0, 0.0, 0.0],
            [0.0, 0.0, 180.0],
            [0.0, 180.0, 0.0],
            [10.0, 20.0, 150.0],
            [-100.0, 70.0, -20.0],
        ] {
            let turn = Rotation::from_degrees(angles[0], angles[1], angles[2]);
            let point = Point::new(1.0, 2.0, 3.0);
            let rebuilt = Rotation::from_axes([X, Y, Z].map(|axis| turn.apply(axis)));
            assert_near(rebuilt.apply(point), turn.apply(point));
            assert_near(turn.inverse().apply(turn.apply(point)), point);
            let other = Rotation::from_degrees(5.0, -30.0, 80.0);
            let both = other.after(turn);
            assert_near(both.apply(point), other.apply(turn.apply(point)));
        }
    }

    /// The angles of a turn build it again, also if it looks straight up or down.
    #[test]
    fn turns_have_angles() {
        for angles in [
            [0.0, 0.0, 0.0],
            [10.0, 20.0, 150.0],
            [-100.0, 70.0, -20.0],
            [170.0, -35.0, 100.0],
            [30.0, 90.0, 40.0],
            [0.0, -90.0, 0.0],
            [180.0, 0.0, 180.0],
        ] {
            let turn = Rotation::from_degrees(angles[0], angles[1], angles[2]);
            let [roll, pitch, yaw] = turn.degrees();
            let rebuilt = Rotation::from_degrees(roll, pitch, yaw);
            for axis in [X, Y, Z] {
                assert!(
                    (rebuilt.apply(axis) - turn.apply(axis)).length() < 1e-6,
                    "{angles:?}"
                );
            }
        }
        let [roll, pitch, yaw] = Rotation::from_degrees(-100.0, 70.0, -20.0).degrees();
        assert_near(
            Point::new(roll, pitch, yaw),
            Point::new(-100.0, 70.0, -20.0),
        );
    }

    /// Only the tilt to a side is taken out of a direction.
    #[test]
    fn directions_can_be_upright() {
        let turn = Rotation::from_degrees(25.0, 40.0, 130.0);
        let upright = turn.upright();
        assert_near(upright.apply(X), turn.apply(X));
        assert!(upright.apply(Y).z.abs() < 1e-9);
    }

    /// A wedge has five sides that face away from it, with ordered corners.
    #[test]
    fn wedges_have_five_sides() {
        let outline = [(0.0, 0.0), (300.0, 0.0), (0.0, 100.0)];
        let points: Vec<_> = [0.0, 50.0]
            .into_iter()
            .flat_map(|y| outline.map(|(x, z)| Point::new(x, y, z)))
            .collect();
        let faces = hull(&points);
        let mut counts: Vec<_> = faces.iter().map(|face| face.corners.len()).collect();
        counts.sort_unstable();
        assert_eq!(counts, [3, 3, 4, 4, 4]);
        for face in &faces {
            let heights = points.iter().map(|point| point.dot(face.normal));
            assert!(heights.fold(f64::MIN, f64::max) <= face.distance + 1e-9);
            let corners = &face.corners;
            let turn = (corners[1] - corners[0]).cross(corners[2] - corners[1]);
            assert!(turn.dot(face.normal) > 0.0);
        }
    }

    /// A long body keeps all of its sides, even if it is much thinner than long.
    #[test]
    fn long_bodies_are_not_flat() {
        let size = Point::new(1_000_000.0, 3000.0, 64.0);
        let corners = [0.0, 1.0].into_iter().flat_map(|x| {
            [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]
                .map(|(y, z)| Point::new(x, y, z).scaled(size))
        });
        let faces = hull(&corners.collect::<Vec<_>>());
        let mut distances: Vec<_> = faces.iter().map(|face| face.distance.round()).collect();
        distances.sort_by(f64::total_cmp);
        assert_eq!(distances, [0.0, 0.0, 0.0, 64.0, 3000.0, 1_000_000.0]);
        assert!(faces.iter().all(|face| face.corners.len() == 4));
    }

    /// Points in the middle of a side or an edge are no corners, a flat body has two equal
    /// sides, and a line or a point has none.
    #[test]
    fn odd_bodies_are_found() {
        let square = [
            (0.0, 0.0),
            (50.0, 0.0),
            (100.0, 0.0),
            (100.0, 90.0),
            (0.0, 90.0),
            (48.0, 36.0),
        ];
        let square = square.map(|(x, y)| Point::new(x, y, 7.0));
        let faces = hull(&square);
        assert_eq!(faces.len(), 2);
        assert!(faces.iter().all(|face| face.corners.len() == 4));
        assert_eq!(faces[0].normal, faces[1].normal * -1.0);
        assert_eq!(hull(&square[..3]), []);
        assert_eq!(hull(&[square[0]; 4]), []);
        assert_eq!(hull(&[]), []);
    }
}
