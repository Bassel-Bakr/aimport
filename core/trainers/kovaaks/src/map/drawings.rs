//! Builds the drawings of a KovaaKs map: flat meshes of its own with more corners than a convex body
//! may have. One that fills a rectangle becomes one thin box. Of others, pairs of triangles that are nearly
//! rectangles become thin boxes, and the other triangles stay as they are (docs/porting-followup.md, C-053).

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use geometry::mesh::{Part, Placement};
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::{Point, Rotation, bounds};

/// Thickness of a drawing in centimetres.
pub(crate) const THICKNESS: f64 = 1.0;

/// Largest distance of a corner from the plane of a drawing, as a share of the size of the drawing.
const FLAT: f64 = 1e-3;

/// Largest area of the box around a pair of triangles, as a share of the area of the pair.
const FILLED: f64 = 1.5;

/// Count of the places along each side of a rectangle at which a drawing that fills it has no hole.
const PLACES: usize = 100;

/// Largest error of a right angle and of a place in a rectangle, as a share of its sides.
const ROUNDING: f64 = 1e-3;

/// A piece of a drawing, with the indices of the corners of its triangles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Piece {
    /// A triangle without a partner.
    Single([usize; 3]),
    /// Two triangles that share a side.
    Pair([usize; 3], [usize; 3]),
}

/// The smallest box around a flat outline.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Rectangle {
    /// Its middle.
    middle: Point,
    /// The directions of its sides, of length 1.
    axes: [Point; 2],
    /// The lengths of its sides along those directions.
    lengths: [f64; 2],
}

impl Rectangle {
    /// Returns its area.
    fn area(&self) -> f64 {
        self.lengths[0] * self.lengths[1]
    }
}

/// Builds a mesh as a drawing in a map with this scale, or nothing if its corners do not lie in one
/// plane. The corners are in units of the map, and each triangle has the indices of its corners.
pub(crate) fn build(
    corners: &[Point],
    triangles: &[[usize; 3]],
    scale: f64,
    surface: Surface,
) -> Option<Vec<Solid>> {
    let normal = plane(corners, triangles)?;
    let thickness = THICKNESS / scale;
    if let Some(rectangle) = filled(corners, triangles, normal) {
        return Some(vec![box_solid(&rectangle, thickness, surface)]);
    }
    let pieces = pair_up(corners, triangles).into_iter();
    let solids = pieces.flat_map(|piece| piece_solids(corners, piece, normal, thickness, surface));
    Some(solids.collect())
}

/// Tells whether all corners of a mesh lie in one plane.
pub(crate) fn is_flat(corners: &[Point], triangles: &[[usize; 3]]) -> bool {
    plane(corners, triangles).is_some()
}

/// Returns the direction at right angles to the plane in which all corners lie, if there is one.
fn plane(corners: &[Point], triangles: &[[usize; 3]]) -> Option<Point> {
    let sum = triangles
        .iter()
        .map(|triangle| doubled_area(corners, *triangle));
    let sum = sum.fold(Point::default(), |sum, area| sum + area);
    let normal = sum.unit();
    let (low, high) = bounds(corners);
    let reach = FLAT * (high - low).length();
    let first = *corners.first()?;
    let is_flat = corners
        .iter()
        .all(|corner| (*corner - first).dot(normal).abs() <= reach);
    (sum.length() > 0.0 && is_flat).then_some(normal)
}

/// Returns twice the area of a triangle, as a direction at right angles to it.
pub(crate) fn doubled_area(corners: &[Point], [a, b, c]: [usize; 3]) -> Point {
    (corners[b] - corners[a]).cross(corners[c] - corners[a])
}

