//! The shapes of the meshes that brushes have. Their corners are measured in
//! the game's own files, where a brush with the scale 1 is mostly 100 cm long.
//!
//! The origin of a mesh is where the brush is placed. It may be in a corner, in
//! the middle of the base or in the middle of the mesh.

use std::f64::consts::TAU;

use crate::model::map::{Shape, Solid, Surface};
use crate::model::space::{Point, Rotation, bounds};

/// Length in centimetres of most meshes.
const LENGTH: f64 = 100.0;

/// Smallest length of a solid. Some brushes are flat.
const THINNEST: f64 = 1.0;

/// Number of steps of every staircase.
const STEPS: u32 = 6;

/// Share of a tube's width that is empty.
const TUBE_HOLE: f64 = 0.6;

/// Share of a ring's width that is empty.
const TORUS_HOLE: f64 = 0.5;

/// Meshes that are built from simpler shapes which are not quite the same.
const SIMPLIFIED: [&str; 4] = ["Torus", "Dome", "Hemisphere", "QuarterHemisphere"];

/// Squares of the heights at which the rings that stand for a dome start, with
/// the lid at last. They are close enough to leave no gaps.
const DOME_RINGS: [f64; 5] = [0.0, 0.18, 0.36, 0.54, 0.72];

/// Square of the radius of a dome's inside.
const DOME_INSIDE: f64 = 0.81;

/// A simple part of a mesh, in lengths of 100 cm.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Part {
    /// Its shape.
    shape: Shape,
    /// Corner with the lowest distances.
    low: Point,
    /// Corner with the highest distances.
    high: Point,
    /// Which axis of the mesh each axis of the shape is.
    axes: [usize; 3],
}

/// Where a brush is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Placement {
    /// Where the origin of its mesh is.
    pub position: Point,
    /// How it is turned.
    pub rotation: Rotation,
    /// How much longer than the mesh it is in each direction.
    pub scale: Point,
}

impl Part {
    /// Builds a part whose shape is not turned.
    fn new(shape: Shape, low: [f64; 3], high: [f64; 3]) -> Self {
        Self {
            shape,
            low: low.into(),
            high: high.into(),
            axes: [0, 1, 2],
        }
    }

    /// Builds a round part that stands in the middle between two heights.
    fn round(shape: Shape, radius: f64, bottom: f64, top: f64) -> Self {
        Self::new(shape, [-radius, -radius, bottom], [radius, radius, top])
    }

    /// Builds the smallest convex body around some points.
    pub fn convex(corners: &[Point]) -> Self {
        let (low, high) = bounds(corners);
        let middle = (low + high) * 0.5;
        let share = |length: f64| if length > 0.0 { 1.0 / length } else { 0.0 };
        let shares = Point::from((high - low).axes().map(share));
        let corners = corners
            .iter()
            .map(|corner| (*corner - middle).scaled(shares));
        let shape = Shape::Convex(corners.collect());
        Self::new(shape, low.axes(), high.axes())
    }

    /// Builds a convex body with the same outline everywhere along one axis. The
    /// outline has the distances along the two others, in their order.
    fn extruded(axis: usize, outline: &[[f64; 2]]) -> Self {
        let corners = [0.0, 1.0].into_iter().flat_map(|end| {
            outline.iter().map(move |[one, other]| {
                Point::from(match axis {
                    0 => [end, *one, *other],
                    1 => [*one, end, *other],
                    _ => [*one, *other, end],
                })
            })
        });
        Self::convex(&corners.collect::<Vec<_>>())
    }

    /// Turns the shape in the same box.
    fn turned(self, axes: [usize; 3]) -> Self {
        Self { axes, ..self }
    }

    /// Places the part in a map.
    pub fn place(&self, brush: &Placement, surface: Surface) -> Solid {
        let scale = brush.scale * LENGTH;
        let middle = (self.low + self.high) * 0.5;
        let lengths = (self.high - self.low).scaled(scale).axes();
        let axes = self.axes.map(|axis| Rotation::default().axes()[axis]);
        Solid {
            shape: self.shape.clone(),
            position: brush.position + brush.rotation.apply(middle.scaled(scale)),
            rotation: brush.rotation.after(Rotation::from_axes(axes)),
            size: Point::from(self.axes.map(|axis| lengths[axis].max(THINNEST))),
            surface,
        }
    }
}

/// Tells whether the parts of a mesh are not quite the same as the mesh.
pub(super) fn is_simplified(mesh: &str) -> bool {
    SIMPLIFIED.contains(&mesh)
}

