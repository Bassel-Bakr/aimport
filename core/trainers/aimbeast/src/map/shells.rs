//! Builds bodies with flat sides: from full blocks, or as a shell with a thin plate for each side.

use crate::common::blocks::Block;
use crate::common::blocks::CUBE;
use crate::common::blocks::INVISIBLE;
use crate::common::blocks::Kind;
use crate::common::blocks::WEDGE;
use crate::map::build::along;
use geometry::space::Face;
use geometry::space::Point;
use geometry::space::Rotation;

/// Thickness in centimetres of the sides of a shell.
const PLATE: f64 = 2.0;

/// Difference in centimetres that does not matter.
pub(crate) const TINY: f64 = 0.5;

/// Share of a length that does not matter.
pub(crate) const TINY_SHARE: f64 = 2e-3;

/// Highest strip in centimetres of a shell's side. No character fits through
/// the gaps that are left where strips meet a slope.
const STRIP: f64 = 50.0;

/// Fewest and most strips of a shell's side.
const STRIPS: [f64; 2] = [3.0, 40.0];

/// Builds a visible body. One with the same outline everywhere gets full blocks,
/// and others are a shell.
pub(crate) fn tiled(faces: &[Face]) -> Vec<Block> {
    let ends = faces
        .iter()
        .filter_map(|face| Some((face, length_behind(face, faces)?)));
    let full = ends.map(|(face, depth)| tiles(face, depth));
    let full = full.min_by_key(Vec::len);
    full.unwrap_or_else(|| shell(faces, tiles))
}

/// Builds an invisible body, which is a shell unless it is a box.
pub(crate) fn boxed(faces: &[Face]) -> Vec<Block> {
    let mut boxes = faces.iter().filter_map(|face| {
        let depth = length_behind(face, faces)?;
        rectangle(face, depth, INVISIBLE)
    });
    match boxes.next() {
        Some(block) => vec![block],
        None => shell(faces, strips),
    }
}

/// Builds a thin plate for each side of a body.
fn shell(faces: &[Face], plate: impl Fn(&Face, f64) -> Vec<Block>) -> Vec<Block> {
    let plates = faces.iter().flat_map(|face| {
        let corners = faces.iter().flat_map(|other| &other.corners);
        let depths = corners.map(|corner| face.distance - corner.dot(face.normal));
        let depth = depths.fold(0.0, f64::max);
        plate(face, depth.clamp(TINY, PLATE))
    });
    plates.collect()
}

/// Returns how long a body is behind a side, if its outline is the same
/// everywhere behind it. Then it has one more side for each edge of this one. A pillar can have
/// equal sides opposite to each other too, but it is wider between them.
fn length_behind(face: &Face, faces: &[Face]) -> Option<f64> {
    if faces.len() != face.corners.len() + 2 {
        return None;
    }
    let is_opposite = |other: &&Face| {
        other.normal.dot(face.normal) < -0.999_99 && other.corners.len() == face.corners.len()
    };
    let end = faces.iter().find(is_opposite)?;
    let depth = face.distance + end.distance;
    let has_end = |corner: &Point| {
        let other = *corner - face.normal * depth;
        end.corners
            .iter()
            .any(|corner| is_near(*corner, other, depth))
    };
    (depth > TINY && face.corners.iter().all(has_end)).then_some(depth)
}

/// Tells whether two points are so near that the difference does not matter for
/// something of a length.
fn is_near(one: Point, other: Point, length: f64) -> bool {
    (one - other).length() <= TINY + length * TINY_SHARE
}

/// Builds one block behind a side, if that is a rectangle.
fn rectangle(face: &Face, depth: f64, kind: Kind) -> Option<Block> {
    let [a, b, c, d] = face.corners.as_slice().try_into().ok()?;
    let [length, width] = [b - a, d - a].map(Point::length);
    let diagonals = [c - a, d - b].map(Point::length);
    let is_square = is_near(a + c, b + d, length + width)
        && (diagonals[0] - diagonals[1]).abs() <= TINY + (length + width) * TINY_SHARE;
    let middle = (a + b + c + d) * 0.25 - face.normal * (depth / 2.0);
    let size = Point::new(length, width, depth);
    is_square.then(|| kind.fill(middle, along(b - a, face.normal), size))
}

