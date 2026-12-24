//! Builds the drawings of a KovaaKs map: flat meshes of its own with more corners than a convex body
//! may have. Pairs of triangles that are nearly rectangles become thin boxes, and the other triangles
//! stay as they are (docs/porting-followup.md, C-053).

use std::collections::BTreeMap;

use crate::model::mesh::{Part, Placement};
use crate::model::solid::{Shape, Solid, Surface};
use crate::model::space::{Point, Rotation, bounds};

/// Thickness of a drawing in centimetres.
pub(super) const THICKNESS: f64 = 1.0;

/// Largest distance of a corner from the plane of a drawing, as a share of the size of the drawing.
const FLAT: f64 = 1e-3;

/// Largest area of the box around a pair of triangles, as a share of the area of the pair.
const FILLED: f64 = 1.5;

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
pub(super) fn build(
    corners: &[Point],
    triangles: &[[usize; 3]],
    scale: f64,
    surface: Surface,
) -> Option<Vec<Solid>> {
    let normal = plane(corners, triangles)?;
    let thickness = THICKNESS / scale;
    let pieces = pair_up(corners, triangles).into_iter();
    let solids = pieces.flat_map(|piece| piece_solids(corners, piece, normal, thickness, surface));
    Some(solids.collect())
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
pub(super) fn doubled_area(corners: &[Point], [a, b, c]: [usize; 3]) -> Point {
    (corners[b] - corners[a]).cross(corners[c] - corners[a])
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
pub(super) fn sides([a, b, c]: [usize; 3]) -> [[usize; 2]; 3] {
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
        rotation: Rotation::from_axes([one, other, one.cross(other)]),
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

/// Tests for the drawings.
#[cfg(test)]
mod tests {
    use super::*;

    /// Returns a strip of quads in the plane at x 0, each 10 long and 2 high, with its triangles as
    /// KovaaKs has them.
    fn strip(quads: usize) -> (Vec<Point>, Vec<[usize; 3]>) {
        let ends =
            (0..=quads).flat_map(|it| [0.0, 2.0].map(|z| Point::new(0.0, 10.0 * it as f64, z)));
        let triangles = (0..quads).flat_map(|it| {
            let a = 2 * it;
            [[a, a + 1, a + 3], [a, a + 3, a + 2]]
        });
        (ends.collect(), triangles.collect())
    }

    /// Returns the lengths of a solid from the shortest to the longest.
    fn sorted_size(solid: &Solid) -> [f64; 3] {
        let mut size = solid.size.axes();
        size.sort_by(f64::total_cmp);
        size.map(|it| (it * 1000.0).round() / 1000.0)
    }

    /// The quads of a strip become boxes around them, as thick as a drawing and around its plane.
    #[test]
    fn strips_become_boxes() {
        let (corners, triangles) = strip(3);
        let solids = build(&corners, &triangles, 2.0, Surface::Scenery).unwrap();
        assert_eq!(solids.len(), 3);
        for (index, solid) in solids.iter().enumerate() {
            assert_eq!(solid.shape, Shape::Box);
            assert_eq!(solid.surface, Surface::Scenery);
            assert_eq!(sorted_size(solid), [0.5, 2.0, 10.0]);
            let middle = Point::new(0.0, 10.0 * index as f64 + 5.0, 1.0);
            assert!(
                (solid.position - middle).length() < 1e-9,
                "{:?}",
                solid.position
            );
            let corners = solid.bodies().concat();
            assert!(corners.iter().all(|it| (it.x.abs() - 0.25).abs() < 1e-9));
        }
    }

    /// A pair shaped like a triangle would get a box twice as large, so its triangles stay, and so
    /// does a triangle without a partner.
    #[test]
    fn triangles_stay_triangles() {
        let corners = [
            [0.0, 0.0],
            [10.0, 0.0],
            [5.0, 4.0],
            [5.0, -0.5],
            [20.0, 0.0],
            [25.0, 3.0],
        ];
        let corners = corners.map(|[y, z]| Point::new(0.0, y, z));
        let triangles = [[0, 1, 2], [1, 0, 3], [4, 5, 1]];
        let solids = build(&corners, &triangles, 1.0, Surface::Wall).unwrap();
        assert_eq!(solids.len(), 3);
        assert!(solids.iter().all(|it| matches!(it.shape, Shape::Convex(_))));
    }

    /// A mesh whose corners do not lie in one plane is no drawing.
    #[test]
    fn bodies_are_no_drawings() {
        let corners = [
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [0.0, 10.0, 0.0],
            [0.0, 0.0, 10.0],
        ];
        let corners = corners.map(Point::from);
        let triangles = [[0, 2, 1], [0, 1, 3], [1, 2, 3], [0, 3, 2]];
        assert_eq!(build(&corners, &triangles, 1.0, Surface::Wall), None);
    }
}
