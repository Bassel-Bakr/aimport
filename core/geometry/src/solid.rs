//! Something solid or visible, and its shape.

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, TAU};

use super::space::{Point, Rotation};

/// Number of flat sides that stand for a full circle.
const CIRCLE_SIDES: usize = 16;

/// Number of flat sides that stand for a quarter of a large circle.
const QUARTER_SIDES: usize = 8;

/// A solid shape. Each [`Shape`] fills a box around the origin that is 1 long
/// in every direction, which is stretched to the size and then turned.
#[derive(Debug, Clone, PartialEq)]
pub struct Solid {
    /// Its shape.
    pub shape: Shape,
    /// Middle of its box.
    pub position: Point,
    /// How it is turned.
    pub rotation: Rotation,
    /// Length of its box in each direction before the turn, more than 0.
    pub size: Point,
    /// What it stops.
    pub surface: Surface,
}

/// Shape of a solid within a box from -0.5 to 0.5.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// The whole box.
    Box,
    /// The smallest convex body around some points.
    Convex(Vec<Point>),
    /// A round pillar that stands upright.
    Cylinder,
    /// A round wall that stands upright, with the share of its width that is
    /// empty.
    Tube(f64),
    /// A cone that stands on its base.
    Cone,
    /// A ball.
    Ball,
    /// A quarter of an upright pillar of radius 1, with its axis at the lowest
    /// distances forward and to the right.
    Quarter,
    /// What is left of the box without a quarter of a pillar. The axis of that
    /// one is at the highest distances forward and to the right.
    Cove,
}

/// What a solid stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    /// Characters, shots and looks.
    Wall,
    /// Characters and shots, but nobody sees it.
    Glass,
    /// Only characters.
    CharacterClip,
    /// Only shots.
    ShotClip,
    /// Only looks, so everybody sees it and nothing hits it.
    Scenery,
}

impl Shape {
    /// Tells whether the shape stays the same if it is mirrored along any of its directions.
    pub(crate) fn is_even(&self) -> bool {
        matches!(
            self,
            Self::Box | Self::Cylinder | Self::Tube(_) | Self::Ball
        )
    }

    /// Returns the corners of convex bodies that fill the shape together. Round
    /// sides are flat between points on the circle.
    fn bodies(&self) -> Vec<Vec<Point>> {
        let circle = |radius: f64, side: usize| {
            let (sin, cos) = (TAU * side as f64 / CIRCLE_SIDES as f64).sin_cos();
            (radius * cos, radius * sin)
        };
        match self {
            Self::Box => vec![prism(&[(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)])],
            Self::Convex(corners) => vec![corners.clone()],
            Self::Cylinder => {
                let outline: Vec<_> = (0..CIRCLE_SIDES).map(|side| circle(0.5, side)).collect();
                vec![prism(&outline)]
            }
            Self::Tube(inner) => (0..CIRCLE_SIDES)
                .map(|side| {
                    let edge = |radius, side| circle(radius, side);
                    let inner = inner / 2.0;
                    prism(&[
                        edge(inner, side),
                        edge(0.5, side),
                        edge(0.5, side + 1),
                        edge(inner, side + 1),
                    ])
                })
                .collect(),
            Self::Cone => {
                let base = (0..CIRCLE_SIDES).map(|side| circle(0.5, side));
                let base = base.map(|(x, y)| Point::new(x, y, -0.5));
                vec![base.chain([Point::new(0.0, 0.0, 0.5)]).collect()]
            }
            Self::Ball => vec![ball()],
            Self::Quarter => {
                let arc = (0..=QUARTER_SIDES).map(arc);
                let arc = arc.map(|(x, y)| (x - 0.5, y - 0.5));
                vec![prism(&arc.chain([(-0.5, -0.5)]).collect::<Vec<_>>())]
            }
            Self::Cove => (0..QUARTER_SIDES)
                .map(|side| {
                    let [one, other] = [side, side + 1].map(|side| {
                        let (x, y) = arc(side);
                        (0.5 - x, 0.5 - y)
                    });
                    prism(&[(-0.5, -0.5), one, other])
                })
                .collect(),
        }
    }
}

/// Returns a point on the first quarter of a circle of radius 1.
fn arc(side: usize) -> (f64, f64) {
    let (sin, cos) = (FRAC_PI_2 * side as f64 / QUARTER_SIDES as f64).sin_cos();
    (cos, sin)
}

/// Returns the corners of an upright body with the same outline everywhere.
fn prism(outline: &[(f64, f64)]) -> Vec<Point> {
    let ends = [-0.5, 0.5].into_iter();
    ends.flat_map(|z| outline.iter().map(move |(x, y)| Point::new(*x, *y, z)))
        .collect()
}

/// Returns points on a ball: both poles, the equator and a circle between it
/// and each pole.
fn ball() -> Vec<Point> {
    let mut points = vec![Point::new(0.0, 0.0, -0.5), Point::new(0.0, 0.0, 0.5)];
    for height in [-FRAC_PI_4, 0.0, FRAC_PI_4] {
        for side in 0..8 {
            let (sin, cos) = (FRAC_PI_4 * f64::from(side)).sin_cos();
            let radius = height.cos() / 2.0;
            let up = height.sin() / 2.0;
            points.push(Point::new(radius * cos, radius * sin, up));
        }
    }
    points
}

impl Solid {
    /// Returns where a point of the shape's box is in the map.
    pub fn place(&self, point: Point) -> Point {
        self.position + self.rotation.apply(point.scaled(self.size))
    }

    /// Returns the corners in the map of convex bodies that fill the solid
    /// together.
    pub fn bodies(&self) -> Vec<Vec<Point>> {
        let bodies = self.shape.bodies().into_iter();
        bodies
            .map(|corners| corners.into_iter().map(|c| self.place(c)).collect())
            .collect()
    }
}

impl Surface {
    /// Tells whether characters cannot pass.
    pub fn stops_characters(self) -> bool {
        !matches!(self, Self::ShotClip | Self::Scenery)
    }

    /// Tells whether shots cannot pass.
    pub fn stops_shots(self) -> bool {
        !matches!(self, Self::CharacterClip | Self::Scenery)
    }
}
