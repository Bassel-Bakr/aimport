//! The shapes of the meshes that brushes have. Their corners are measured in
//! the game's own files, where a brush with the scale 1 is mostly 100 cm long.
//!
//! The origin of a mesh is where the brush is placed. It may be in a corner, in
//! the middle of the base or in the middle of the mesh.

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use std::f64::consts::TAU;

use crate::map::bends;
use constants::Numbers;
use geometry::forms::{self, Forms};
use geometry::mesh::{Axis, Part};
use geometry::solid::Shape;
use geometry::space::Point;

/// Meshes that are built from simpler shapes which are not quite the same.
const SIMPLIFIED: [&str; 8] = [
    "Torus",
    "Dome",
    "Hemisphere",
    "QuarterHemisphere",
    "Pipe90",
    "Pipe180",
    "Trim90In",
    "Trim90Out",
];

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
        "Dome" => dome(),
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

/// Builds a hollow half ball from rings with a lid on top. They leave its inside
/// free up to the lid.
fn dome() -> Vec<Part> {
    let lid = KOVAAKS.map_meshes.dome_rings[KOVAAKS.map_meshes.dome_rings.len() - 1];
    let mut parts: Vec<_> = KOVAAKS
        .map_meshes
        .dome_rings
        .windows(2)
        .map(|ring| {
            let radius = (1.0 - ring[0]).sqrt();
            let hole = (lid - ring[0]).sqrt();
            let shape = Shape::Tube(hole / radius);
            Part::round(shape, radius, ring[0].sqrt(), ring[1].sqrt())
        })
        .collect();
    let radius = (1.0 - lid).sqrt();
    parts.push(Part::round(Shape::Cylinder, radius, lid.sqrt(), 1.0));
    parts
}

/// Builds some eighths of a half ball that lies on its flat side.
fn half_ball(eighths: u32) -> Part {
    let circle = |height: f64| {
        (0..=eighths).map(move |side| {
            let (sin, cos) = (TAU * f64::from(side) / 8.0).sin_cos();
            let radius = (1.0 - height * height).sqrt();
            Point::new(radius * cos, radius * sin, height)
        })
    };
    let ends = [Point::default(), Point::new(0.0, 0.0, 1.0)];
    let points = circle(0.0).chain(circle(0.5_f64.sqrt())).chain(ends);
    Part::convex(&points.collect::<Vec<_>>())
}
