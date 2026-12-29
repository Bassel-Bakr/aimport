//! The shapes of the meshes that brushes have. Their corners are measured in
//! the game's own files, where a brush with the scale 1 is mostly 100 cm long.
//!
//! The origin of a mesh is where the brush is placed. It may be in a corner, in
//! the middle of the base or in the middle of the mesh.

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use geometry::maths::Maths;
use std::f64::consts::TAU;

use crate::map::bends;
use constants::Numbers;
use geometry::forms::{self, Forms};
use geometry::mesh::{Axis, Part};
use geometry::solid::Shape;
use geometry::space::Point;

/// Meshes that are built from simpler shapes which are not quite the same.
const SIMPLIFIED: [&str; 7] = [
    "Torus",
    "Hemisphere",
    "QuarterHemisphere",
    "Pipe90",
    "Pipe180",
    "Trim90In",
    "Trim90Out",
];

/// Meshes whose parts are worked out here or in [`bends`].
const WORKED_OUT: [&str; 11] = [
    "Dome",
    "Hemisphere",
    "QuarterHemisphere",
    "StairsA",
    "StairsB",
    "StairsConvex",
    "StairsSpiral",
    "Pipe90",
    "Pipe180",
    "Trim90In",
    "Trim90Out",
];

/// Returns the names of all known meshes.
pub(crate) fn names() -> impl Iterator<Item = &'static str> {
    let listed = MESHES.load().keys().map(String::as_str);
    listed.chain(WORKED_OUT)
}

/// Tells whether the parts of a mesh are not quite the same as the mesh.
pub(crate) fn is_simplified(mesh: &str) -> bool {
    SIMPLIFIED.contains(&mesh)
}

/// The parts of all meshes that are not worked out below or in [`bends`].
static MESHES: Numbers<Forms> = Numbers::new("kovaaks/meshes");

/// Reads the parts of all meshes.
pub(crate) fn load() {
    MESHES.load();
}

/// Returns the parts of a mesh, or nothing if its shape is not known.
pub(crate) fn parts(mesh: &str) -> Option<Vec<Part>> {
    Some(match mesh {
        "Dome" => {
            let shape = Shape::Dome(KOVAAKS.map_meshes.dome_hole);
            vec![Part::round(shape, 1.0, 0.0, 1.0)]
        }
        "Hemisphere" => vec![half_ball(8)],
        "QuarterHemisphere" => vec![half_ball(2)],
        "StairsA" => steps(|low, high| Part::new(Shape::Box, [0.0, low, low], [1.0, 1.0, high])),
        "StairsB" => steps(|low, high| {
            Part::extruded(
                Axis::X,
                [0.0, 1.0],
                &[[low, low], [low, high], [high, high]],
            )
        }),
        "StairsConvex" => steps(|low, high| {
            let radius = 1.0 - low;
            Part::new(Shape::Quarter, [0.0, 0.0, low], [radius, radius, high])
        }),
        _ => match MESHES.get(mesh) {
            Some(forms) => forms::parts(forms),
            None => bends::parts(mesh)?,
        },
    })
}

/// Builds a staircase that is 1 high from the bottom and top of each step.
fn steps(step: impl Fn(f64, f64) -> Part) -> Vec<Part> {
    let height = |count| f64::from(count) / f64::from(KOVAAKS.map_meshes.steps);
    (0..KOVAAKS.map_meshes.steps)
        .map(|count| step(height(count), height(count + 1)))
        .collect()
}

/// Builds some eighths of a half ball that lies on its flat side.
fn half_ball(eighths: u32) -> Part {
    let circle = |height: f64| {
        (0..=eighths).map(move |side| {
            let (sin, cos) = (TAU * f64::from(side) / 8.0).sine_cosine();
            let radius = (1.0 - height * height).sqrt();
            Point::new(radius * cos, radius * sin, height)
        })
    };
    let ends = [Point::default(), Point::new(0.0, 0.0, 1.0)];
    let points = circle(0.0).chain(circle(0.5_f64.sqrt())).chain(ends);
    Part::convex(&points.collect::<Vec<_>>())
}