/// Returns the parts of a mesh, or nothing if its shape is not known.
pub(super) fn parts(mesh: &str) -> Option<Vec<Part>> {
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
            vec![Part::new(Shape::Cylinder, low, high).turned([2, 0, 1])]
        }
        "Concave" => vec![full(Shape::Cove)],
        "RampConcave" => vec![full(Shape::Cove).turned([1, 2, 0])],
        "RampConvex" => vec![full(Shape::Quarter).turned([1, 2, 0])],
        "NarrowCapsule" => capsule(0.25),
        "WideCapsule" => capsule(0.5),
        "Dome" => dome(),
        "Hemisphere" => vec![half_ball(8)],
        "QuarterHemisphere" => vec![half_ball(2)],
        "StairsA" => steps(|low, high| Part::new(Shape::Box, [0.0, low, low], [1.0, 1.0, high])),
        "StairsB" => steps(|low, high| Part::extruded(0, &[[low, low], [low, high], [high, high]])),
        "StairsConvex" => steps(|low, high| {
            let radius = 1.0 - low;
            Part::new(Shape::Quarter, [0.0, 0.0, low], [radius, radius, high])
        }),
        _ => vec![wedge(mesh).or_else(|| corner(mesh))?],
    })
}

/// Returns a mesh that has the same outline everywhere.
fn wedge(mesh: &str) -> Option<Part> {
    let (axis, outline): (_, &[_]) = match mesh {
        "Ramp" => (0, &[[0.0, 0.0], [0.0, 1.0], [1.0, 0.0]]),
        "HalfRamp" => (0, &[[0.0, 0.0], [0.0, 1.0], [0.5, 1.0], [1.0, 0.0]]),
        "DiagonalRamp" => (0, &[[0.0, 1.0], [0.5, 0.0], [0.5, 1.0], [1.0, 0.0]]),
        "DoubleRamp" => (1, &[[-0.5, 0.0], [0.5, 0.0], [0.0, 1.0]]),
        "Trim" => (
            0,
            &[[0.0, 0.0], [0.5, 0.0], [0.5, 0.25], [0.25, 0.5], [0.0, 0.5]],
        ),
        "WedgeA" => (2, &[[-0.5, 0.0], [0.5, 0.0], [0.0, 1.0]]),
        "WedgeB" => (2, &[[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]),
        _ => return None,
    };
    Some(Part::extruded(axis, outline))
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

/// Tests for the shapes of the meshes.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::map::Map;

    /// A point as shares of the brush's lengths from its origin, and the heights
    /// between which the mesh is there.
    type Heights = ([f64; 2], [f64; 2]);

    /// Heights of nothing.
    const NONE: [f64; 2] = [0.0, 0.0];

    /// Some points of each mesh, which would differ if it were mirrored, turned
    /// or moved.
    const MESHES: [(&str, [Heights; 2]); 33] = [
        ("Cube", [([0.9, 0.1], [0.0, 1.0]), ([-0.1, 0.5], NONE)]),
        (
            "Ramp",
            [([0.5, 0.25], [0.0, 0.75]), ([0.5, 0.9], [0.0, 0.1])],
        ),
        (
            "HalfRamp",
            [([0.5, 0.4], [0.0, 1.0]), ([0.5, 0.75], [0.0, 0.5])],
        ),
        (
            "DiagonalRamp",
            [([0.5, 0.25], [0.5, 1.0]), ([0.5, 0.75], [0.0, 0.5])],
        ),
        (
            "DoubleRamp",
            [([0.25, 0.9], [0.0, 0.5]), ([-0.4, 0.1], [0.0, 0.2])],
        ),
        (
            "Trim",
            [([0.5, 0.2], [0.0, 0.5]), ([0.5, 0.4], [0.0, 0.35])],
        ),
        ("WedgeA", [([0.3, 0.1], [0.0, 1.0]), ([0.3, 0.9], NONE)]),
        ("WedgeB", [([0.6, 0.2], [0.0, 1.0]), ([0.6, 0.6], NONE)]),
        ("WedgeC", [([0.0, 0.5], [0.0, 0.5]), ([0.4, 0.2], NONE)]),
        ("WedgeD", [([0.1, 0.5], [0.0, 0.5]), ([0.8, 0.2], NONE)]),
        (
            "WedgeE",
            [([0.2, 0.5], [0.0, 0.5]), ([0.9, 0.2], [0.0, 0.1])],
        ),
        (
            "CornerA",
            [([0.2, 0.2], [0.0, 1.0]), ([0.75, 0.75], [0.0, 0.5])],
        ),
        (
            "CornerB",
            [([0.2, 0.5], [0.0, 0.5]), ([0.9, 0.2], [0.0, 0.1])],
        ),
        (
            "HalfDiagonalRamp",
            [([0.25, 0.25], [0.5, 1.0]), ([0.75, 0.75], [0.0, 0.5])],
        ),
        (
            "QuadPyramid",
            [([0.0, 0.25], [0.0, 0.5]), ([0.0, 0.0], [0.0, 1.0])],
        ),
        (
            "TruncatedPyramid",
            [([0.2, 0.0], [0.0, 1.0]), ([0.0, 0.375], [0.0, 0.5])],
        ),
        (
            "TriPyramid",
            [([0.166, 0.0], [0.0, 0.5]), ([-0.3, 0.4], NONE)],
        ),
        ("Cylinder", [([0.0, 0.0], [0.0, 1.0]), ([0.45, 0.45], NONE)]),
        ("Tube", [([0.2, 0.0], NONE), ([0.0, -0.4], [0.0, 1.0])]),
        (
            "Cone",
            [([0.25, 0.0], [0.0, 0.5]), ([0.0, -0.4], [0.0, 0.2])],
        ),
        ("Sphere", [([0.0, 0.0], [-0.5, 0.5]), ([0.45, 0.45], NONE)]),
        ("Torus", [([0.0, 0.0], NONE), ([0.4, 0.0], [-0.125, 0.125])]),
        (
            "Pipe",
            [([0.0, 0.45], [-0.125, 0.125]), ([0.0, -0.05], NONE)],
        ),
        ("Concave", [([0.1, 0.1], [0.0, 1.0]), ([0.6, 0.6], NONE)]),
        (
            "RampConcave",
            [([0.9, 0.2], [0.0, 0.4]), ([0.1, 0.8], [0.0, 0.02])],
        ),
        (
            "RampConvex",
            [([0.9, 0.6], [0.0, 0.8]), ([0.1, 0.8], [0.0, 0.6])],
        ),
        (
            "NarrowCapsule",
            [([0.0, 0.0], [-0.5, 0.5]), ([0.3, 0.0], NONE)],
        ),
        (
            "WideCapsule",
            [([0.0, 0.0], [-0.5, 0.5]), ([0.45, 0.45], NONE)],
        ),
        (
            "Dome",
            [([0.0, 0.0], [0.849, 1.0]), ([0.0, 0.95], [0.0, 0.424])],
        ),
        (
            "Hemisphere",
            [([0.0, 0.0], [0.0, 1.0]), ([-0.7, 0.0], [0.0, 0.707])],
        ),
        (
            "QuarterHemisphere",
            [([0.1, 0.05], [0.0, 0.95]), ([-0.1, 0.1], NONE)],
        ),
        (
            "StairsA",
            [([0.5, 0.1], [0.0, 0.167]), ([0.5, 0.9], [0.0, 1.0])],
        ),
        (
            "StairsB",
            [([0.5, 0.25], [0.25, 0.333]), ([0.5, 0.95], [0.95, 1.0])],
        ),
    ];

    /// Places a mesh with another length along each axis.
    fn place(mesh: &str, rotation: Rotation) -> Map {
        let brush = Placement {
            position: Point::new(1000.0, 2000.0, 300.0),
            rotation,
            scale: Point::new(2.0, 4.0, 1.0),
        };
        let parts = parts(mesh).expect("the mesh is known");
        let solids = parts.iter().map(|part| part.place(&brush, Surface::Wall));
        Map {
            solids: solids.collect(),
            ..Map::default()
        }
    }

    /// Meshes have their slopes and round sides where the game has them, with
    /// the pivot in the right place.
    #[test]
    fn meshes_have_the_right_shape() {
        for (mesh, points) in MESHES {
            let obstacles = place(mesh, Rotation::default()).obstacles();
            for ([x, y], expected) in points {
                let column = obstacles.column(1000.0 + 200.0 * x, 2000.0 + 400.0 * y);
                let found = column.first().map_or(NONE, |found| {
                    [found.min, found.max].map(|height| (height - 300.0) / 100.0)
                });
                let is_near = (0..2).all(|end| (found[end] - expected[end]).abs() < 0.03);
                assert!(is_near, "{mesh} at {x} {y}: {found:?}");
            }
        }
    }

    /// The steps of a round staircase get smaller, and other meshes are unknown.
    #[test]
    fn round_stairs_are_known() {
        let obstacles = place("StairsConvex", Rotation::default()).obstacles();
        let top = |x, y| {
            obstacles
                .column(x, y)
                .first()
                .map(|found| found.max.round())
        };
        assert_eq!(top(1180.0, 2040.0), Some(317.0));
        assert_eq!(top(1010.0, 2020.0), Some(400.0));
        assert_eq!(parts("SomethingElse"), None);
    }

    /// A turned brush turns about the origin of its mesh, not about its middle.
    #[test]
    fn brushes_turn_about_their_origin() {
        let turned = Rotation::from_degrees(0.0, 0.0, 90.0);
        let obstacles = place("Cube", turned).obstacles();
        assert_eq!(obstacles.column(700.0, 2150.0).len(), 1);
        assert_eq!(obstacles.column(1100.0, 2150.0).len(), 0);
        assert_eq!(obstacles.column(700.0, 1950.0).len(), 0);
    }

    /// Flat brushes get a little thickness.
    #[test]
    fn flat_brushes_are_solid() {
        let brush = Placement {
            position: Point::default(),
            rotation: Rotation::default(),
            scale: Point::new(1.0, 0.0, 2.0),
        };
        let solid = parts("Cube").expect("a cube is known")[0].place(&brush, Surface::Wall);
        assert_eq!(solid.size, Point::new(100.0, 1.0, 200.0));
    }
}