/// Builds visible blocks behind a side. One that is no rectangle is cut into
/// triangles.
fn tiles(face: &Face, depth: f64) -> Vec<Block> {
    if let Some(block) = rectangle(face, depth, CUBE) {
        return vec![block];
    }
    let first = face.corners[0];
    let others = face.corners[1..].windows(2);
    others
        .flat_map(|pair| triangle([first, pair[0], pair[1]], face.normal, depth))
        .collect()
}

/// Builds a triangle from one or two that have a right angle.
fn triangle(corners: [Point; 3], normal: Point, depth: f64) -> Vec<Block> {
    let [a, b, c] = corners;
    let turns = [[a, b, c], [b, c, a], [c, a, b]];
    let longest = turns.into_iter().max_by(|one, other| {
        let [one, other] = [one, other].map(|[_, from, to]| (*to - *from).length());
        one.total_cmp(&other)
    });
    let [tip, from, to] = longest.unwrap_or(corners);
    let base = to - from;
    if [tip - from, tip - to].iter().any(|leg| leg.length() < TINY) {
        return Vec::new();
    }
    let has_right_angle = (from - tip).unit().dot((to - tip).unit()).abs() < TINY_SHARE;
    if has_right_angle {
        return vec![wedge(tip, from - tip, to - tip, normal, depth)];
    }
    let foot = from + base * ((tip - from).dot(base) / base.dot(base));
    if (tip - foot).length() < TINY {
        return Vec::new();
    }
    vec![
        wedge(foot, tip - foot, from - foot, normal, depth),
        wedge(foot, tip - foot, to - foot, normal, depth),
    ]
}

/// Builds a triangle with a right angle at a corner, from which two sides go.
/// The block starts at its origin and goes up, so it may have to start at the
/// other end.
fn wedge(corner: Point, one: Point, other: Point, normal: Point, depth: f64) -> Block {
    let [x, y] = [one.unit(), other.unit() * -1.0];
    let up = x.cross(y);
    let is_outward = up.dot(normal) > 0.0;
    let start = if is_outward { depth } else { 0.0 };
    let size = Point::new(one.length(), other.length(), depth);
    Block {
        kind: WEDGE.name,
        position: corner - normal * start,
        rotation: Rotation::from_axes([x, y, up]),
        scale: size * 0.01,
    }
}

/// Builds invisible boxes behind a side. One that is no rectangle is cut into
/// strips along its longest edge, which stay within the side.
fn strips(face: &Face, depth: f64) -> Vec<Block> {
    if let Some(block) = rectangle(face, depth, INVISIBLE) {
        return vec![block];
    }
    let corners = &face.corners;
    let next = corners.iter().cycle().skip(1);
    let edges = corners.iter().zip(next).map(|(from, to)| *to - *from);
    let edge = edges.fold(Point::default(), |best, edge| {
        if edge.length() > best.length() {
            edge
        } else {
            best
        }
    });
    let rotation = along(edge, face.normal);
    let [x, y, _] = rotation.axes();
    let outline: Vec<_> = corners.iter().map(|c| [c.dot(x), c.dot(y)]).collect();
    let sides = outline.iter().map(|[_, y]| *y);
    let low = sides.clone().fold(f64::INFINITY, f64::min);
    let high = sides.fold(f64::NEG_INFINITY, f64::max);
    let count = ((high - low) / STRIP).ceil().clamp(STRIPS[0], STRIPS[1]);
    let height = (high - low) / count;
    let strips = (0..count as u32).filter_map(|index| {
        let bottom = low + height * f64::from(index);
        let [one, other] = [bottom, bottom + height].map(|y| chord(&outline, y));
        let (from, to) = (one.0.max(other.0), one.1.min(other.1));
        let middle = x * f64::midpoint(from, to)
            + y * (bottom + height / 2.0)
            + face.normal * (face.distance - depth / 2.0);
        let size = Point::new(to - from, height, depth);
        (to - from > TINY).then(|| INVISIBLE.fill(middle, rotation, size))
    });
    strips.collect()
}

/// Returns where a line across a convex outline starts and ends.
fn chord(outline: &[[f64; 2]], y: f64) -> (f64, f64) {
    let next = outline.iter().cycle().skip(1);
    let crossings = outline.iter().zip(next).filter_map(|(from, to)| {
        let share = (y - from[1]) / (to[1] - from[1]);
        let is_crossed = (-1e-9..=1.0 + 1e-9).contains(&share);
        is_crossed.then(|| from[0] + (to[0] - from[0]) * share)
    });
    let nothing = (f64::INFINITY, f64::NEG_INFINITY);
    crossings.fold(nothing, |(low, high), x| (low.min(x), high.max(x)))
}