/// Returns the rectangle that more than a pair of triangles fills without a hole, if it does.
fn filled(corners: &[Point], triangles: &[[usize; 3]], normal: Point) -> Option<Rectangle> {
    if triangles.len() < 3 {
        return None;
    }
    let first = *corners.first()?;
    let one = furthest(corners, |it| (it - first).length())?;
    let across = furthest(corners, |it| (it - one).length())?;
    let line = (across - one).unit();
    let corner = furthest(corners, |it| (it - one).cross(line).length())?;
    let sides = [one - corner, across - corner];
    let is_right = sides[0].unit().dot(sides[1].unit()).abs() < ROUNDING;
    let along = |side: Point, it: &Point| (*it - corner).dot(side) / side.dot(side);
    let places = corners.iter().map(|it| sides.map(|side| along(side, it)));
    let places: Vec<_> = places.collect();
    let within = -ROUNDING..=1.0 + ROUNDING;
    let is_inside = places.as_flattened().iter().all(|it| within.contains(it));
    let axis = sides[0].unit();
    (is_right && is_inside && is_covered(&places, triangles)).then(|| Rectangle {
        middle: (one + across) * 0.5,
        axes: [axis, normal.cross(axis)],
        lengths: sides.map(|side| side.length()),
    })
}

/// Returns the corner for which a number is the largest.
fn furthest(corners: &[Point], number: impl Fn(Point) -> f64) -> Option<Point> {
    let corners = corners.iter().copied();
    corners.max_by(|one, other| number(*one).total_cmp(&number(*other)))
}

/// Tells whether triangles cover all places of a grid. Their corners are between 0 and 1 in both directions.
fn is_covered(corners: &[[f64; 2]], triangles: &[[usize; 3]]) -> bool {
    let mut is_free = vec![true; PLACES * PLACES];
    let middle = |step: usize| (step as f64 + 0.5) / PLACES as f64;
    for triangle in triangles {
        let own = triangle.map(|it| corners[it]);
        let [columns, rows] = [0, 1].map(|axis| {
            let ends = own.map(|it| it[axis] * PLACES as f64);
            let low = ends.into_iter().fold(f64::INFINITY, f64::min);
            let high = ends.into_iter().fold(0.0, f64::max);
            low.max(0.0) as usize..(high.ceil() as usize).min(PLACES)
        });
        for row in rows {
            for column in columns.clone() {
                if is_in(own, [middle(column), middle(row)]) {
                    is_free[row * PLACES + column] = false;
                }
            }
        }
    }
    !is_free.contains(&true)
}

/// Tells whether a place is in a triangle or at its rim.
fn is_in([a, b, c]: [[f64; 2]; 3], place: [f64; 2]) -> bool {
    let side = |from: [f64; 2], to: [f64; 2]| {
        (to[0] - from[0]) * (place[1] - from[1]) - (to[1] - from[1]) * (place[0] - from[0])
    };
    let sides = [side(a, b), side(b, c), side(c, a)];
    sides.iter().all(|it| *it >= -1e-9) || sides.iter().all(|it| *it <= 1e-9)
}

/// Pairs each triangle in turn with a free one across its longest side, else across its next longest
/// one, else leaves it alone.
fn pair_up(corners: &[Point], triangles: &[[usize; 3]]) -> Vec<Piece> {
    let mut sharing: BTreeMap<[usize; 2], Vec<usize>> = BTreeMap::new();
    for (index, triangle) in triangles.iter().enumerate() {
        for side in sides(*triangle) {
            sharing.entry(side).or_default().push(index);
        }
    }
    let mut is_used = vec![false; triangles.len()];
    let mut pieces = Vec::new();
    for (index, triangle) in triangles.iter().enumerate() {
        if is_used[index] {
            continue;
        }
        is_used[index] = true;
        let mut by_length = sides(*triangle);
        by_length.sort_by(|one, other| length(corners, *other).total_cmp(&length(corners, *one)));
        let free = |side: &[usize; 2]| sharing[side].iter().copied().find(|it| !is_used[*it]);
        let partner = by_length.iter().find_map(free);
        pieces.push(match partner {
            Some(other) => {
                is_used[other] = true;
                Piece::Pair(*triangle, triangles[other])
            }
            None => Piece::Single(*triangle),
        });
    }
    pieces
}

/// Returns the sides of a triangle, each with the lower index first.
pub(crate) fn sides([a, b, c]: [usize; 3]) -> [[usize; 2]; 3] {
    [[a, b], [b, c], [c, a]].map(|[from, to]| [from.min(to), from.max(to)])
}

