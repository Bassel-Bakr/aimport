//! The shapes of the meshes of brushes that go around a corner: bent pipes, bent trims and the spiral
//! staircase. They are measured like the other meshes (docs/porting-followup.md, C-060).

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use geometry::maths::Maths;
use std::f64::consts::{FRAC_PI_2, TAU};

use geometry::mesh::{Axis, Part};
use geometry::solid::Shape;

/// Returns the parts of a mesh, or nothing if its shape is not known.
pub(crate) fn parts(mesh: &str) -> Option<Vec<Part>> {
    Some(match mesh {
        "Pipe90" => pipe(1),
        "Pipe180" => pipe(2),
        "Trim90In" => trim([0.0, KOVAAKS.map_bends.upper]),
        "Trim90Out" => trim([1.0 - KOVAAKS.map_bends.upper, 1.0]),
        "StairsSpiral" => spiral(),
        _ => return None,
    })
}

/// Builds a pipe that goes around some quarters of a circle, from two crossing slabs for each of its
/// straight pieces.
fn pipe(quarters: u32) -> Vec<Part> {
    let around = |piece: u32, radius: f64| {
        let (sin, cos) =
            (FRAC_PI_2 * f64::from(piece) / f64::from(KOVAAKS.map_bends.pieces)).sine_cosine();
        [radius * sin, KOVAAKS.map_bends.bend - radius * cos]
    };
    let pieces = (0..quarters * KOVAAKS.map_bends.pieces).flat_map(|piece| {
        KOVAAKS.map_bends.cross.map(|[width, height]| {
            let [inner, outer] = [
                KOVAAKS.map_bends.bend - width,
                KOVAAKS.map_bends.bend + width,
            ];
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
    let pieces = KOVAAKS.map_bends.trim.windows(2).flat_map(|ends| {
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
    let pillar = Part::round(Shape::Cylinder, KOVAAKS.map_bends.pillar, 0.0, 1.0);
    let steps = (0..KOVAAKS.map_bends.steps).map(|step| {
        let (sin, cos) =
            (-TAU * f64::from(step) / f64::from(KOVAAKS.map_bends.steps)).sine_cosine();
        let outline = KOVAAKS
            .map_bends
            .step
            .map(|[x, y]| [x * cos - y * sin, x * sin + y * cos]);
        let bottom = KOVAAKS.map_bends.first + KOVAAKS.map_bends.rise * f64::from(step);
        Part::extruded(
            Axis::Z,
            [bottom, bottom + KOVAAKS.map_bends.thickness],
            &outline,
        )
    });
    [pillar].into_iter().chain(steps).collect()
}
