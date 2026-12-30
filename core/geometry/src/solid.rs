//! Something solid or visible, and its shape.

use crate::GEOMETRY;
use crate::maths::Maths;
use std::f64::consts::{FRAC_PI_2, TAU};

use super::space::{Face, Point, Rims, Rotation};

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
    /// The same with this many flat sides, for a mesh that has not as many as others.
    Pillar(usize),
    /// A round wall that stands upright, with the share of its width that is
    /// empty.
    Tube(f64),
    /// The upper half of a hollow ball, with the share of its width that is empty.
    Dome(f64),
    /// A cone that stands on its base.
    Cone,
    /// A round pillar whose upper side slopes down from its edge to its middle, with the share of its height that is left there.
    Bowl(f64),
    /// A ball.
    Ball,
    /// A quarter of an upright pillar of radius 1, with its axis at the lowest
    /// distances forward and to the right.
    Quarter,
    /// What is left of the box without a quarter of a pillar. The axis of that
    /// one is at the highest distances forward and to the right.
    Cove,
}

/// A convex body that fills a part of a solid.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    /// Its corners.
    pub corners: Vec<Point>,
    /// Which of them each of its sides has, as far as its shape tells that.
    pub rims: Rims,
}

impl From<Vec<Point>> for Piece {
    /// Takes the corners of a body whose sides nobody knows yet.
    fn from(corners: Vec<Point>) -> Self {
        Self {
            corners,
            rims: Rims::default(),
        }
    }
}

impl Piece {
    /// Returns its flat sides.
    pub fn faces(&self) -> Vec<Face> {
        self.rims.faces(&self.corners)
    }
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
    /// Tells whether the shape stays the same if it is mirrored along any of its directions, or only stands on its head then.
    pub(crate) fn is_even(&self) -> bool {
        self.stands()
            || matches!(
                self,
                Self::Box | Self::Cylinder | Self::Pillar(_) | Self::Tube(_) | Self::Ball
            )
    }

    /// Tells whether it is another one if something mirrors it in its height, but the same one along both other directions.
    pub(crate) fn stands(&self) -> bool {
        matches!(self, Self::Bowl(_) | Self::Cone | Self::Dome(_))
    }

    /// Returns convex bodies that fill the shape together. Round sides are flat between points on the circle.
    fn pieces(&self) -> Vec<Piece> {
        let sides = GEOMETRY.solid.circle_sides;
        let circle = |radius, side| on_circle(radius, side, sides);
        match self {
            Self::Box => vec![prism(&[(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)])],
            Self::Convex(corners) => vec![corners.clone().into()],
            Self::Cylinder => Self::Pillar(sides).pieces(),
            Self::Pillar(sides) => vec![turned(&[[0.5, -0.5], [0.5, 0.5]], *sides)],
            Self::Tube(inner) => (0..sides)
                .map(|side| {
                    let inner = inner / 2.0;
                    prism(&[
                        circle(inner, side),
                        circle(0.5, side),
                        circle(0.5, side + 1),
                        circle(inner, side + 1),
                    ])
                })
                .collect(),
            Self::Dome(inner) => {
                let mut plates = dome(*inner);
                plates.truncate(plates.len() - sides);
                let plates = plates.into_iter().map(Piece::from);
                plates.chain([turned(&lid(*inner), sides)]).collect()
            }
            Self::Cone => {
                let rings = [[0.5, -0.5], [0.0, 0.5]];
                vec![turned(&rings, GEOMETRY.solid.cone_sides)]
            }
            Self::Bowl(left) => (0..sides)
                .map(|side| {
                    let [one, other] = [side, side + 1].map(|side| circle(0.5, side));
                    let edge = [one, other]
                        .into_iter()
                        .flat_map(|(x, y)| [-0.5, 0.5].map(|z| Point::new(x, y, z)));
                    edge.chain([-0.5, left - 0.5].map(|z| Point::new(0.0, 0.0, z)))
                        .collect::<Vec<_>>()
                        .into()
                })
                .collect(),
            Self::Ball => vec![turned(&ball(), sides)],
            Self::Quarter => {
                let arc = quarter(GEOMETRY.solid.quarter_sides).map(|(x, y)| (x - 0.5, y - 0.5));
                vec![prism(&arc.chain([(-0.5, -0.5)]).collect::<Vec<_>>())]
            }
            Self::Cove => {
                let arc: Vec<_> = quarter(GEOMETRY.solid.quarter_sides)
                    .map(|(x, y)| (0.5 - x, 0.5 - y))
                    .collect();
                arc.windows(2)
                    .map(|ends| prism(&[(-0.5, -0.5), ends[0], ends[1]]))
                    .collect()
            }
        }
    }
}

