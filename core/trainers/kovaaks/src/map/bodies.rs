//! Builds the meshes of a KovaaKs map with more corners than a convex body may have that are not flat:
//! one box around each part that hangs together, and several around a part with many corners
//! (docs/porting-followup.md, C-060).

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use crate::map::drawings::THICKNESS;
use crate::map::drawings::doubled_area;
use crate::map::drawings::sides;
use crate::file::json::MOST_CORNERS;
use geometry::solid::Shape;
use geometry::solid::Solid;
use geometry::solid::Surface;
use geometry::space::Point;
use geometry::space::Rotation;
use geometry::space::bounds;

/// Number of slices of a part with more corners than a convex body may have.
const SLICES: usize = 8;

/// Triangles of a mesh, each with the indices of its corners.
type Triangles = Vec<[usize; 3]>;

/// Builds a mesh from boxes in a map with this scale. The corners are in units of the map, and each
/// triangle has the indices of its corners.
pub(crate) fn build(
    corners: &[Point],
    triangles: &[[usize; 3]],
    scale: f64,
    surface: Surface,
) -> Vec<Solid> {
    let parts = parts(corners.len(), triangles).into_iter();
    let pieces = parts.flat_map(|part| slices(corners, part));
    let thinnest = THICKNESS / scale;
    pieces
        .filter_map(|piece| smallest_box(corners, &piece, thinnest, surface))
        .collect()
}

/// Splits the triangles of a mesh with this many corners into the parts that share corners.
fn parts(corners: usize, triangles: &[[usize; 3]]) -> Vec<Triangles> {
    let mut leaders: Vec<_> = (0..corners).collect();
    for [a, b, c] in triangles {
        let first = leader(&mut leaders, *a);
        for other in [*b, *c] {
            let other = leader(&mut leaders, other);
            leaders[other] = first;
        }
    }
    let mut parts: BTreeMap<usize, Triangles> = BTreeMap::new();
    for triangle in triangles {
        let part = leader(&mut leaders, triangle[0]);
        parts.entry(part).or_default().push(*triangle);
    }
    parts.into_values().collect()
}

/// Returns the corner that stands for the part of a corner, and shortens the way to it.
fn leader(leaders: &mut [usize], mut corner: usize) -> usize {
    while leaders[corner] != corner {
        leaders[corner] = leaders[leaders[corner]];
        corner = leaders[corner];
    }
    corner
}

/// Returns the corners of some triangles, each once.
fn corners_of(corners: &[Point], triangles: &[[usize; 3]]) -> Vec<Point> {
    let mut indices = triangles.as_flattened().to_vec();
    indices.sort_unstable();
    indices.dedup();
    indices.into_iter().map(|index| corners[index]).collect()
}

/// Cuts a part with many corners into slices across its longest direction, by the middles of its
/// triangles. Another part stays whole.
fn slices(corners: &[Point], part: Triangles) -> Vec<Triangles> {
    let own = corners_of(corners, &part);
    if own.len() <= MOST_CORNERS {
        return vec![part];
    }
    let (low, high) = bounds(&own);
    let lengths = (high - low).axes();
    let along = (0..3).fold(0, |most, axis| {
        if lengths[axis] > lengths[most] {
            axis
        } else {
            most
        }
    });
    let mut slices = vec![Vec::new(); SLICES];
    for triangle in part {
        let middle: f64 = triangle.iter().map(|it| corners[*it].axes()[along]).sum();
        let share = (middle / 3.0 - low.axes()[along]) / lengths[along];
        let slice = (share * SLICES as f64) as usize;
        slices[slice.min(SLICES - 1)].push(triangle);
    }
    slices.retain(|slice| !slice.is_empty());
    slices
}

/// Builds the smallest box around some triangles that lies on the largest of them, with a side along
/// a side of a triangle. It is at least this thick.
fn smallest_box(
    corners: &[Point],
    triangles: &[[usize; 3]],
    thinnest: f64,
    surface: Surface,
) -> Option<Solid> {
    let areas = triangles.iter().map(|it| doubled_area(corners, *it));
    let largest = areas.max_by(|one, other| one.length().total_cmp(&other.length()))?;
    let normal = largest.unit();
    let own = corners_of(corners, triangles);
    let directions = triangles.iter().flat_map(|triangle| sides(*triangle));
    let boxes = directions.filter_map(|[from, to]| {
        let side = corners[to] - corners[from];
        let along = side - normal * side.dot(normal);
        let is_long = along.length() > side.length() * 0.5;
        is_long.then(|| box_along(&own, [along.unit(), normal.cross(along.unit()), normal]))
    });
    let area = |(_, size): &([Point; 2], Point)| size.x * size.y;
    let ([middle, along], size) = boxes.min_by(|one, other| area(one).total_cmp(&area(other)))?;
    Some(Solid {
        shape: Shape::Box,
        position: middle,
        rotation: Rotation::from_axes([along, normal.cross(along), normal]),
        size: Point::from(size.axes().map(|length| length.max(thinnest))),
        surface,
    })
}

/// Returns the box around some corners with its sides along these axes: its middle with its first
/// axis, and its lengths.
fn box_along(corners: &[Point], axes: [Point; 3]) -> ([Point; 2], Point) {
    let distances = corners
        .iter()
        .map(|it| Point::from(axes.map(|axis| it.dot(axis))));
    let (low, high) = bounds(&distances.collect::<Vec<_>>());
    let middle = ((low + high) * 0.5).axes();
    let middle = (0..3).fold(Point::default(), |sum, axis| {
        sum + axes[axis] * middle[axis]
    });
    ([middle, axes[0]], high - low)
}