/// Returns the length of a side.
fn length(corners: &[Point], [from, to]: [usize; 2]) -> f64 {
    (corners[to] - corners[from]).length()
}

/// Builds the solids of a piece: a box for a pair that nearly fills it, else its triangles.
fn piece_solids(
    corners: &[Point],
    piece: Piece,
    normal: Point,
    thickness: f64,
    surface: Surface,
) -> Vec<Solid> {
    let triangles = match piece {
        Piece::Single(triangle) => {
            return vec![triangle_solid(
                corners, triangle, normal, thickness, surface,
            )];
        }
        Piece::Pair(one, other) => [one, other],
    };
    let filled = outline(triangles).and_then(|outline| {
        let outline = outline.map(|index| corners[index]);
        let rectangle = rectangle(&outline, normal)?;
        let area = triangles.map(|it| doubled_area(corners, it).length() / 2.0);
        (rectangle.area() <= FILLED * (area[0] + area[1])).then_some(rectangle)
    });
    match filled {
        Some(rectangle) => vec![box_solid(&rectangle, thickness, surface)],
        None => triangles
            .map(|it| triangle_solid(corners, it, normal, thickness, surface))
            .into(),
    }
}

/// Returns the corners of two triangles that share a side in their order around the pair, if they
/// share exactly two.
fn outline([one, other]: [[usize; 3]; 2]) -> Option<[usize; 4]> {
    let position = |corner: usize| other.iter().position(|it| *it == corner);
    let shared = one.map(position);
    let alone = (0..3).filter(|corner| shared[*corner].is_none());
    let [first] = alone.collect::<Vec<_>>()[..] else {
        return None;
    };
    let [a, b, c] = [first, first + 1, first + 2].map(|it| one[it % 3]);
    let opposite = other.into_iter().find(|it| *it != b && *it != c)?;
    Some([a, b, opposite, c])
}

/// Returns the smallest box around a flat outline with a side along one of its sides.
fn rectangle(outline: &[Point], normal: Point) -> Option<Rectangle> {
    let count = outline.len();
    let steps = (0..count).map(|it| outline[(it + 1) % count] - outline[it]);
    let boxes = steps.filter(|step| step.length() > 0.0).map(|step| {
        let axes = [step.unit(), normal.cross(step.unit())];
        let [low, high] = [f64::INFINITY, f64::NEG_INFINITY].map(|it| [it; 2]);
        let ends = outline
            .iter()
            .fold([low, high], |[mut low, mut high], corner| {
                for (axis, direction) in axes.iter().enumerate() {
                    let distance = corner.dot(*direction);
                    low[axis] = low[axis].min(distance);
                    high[axis] = high[axis].max(distance);
                }
                [low, high]
            });
        let [low, high] = ends;
        let along = |axis: usize| axes[axis] * ((low[axis] + high[axis]) / 2.0);
        let across = normal * outline[0].dot(normal);
        Rectangle {
            middle: along(0) + along(1) + across,
            axes,
            lengths: [0, 1].map(|axis| high[axis] - low[axis]),
        }
    });
    boxes.min_by(|one, other| one.area().total_cmp(&other.area()))
}

/// Builds a thin box.
fn box_solid(rectangle: &Rectangle, thickness: f64, surface: Surface) -> Solid {
    let [one, other] = rectangle.axes;
    let [length, width] = rectangle.lengths;
    Solid {
        shape: Shape::Box,
        position: rectangle.middle,
        rotation: Rotation::lying(one, other),
        size: Point::new(length, width, thickness),
        surface,
    }
}

/// Builds a thin triangle.
fn triangle_solid(
    corners: &[Point],
    triangle: [usize; 3],
    normal: Point,
    thickness: f64,
    surface: Surface,
) -> Solid {
    let half = normal * (thickness / 2.0);
    let sides = [half, half * -1.0];
    let prism = sides
        .into_iter()
        .flat_map(|side| triangle.map(|it| corners[it] + side));
    let place = Placement {
        position: Point::default(),
        rotation: Rotation::default(),
        scale: Point::new(1.0, 1.0, 1.0),
    };
    Part::convex(&prism.collect::<Vec<_>>()).place(&place, surface)
}