/// Returns the corners of the first quarter of a circle of radius 1 that has so many sides.
pub(crate) fn quarter(sides: usize) -> impl DoubleEndedIterator<Item = (f64, f64)> {
    (0..=sides).map(move |side| {
        let (sin, cos) = (FRAC_PI_2 * side as f64 / sides as f64).sine_cosine();
        (cos, sin)
    })
}

/// Returns the corner at a side of a circle around the origin that has so many sides.
fn on_circle(radius: f64, side: usize, sides: usize) -> (f64, f64) {
    let (sin, cos) = (TAU * side as f64 / sides as f64).sine_cosine();
    (radius * cos, radius * sin)
}

/// Returns the convex body between some level rings around the axis up, from the lowest to the uppermost. Each has the same number of corners, a
/// radius and a height, and one without a radius is a single corner. All sides between two rings and at both ends are known by that. Nobody could
/// find those at the top of a flat dome by their corners, because these miss the side beside them by less than rounding may.
fn turned(rings: &[[f64; 2]], sides: usize) -> Piece {
    let count = |radius: f64| if radius > 0.0 { sides } else { 1 };
    let corners = rings.iter().flat_map(|&[radius, height]| {
        (0..count(radius)).map(move |side| {
            let (x, y) = on_circle(radius, side, sides);
            Point::new(x, y, height)
        })
    });
    let levels = rings.iter().scan(0, |next, [radius, _]| {
        let first = *next;
        *next += count(*radius);
        Some(first..*next)
    });
    let levels: Vec<_> = levels.collect();
    let around = levels.windows(2).flat_map(|pair| {
        let number = |level: usize, side: usize| pair[level].start + side % pair[level].len();
        (0..sides).map(move |side| {
            let [low, high] = [0, 1].map(|level| [side, side + 1].map(|side| number(level, side)));
            let mut own = vec![low[0], low[1], high[1], high[0]];
            own.dedup();
            own
        })
    });
    let bottom = levels.first().cloned().unwrap_or_default().rev().collect();
    let top = levels.last().cloned().unwrap_or_default().collect();
    let ends = [bottom, top]
        .into_iter()
        .filter(|own: &Vec<usize>| own.len() > 1);
    Piece {
        rims: Rims::new(around.chain(ends)),
        corners: corners.collect(),
    }
}

