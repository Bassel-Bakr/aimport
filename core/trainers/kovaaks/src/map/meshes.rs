//! The shapes of the meshes that brushes have. Their corners are measured in
//! the game's own files, where a brush with the scale 1 is mostly 100 cm long.
//!
//! The origin of a mesh is where the brush is placed. It may be in a corner, in
//! the middle of the base or in the middle of the mesh.

#[cfg(test)]
mod tests;

use std::f64::consts::TAU;

use crate::map::bends;
use geometry::mesh::Axis;
use geometry::mesh::Part;
use geometry::solid::Shape;
use geometry::space::Point;

/// Length in centimetres of most meshes, which the parts are measured in.
pub(crate) const LENGTH: f64 = 100.0;

/// Number of steps of every staircase.
const STEPS: u32 = 6;

/// Share of a tube's width that is empty.
const TUBE_HOLE: f64 = 0.6;

/// Share of a ring's width that is empty.
const TORUS_HOLE: f64 = 0.5;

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

/// Squares of the heights at which the rings that stand for a dome start, with
/// the lid at last. They are close enough to leave no gaps.
const DOME_RINGS: [f64; 5] = [0.0, 0.18, 0.36, 0.54, 0.72];

/// Square of the radius of a dome's inside.
const DOME_INSIDE: f64 = 0.81;

/// Tells whether the parts of a mesh are not quite the same as the mesh.
pub(crate) fn is_simplified(mesh: &str) -> bool {
    SIMPLIFIED.contains(&mesh)
}

/// Returns the parts of a mesh, or nothing if its shape is not known.
pub(crate) fn parts(mesh: &str) -> Option<Vec<Part>> {
    let full = |shape| Part::new(shape, [0.0; 3], [1.0; 3]);
    let pillar = |shape| Part::round(shape, 0.5, 0.0, 1.0);
    Some(match mesh {
        "Cube" => vec![full(Shape::Box)],
        "Cylinder" => vec![pillar(Shape::Cylinder)],
        "Tube" => vec![pillar(Shape::Tube(TUBE_HOLE))],
        "Cone" => vec![pillar(Shape::Cone)],
        "Sphere" => vec![Part::round(Shape::Ball, 0.5, -0.5, 0.5)],
        "Torus" => vec![Part::round(Shape::Tube(TORUS_HOLE), 0.5, -0.125, 0.125)],
        "Pipe" => {
            let (low, high) = ([-0.125, 0.0, -0.125], [0.125, 0.5, 0.125]);
            vec![Part::new(Shape::Cylinder, low, high).turned([Axis::Z, Axis::X, Axis::Y])]
        }
        "Concave" => vec![full(Shape::Cove)],
        "RampConcave" => vec![full(Shape::Cove).turned([Axis::Y, Axis::Z, Axis::X])],
        "RampConvex" => vec![full(Shape::Quarter).turned([Axis::Y, Axis::Z, Axis::X])],
        "NarrowCapsule" => capsule(0.25),
        "WideCapsule" => capsule(0.5),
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
        _ => match wedge(mesh).or_else(|| corner(mesh)) {
            Some(part) => vec![part],
            None => bends::parts(mesh)?,
        },
    })
}

/// Returns a mesh that has the same outline everywhere.
fn wedge(mesh: &str) -> Option<Part> {
    let (axis, outline): (_, &[_]) = match mesh {
        "Ramp" => (Axis::X, &[[0.0, 0.0], [0.0, 1.0], [1.0, 0.0]]),
        "HalfRamp" => (Axis::X, &[[0.0, 0.0], [0.0, 1.0], [0.5, 1.0], [1.0, 0.0]]),
        "DiagonalRamp" => (Axis::X, &[[0.0, 1.0], [0.5, 0.0], [0.5, 1.0], [1.0, 0.0]]),
        "DoubleRamp" => (Axis::Y, &[[-0.5, 0.0], [0.5, 0.0], [0.0, 1.0]]),
        "Trim" => (
            Axis::X,
            &[[0.0, 0.0], [0.5, 0.0], [0.5, 0.25], [0.25, 0.5], [0.0, 0.5]],
        ),
        "WedgeA" => (Axis::Z, &[[-0.5, 0.0], [0.5, 0.0], [0.0, 1.0]]),
        "WedgeB" => (Axis::Z, &[[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]),
        _ => return None,
    };
    Some(Part::extruded(axis, [0.0, 1.0], outline))
}

/// Returns a mesh that is a convex body with other sides.
fn corner(mesh: &str) -> Option<Part> {
    let corners: &[_] = match mesh {
        "WedgeC" => &[
            [-0.5, 1.0, 0.0],
            [0.5, 1.0, 0.0],
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
        ],
        "WedgeD" => &[
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
        ],
        "WedgeE" | "CornerB" => &[
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, 1.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
        ],
        "CornerA" => &[
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 1.0],
            [0.0, 1.0, 1.0],
        ],
        "HalfDiagonalRamp" => &[
            [0.0, 0.0, 1.0],
            [0.0, 0.5, 1.0],
            [0.5, 0.0, 1.0],
            [0.5, 0.5, 0.0],
            [0.5, 0.5, 1.0],
            [0.5, 1.0, 0.0],
            [1.0, 0.5, 0.0],
            [1.0, 1.0, 0.0],
        ],
        "QuadPyramid" => &[
            [-0.5, -0.5, 0.0],
            [0.5, -0.5, 0.0],
            [-0.5, 0.5, 0.0],
            [0.5, 0.5, 0.0],
            [0.0, 0.0, 1.0],
        ],
        "TruncatedPyramid" => &[
            [-0.5, -0.5, 0.0],
            [0.5, -0.5, 0.0],
            [-0.5, 0.5, 0.0],
            [0.5, 0.5, 0.0],
            [-0.25, -0.25, 1.0],
            [0.25, -0.25, 1.0],
            [-0.25, 0.25, 1.0],
            [0.25, 0.25, 1.0],
        ],
        "TriPyramid" => &[
            [-0.668, 0.0, 0.0],
            [0.332, -0.6, 0.0],
            [0.332, 0.6, 0.0],
            [0.0, 0.0, 1.0],
        ],
        _ => return None,
    };
    let corners = corners.iter().map(|corner| Point::from(*corner));
    Some(Part::convex(&corners.collect::<Vec<_>>()))
}

/// Builds a staircase that is 1 high from the bottom and top of each step.
fn steps(step: impl Fn(f64, f64) -> Part) -> Vec<Part> {
    let height = |count| f64::from(count) / f64::from(STEPS);
    (0..STEPS)
        .map(|count| step(height(count), height(count + 1)))
        .collect()
}

/// Builds an upright capsule of height 1 whose round ends are 0.25 high.
fn capsule(radius: f64) -> Vec<Part> {
    vec![
        Part::round(Shape::Cylinder, radius, -0.25, 0.25),
        Part::round(Shape::Ball, radius, -0.5, 0.0),
        Part::round(Shape::Ball, radius, 0.0, 0.5),
    ]
}

/// Builds a hollow half ball from rings with a lid on top. They leave its inside
/// free up to the lid.
fn dome() -> Vec<Part> {
    let mut parts: Vec<_> = DOME_RINGS
        .windows(2)
        .map(|ring| {
            let radius = (1.0 - ring[0]).sqrt();
            let hole = (DOME_INSIDE - ring[0]).sqrt();
            let shape = Shape::Tube(hole / radius);
            Part::round(shape, radius, ring[0].sqrt(), ring[1].sqrt())
        })
        .collect();
    let lid = DOME_RINGS[DOME_RINGS.len() - 1];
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

