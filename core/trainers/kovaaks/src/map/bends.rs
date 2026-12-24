//! The shapes of the meshes of brushes that go around a corner: bent pipes, bent trims and the spiral
//! staircase. They are measured like the other meshes (docs/porting-followup.md, C-060).

use std::f64::consts::{FRAC_PI_2, TAU};

use crate::model::mesh::{Axis, Part};
use crate::model::solid::Shape;

/// Number of the straight pieces of a pipe for each quarter of a circle.
const PIECES: u32 = 4;

/// Radius of the circle that the middle of a bent pipe follows, which is also how far to the right
/// its centre is.
const BEND: f64 = 0.5;

/// Half of the widths and half of the heights of the two slabs that cross in a pipe of radius 0.125.
const CROSS: [[f64; 2]; 2] = [[0.125, 0.06], [0.08, 0.11]];

/// Where the corners of the outline of a bent trim are along it, as the points forward and to the right
/// at its inside and at its outside.
const TRIM: [[[f64; 2]; 2]; 4] = [
    [[0.0, 0.0], [0.0, 0.5]],
    [[0.596, 0.0], [0.097, 0.5]],
    [[1.0, 0.404], [0.5, 0.903]],
    [[1.0, 1.0], [0.5, 1.0]],
];

/// Share of a trim's width that its upper half has, which is the mean of its slope.
const UPPER: f64 = 0.75;

/// Number of the steps of the spiral staircase, which goes around once.
const STEPS: u32 = 22;

/// Outline of the first step, forward and to the right.
const STEP: [[f64; 2]; 7] = [
    [0.0, -0.068],
    [-0.473, -0.095],
    [-0.485, -0.052],
    [-0.491, 0.0],
    [-0.485, 0.052],
    [-0.473, 0.095],
    [0.0, 0.068],
];

/// Height of the first step's bottom.
const FIRST: f64 = 0.002;

/// Height from the bottom of a step to that of the next one.
const RISE: f64 = 0.0452;

/// Thickness of a step.
const THICKNESS: f64 = 0.0444;

/// Radius of the pillar in the middle of the staircase.
const PILLAR: f64 = 0.088;

/// Returns the parts of a mesh, or nothing if its shape is not known.
pub(super) fn parts(mesh: &str) -> Option<Vec<Part>> {
    Some(match mesh {
        "Pipe90" => pipe(1),
        "Pipe180" => pipe(2),
        "Trim90In" => trim([0.0, UPPER]),
        "Trim90Out" => trim([1.0 - UPPER, 1.0]),
        "StairsSpiral" => spiral(),
        _ => return None,
    })
}

/// Builds a pipe that goes around some quarters of a circle, from two crossing slabs for each of its
/// straight pieces.
fn pipe(quarters: u32) -> Vec<Part> {
    let around = |piece: u32, radius: f64| {
        let (sin, cos) = (FRAC_PI_2 * f64::from(piece) / f64::from(PIECES)).sin_cos();
        [radius * sin, BEND - radius * cos]
    };
    let pieces = (0..quarters * PIECES).flat_map(|piece| {
        CROSS.map(|[width, height]| {
            let [inner, outer] = [BEND - width, BEND + width];
            let next = piece + 1;
            let outline = [
                around(piece, inner),
                around(piece, outer),
                around(next, outer),
                around(next, inner),
            ];
            Part::extruded(Axis::Z, [-height, height], &outline)
        })
    });
    pieces.collect()
}

/// Builds a trim around a corner from two slabs for each of its straight pieces. The upper one has only
/// this part of the width, from the inside to the outside.
fn trim(upper: [f64; 2]) -> Vec<Part> {
    let between = |[inside, outside]: [[f64; 2]; 2], share: f64| {
        [0, 1].map(|axis| inside[axis] + (outside[axis] - inside[axis]) * share)
    };
    let pieces = TRIM.windows(2).flat_map(|ends| {
        [([0.0, 1.0], [0.0, 0.25]), (upper, [0.25, 0.5])].map(|([from, to], heights)| {
            let outline = [
                between(ends[0], from),
                between(ends[0], to),
                between(ends[1], to),
                between(ends[1], from),
            ];
            Part::extruded(Axis::Z, heights, &outline)
        })
    });
    pieces.collect()
}