/// Returns a corner of a hollow half ball with a radius from 0 to 1. The rings are counted from the flat side to the top.
fn on_dome(radius: f64, ring: usize, side: usize) -> Point {
    let [rings, sides] = [GEOMETRY.solid.dome_rings, GEOMETRY.solid.circle_sides];
    let (up, out) = (FRAC_PI_2 * ring as f64 / rings as f64).sine_cosine();
    let (x, y) = on_circle(radius * out / 2.0, side, sides);
    Point::new(x, y, radius * up - 0.5)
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

/// Returns the rings of the uppermost part of a hollow half ball as a single body, which is flat inside, so that it has no
/// seam in its middle.
fn lid(inner: f64) -> [[f64; 2]; 3] {
    let rings = GEOMETRY.solid.dome_rings;
    let (up, out) = (FRAC_PI_2 * (rings - 1) as f64 / rings as f64).sine_cosine();
    [
        [inner * out / 2.0, inner - 0.5],
        [out / 2.0, up - 0.5],
        [0.0, 0.5],
    ]
}

/// Returns an upright body with the same outline everywhere.
fn prism(outline: &[(f64, f64)]) -> Piece {
    let ends = [-0.5, 0.5].into_iter();
    ends.flat_map(|z| outline.iter().map(move |(x, y)| Point::new(*x, *y, z)))
        .collect::<Vec<_>>()
        .into()
}

/// Returns the rings of a ball. Its sides are those of two domes. As it is a single body, there is no seam on which somebody could get stuck.
fn ball() -> Vec<[f64; 2]> {
    let rings = GEOMETRY.solid.dome_rings;
    let ring = |ring: usize| {
        let (up, out) = (FRAC_PI_2 * (ring as f64 / rings as f64 - 1.0)).sine_cosine();
        let is_pole = ring.is_multiple_of(2 * rings);
        [if is_pole { 0.0 } else { out / 2.0 }, up / 2.0]
    };
    (0..=2 * rings).map(ring).collect()
}

impl Solid {
    /// Returns where a point of the shape's box is in the map.
    pub fn place(&self, point: Point) -> Point {
        self.position + self.rotation.apply(point.scaled(self.size))
    }

    /// Returns convex bodies in the map that fill the solid together.
    pub fn pieces(&self) -> Vec<Piece> {
        let mut pieces = self.shape.pieces();
        for corner in pieces.iter_mut().flat_map(|piece| &mut piece.corners) {
            *corner = self.place(*corner);
        }
        pieces
    }

    /// Returns the same solid as a box if it is one: eight corners, of which three are in the directions of its edges from a fourth one, and all others where a box has them. The box stands as upright as it can.
    pub fn as_box(&self) -> Option<Self> {
        if self.shape == Shape::Box {
            return Some(self.clone());
        }
        let bodies = self.bodies();
        let [corners] = &bodies[..] else {
            return None;
        };
        let [first, others @ ..] = &corners[..] else {
            return None;
        };
        let farthest = others.iter().map(|it| (*it - *first).length());
        let near = GEOMETRY.mesh.near * farthest.fold(0.0, f64::max);
        let is_near = |one: Point, other: Point| (one - other).length() <= near;
        let edges = others.iter().map(|corner| *corner - *first);
        let edges: Vec<_> = edges.collect();
        let is_right = |one: Point, other: Point| {
            one.dot(other).abs() <= near * one.length().max(other.length())
        };
        let is_box = |[x, y, z]: [Point; 3]| {
            let rights = is_right(x, y) && is_right(y, z) && is_right(x, z);
            let ends = [Point::default(), x, y, z, x + y, y + z, x + z, x + y + z];
            let ends = ends.map(|end| *first + end);
            let has_all = ends
                .iter()
                .all(|end| corners.iter().any(|it| is_near(*it, *end)));
            let has_no_other = corners
                .iter()
                .all(|it| ends.iter().any(|end| is_near(*it, *end)));
            rights && has_all && has_no_other
        };
        let pairs = edges.iter().enumerate().flat_map(|(index, x)| {
            let rest = edges[index + 1..].iter().enumerate();
            rest.map(move |(next, y)| (index + 1 + next, *x, *y))
        });
        let mut triples = pairs.flat_map(|(index, x, y)| {
            let rest = edges[index + 1..].iter();
            rest.map(move |z| [x, y, *z])
        });
        let mut found = triples.find(|edges| is_box(*edges))?;
        let middle = *first + (found[0] + found[1] + found[2]) * 0.5;
        found.sort_by(|one, other| {
            let [one, other] = [one, other].map(|edge| edge.unit().z.abs());
            one.total_cmp(&other)
        });
        let [x, y, z] = found;
        let up = if z.z < 0.0 { z * -1.0 } else { z };
        Some(Self {
            shape: Shape::Box,
            position: middle,
            rotation: Rotation::standing(x.unit(), up.unit()),
            size: Point::new(x.length(), y.length(), z.length()),
            surface: self.surface,
        })
    }

    /// Returns only the corners of these.
    pub fn bodies(&self) -> Vec<Vec<Point>> {
        let pieces = self.pieces().into_iter();
        pieces.map(|piece| piece.corners).collect()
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

#[cfg(test)]
mod tests;
