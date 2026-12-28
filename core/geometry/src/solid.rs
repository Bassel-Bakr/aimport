//! Something solid or visible, and its shape.

use crate::GEOMETRY;
use std::f64::consts::{FRAC_PI_2, TAU};

use super::space::{Point, Rotation};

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
    /// The upper half of a hollow ball, with the share of its width that is empty.
    Dome(f64),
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
            let (sin, cos) = (TAU * side as f64 / GEOMETRY.solid.circle_sides as f64).sin_cos();
            (radius * cos, radius * sin)
        };
        match self {
            Self::Box => vec![prism(&[(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)])],
            Self::Convex(corners) => vec![corners.clone()],
            Self::Cylinder => {
                let outline: Vec<_> = (0..GEOMETRY.solid.circle_sides)
                    .map(|side| circle(0.5, side))
                    .collect();
                vec![prism(&outline)]
            }
            Self::Tube(inner) => (0..GEOMETRY.solid.circle_sides)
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
            Self::Dome(inner) => {
                let mut pieces = dome(*inner);
                pieces.truncate(pieces.len() - GEOMETRY.solid.circle_sides);
                pieces.push(lid(*inner));
                pieces
            }
            Self::Cone => {
                let base = (0..GEOMETRY.solid.circle_sides).map(|side| circle(0.5, side));
                let base = base.map(|(x, y)| Point::new(x, y, -0.5));
                vec![base.chain([Point::new(0.0, 0.0, 0.5)]).collect()]
            }
            Self::Ball => ball(),
            Self::Quarter => {
                let arc = (0..=GEOMETRY.solid.quarter_sides).map(arc);
                let arc = arc.map(|(x, y)| (x - 0.5, y - 0.5));
                vec![prism(&arc.chain([(-0.5, -0.5)]).collect::<Vec<_>>())]
            }
            Self::Cove => (0..GEOMETRY.solid.quarter_sides)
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
    let (sin, cos) = (FRAC_PI_2 * side as f64 / GEOMETRY.solid.quarter_sides as f64).sin_cos();
    (cos, sin)
}

/// Returns a corner of a hollow half ball with a radius from 0 to 1. The rings are counted from the flat side to the top.
fn on_dome(radius: f64, ring: usize, side: usize) -> Point {
    let [rings, sides] = [GEOMETRY.solid.dome_rings, GEOMETRY.solid.circle_sides];
    let (up, out) = (FRAC_PI_2 * ring as f64 / rings as f64).sin_cos();
    let (sin, cos) = (TAU * side as f64 / sides as f64).sin_cos();
    let out = radius * out / 2.0;
    Point::new(out * cos, out * sin, radius * up - 0.5)
}

/// Returns the corners of the pieces of a hollow half ball, ring by ring. Each is flat outside and inside. Those of the uppermost
/// ring meet at the top.
fn dome(inner: f64) -> Vec<Vec<Point>> {
    let [rings, sides] = [GEOMETRY.solid.dome_rings, GEOMETRY.solid.circle_sides];
    let piece = |ring: usize, side: usize| {
        let ends = if ring + 1 == rings { 1 } else { 2 };
        let shell = |radius: f64| {
            let lower = [side, side + 1].map(|side| on_dome(radius, ring, side));
            let upper = (side..side + ends).map(move |side| on_dome(radius, ring + 1, side));
            lower.into_iter().chain(upper)
        };
        shell(inner).chain(shell(1.0)).collect()
    };
    let all = (0..rings).flat_map(|ring| (0..sides).map(move |side| (ring, side)));
    all.map(|(ring, side)| piece(ring, side)).collect()
}

/// Returns the corners of the uppermost ring of a hollow half ball as a single body, which is flat inside, so that it has no
/// seam in its middle.
fn lid(inner: f64) -> Vec<Point> {
    let ring = GEOMETRY.solid.dome_rings - 1;
    let sides = 0..GEOMETRY.solid.circle_sides;
    let corners = sides.flat_map(|side| {
        let below = Point {
            z: inner - 0.5,
            ..on_dome(inner, ring, side)
        };
        [below, on_dome(1.0, ring, side)]
    });
    corners.chain([Point::new(0.0, 0.0, 0.5)]).collect()
}

/// Returns the corners of an upright body with the same outline everywhere.
fn prism(outline: &[(f64, f64)]) -> Vec<Point> {
    let ends = [-0.5, 0.5].into_iter();
    ends.flat_map(|z| outline.iter().map(move |(x, y)| Point::new(*x, *y, z)))
        .collect()
}

/// Returns the corners of the slices of a ball from the lowest to the uppermost. Their sides outside are those of two domes.
fn ball() -> Vec<Vec<Point>> {
    let [rings, sides] = [GEOMETRY.solid.dome_rings, GEOMETRY.solid.circle_sides];
    let level = |ring: usize| {
        let (up, out) = (FRAC_PI_2 * (ring as f64 / rings as f64 - 1.0)).sin_cos();
        let is_pole = ring.is_multiple_of(2 * rings);
        let (count, out) = if is_pole {
            (1, 0.0)
        } else {
            (sides, out / 2.0)
        };
        (0..count).map(move |side| {
            let (sin, cos) = (TAU * side as f64 / sides as f64).sin_cos();
            Point::new(out * cos, out * sin, up / 2.0)
        })
    };
    let slices = (0..2 * rings).map(|ring| level(ring).chain(level(ring + 1)).collect());
    slices.collect()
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

    /// Returns the same for a round wall or a dome, but only with bodies that have four corners or less on each side.
    pub fn plates(&self) -> Vec<Vec<Point>> {
        let Shape::Dome(inner) = self.shape else {
            return self.bodies();
        };
        let plates = dome(inner).into_iter();
        plates
            .map(|corners| corners.into_iter().map(|c| self.place(c)).collect())
            .collect()
    }
}

impl Surface {
    /// Tells whether characters cannot pass.
    pub fn stops_characters(self) -> bool {
        !matches!(self, Self::ShotClip | Self::Scenery)
    }

    /// Tells whether nothing at all can pass, like a wall of the map itself.
    pub fn is_solid(self) -> bool {
        matches!(self, Self::Wall | Self::Glass)
    }

    /// Tells whether shots cannot pass.
    pub fn stops_shots(self) -> bool {
        !matches!(self, Self::CharacterClip | Self::Scenery)
    }
}