/// Builds the spiral staircase.
fn spiral() -> Vec<Part> {
    let pillar = Part::round(Shape::Cylinder, PILLAR, 0.0, 1.0);
    let steps = (0..STEPS).map(|step| {
        let (sin, cos) = (-TAU * f64::from(step) / f64::from(STEPS)).sin_cos();
        let outline = STEP.map(|[x, y]| [x * cos - y * sin, x * sin + y * cos]);
        let bottom = FIRST + RISE * f64::from(step);
        Part::extruded(Axis::Z, [bottom, bottom + THICKNESS], &outline)
    });
    [pillar].into_iter().chain(steps).collect()
}

/// Tests for the bent meshes.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::map::Map;
    use crate::model::mesh::Placement;
    use crate::model::solid::Surface;
    use crate::model::space::{Point, Rotation};
    use crate::obstacles::Obstacles;

    /// Returns the heights between which a mesh with a length of 100 is at a place, as shares of it.
    fn heights(mesh: &str, x: f64, y: f64) -> Vec<[f64; 2]> {
        let brush = Placement {
            position: Point::default(),
            rotation: Rotation::default(),
            scale: Point::new(100.0, 100.0, 100.0),
        };
        let parts = parts(mesh).expect("the mesh is known");
        let map = Map {
            solids: parts
                .iter()
                .map(|part| part.place(&brush, Surface::Wall))
                .collect(),
            ..Map::default()
        };
        let column = Obstacles::of(&map).column(100.0 * x, 100.0 * y);
        let found = column.iter().map(|it| [it.min, it.max]);
        found
            .map(|ends| ends.map(|it| (it / 10.0).round() / 10.0))
            .collect()
    }

    /// Returns the highest point of a mesh at a place, as a share of its length.
    fn top(mesh: &str, x: f64, y: f64) -> Option<f64> {
        let heights = heights(mesh, x, y).into_iter();
        heights.map(|[_, top]| top).reduce(f64::max)
    }

    /// Pipes start forward from their origin and turn to the right.
    #[test]
    fn pipes_turn_right() {
        assert_eq!(heights("Pipe90", 0.02, 0.0), [[-0.1, 0.1]]);
        assert_eq!(heights("Pipe90", 0.5, 0.48), [[-0.1, 0.1]]);
        assert_eq!(heights("Pipe90", 0.5, 0.52).len(), 0);
        assert_eq!(heights("Pipe90", 0.0, 0.5).len(), 0);
        assert_eq!(heights("Pipe180", 0.02, 1.0), [[-0.1, 0.1]]);
        assert_eq!(heights("Pipe180", 0.49, 0.5), [[-0.1, 0.1]]);
    }

    /// Trims are high at one side, which is inside of the corner or outside of it.
    #[test]
    fn trims_are_high_at_one_side() {
        assert_eq!(top("Trim90In", 0.02, 0.1), Some(0.5));
        assert_eq!(top("Trim90In", 0.02, 0.49), Some(0.3));
        assert_eq!(top("Trim90Out", 0.02, 0.4), Some(0.5));
        assert_eq!(top("Trim90Out", 0.02, 0.01), Some(0.3));
        assert_eq!(top("Trim90Out", 0.6, 0.98), Some(0.5));
        assert_eq!(top("Trim90In", 0.2, 0.8), None);
    }

    /// The first step of the spiral staircase points back, and the next ones go over to the right.
    #[test]
    fn stairs_go_around() {
        let first = heights("StairsSpiral", -0.4, 0.0);
        assert_eq!(first[0], [0.0, 0.0]);
        assert_eq!(heights("StairsSpiral", 0.4, 0.0), [[0.5, 0.5]]);
        assert_eq!(heights("StairsSpiral", 0.0, 0.4)[0], [0.2, 0.3]);
        assert_eq!(heights("StairsSpiral", 0.0, 0.0), [[0.0, 1.0]]);
        assert_eq!(parts("SomethingElse"), None);
    }
}
