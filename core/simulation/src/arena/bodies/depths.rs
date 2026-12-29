//! The way out of a convex body for a ball that begins in it, step by step as the library of shapes looks for it (`PhysX3Common_x64.dll` of
//! KovaaKs, docs/porting-followup.md, C-114). The library takes the first way that is nearly the shortest one, so the order of its steps decides
//! which one that is. Its numbers have 32 bits.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

mod sides;
mod simplex;

use super::meshes::MOST;
use crate::SIMULATION;
use geometry::space::Point;
use physics::PHYSICS;
use physics::obstacles::Hull;
use sides::Sides;
use simplex::{Corner, Simplex};
use std::ops::{Add, Mul, Neg, Sub};

/// A place or a way in numbers of 32 bits.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Spot {
    /// How far it is along the first axis.
    x: f32,
    /// How far it is along the second one.
    y: f32,
    /// How far it is along the last one.
    z: f32,
}

/// A convex body as its own axes see it, and what is left of it if its edges are round.
pub(super) struct Core {
    /// Its corners, as they are before it gets its size.
    corners: [Spot; MOST],
    /// How large it is along each axis.
    size: Spot,
    /// Where each of them is without the round edges.
    left: [Spot; MOST],
    /// How many corners count.
    count: usize,
    /// How round its edges are.
    margin: f32,
    /// The size by which the library decides how close it looks.
    least: f32,
}

/// Returns where a corner is after the three sides that meet there have moved into the body, which are the directions out of them (0x18003ffc0).
fn moved(corner: Spot, sides: [Spot; 3], margin: f32) -> Spot {
    let [one, two, three] = sides;
    let [first, second, third] = sides.map(|side| margin - side.dot(corner));
    let edge = two.cross(three);
    let rest = three * second - two * third;
    (one.cross(rest) - edge * first).shared(edge.dot(one))
}

impl Spot {
    /// Returns the product of the lengths of two ways along each other, summed up as the library does it most of the time.
    fn dot(self, other: Self) -> f32 {
        (self.x * other.x + self.z * other.z) + self.y * other.y
    }

    /// Returns the same, summed up as the library does it for corners and sides.
    fn along(self, other: Self) -> f32 {
        (self.y * other.y + self.z * other.z) + self.x * other.x
    }

    /// Returns the way at a right angle to two others.
    fn cross(self, other: Self) -> Self {
        Self {
            x: self.y * other.z - self.z * other.y,
            y: self.z * other.x - self.x * other.z,
            z: self.x * other.y - self.y * other.x,
        }
    }

    /// Returns it with each part so many times as long.
    fn scaled(self, times: Self) -> Self {
        Self {
            x: self.x * times.x,
            y: self.y * times.y,
            z: self.z * times.z,
        }
    }

    /// Returns it with the length 1.
    fn unit(self) -> Self {
        self.shared(self.dot(self).sqrt())
    }

    /// Returns it divided by a number.
    fn shared(self, number: f32) -> Self {
        Self {
            x: self.x / number,
            y: self.y / number,
            z: self.z / number,
        }
    }
}

impl Add for Spot {
    type Output = Self;

    /// Returns the sum of both.
    fn add(self, other: Self) -> Self {
        Self {
            x: self.x + other.x,
            y: self.y + other.y,
            z: self.z + other.z,
        }
    }
}

impl Sub for Spot {
    type Output = Self;

    /// Returns the way from the other one to this one.
    fn sub(self, other: Self) -> Self {
        Self {
            x: self.x - other.x,
            y: self.y - other.y,
            z: self.z - other.z,
        }
    }
}

impl Mul<f32> for Spot {
    type Output = Self;

    /// Returns it so many times as long.
    fn mul(self, times: f32) -> Self {
        Self {
            x: self.x * times,
            y: self.y * times,
            z: self.z * times,
        }
    }
}

impl Neg for Spot {
    type Output = Self;

    /// Returns the way back.
    fn neg(self) -> Self {
        Self::default() - self
    }
}

impl From<Point> for Spot {
    /// Returns a place in numbers of 32 bits.
    fn from(place: Point) -> Self {
        Self {
            x: place.x as f32,
            y: place.y as f32,
            z: place.z as f32,
        }
    }
}

impl From<Spot> for Point {
    /// Returns a place in numbers of 64 bits.
    fn from(place: Spot) -> Self {
        Self::new(f64::from(place.x), f64::from(place.y), f64::from(place.z))
    }
}

impl Core {
    /// Returns a body with these lengths along its axes. Its edges are round by a share of the shortest half side of the box within it.
    pub fn new(hull: &Hull, lengths: [f64; 3]) -> Self {
        let size = Spot::from(Point::from(lengths));
        let inner = Spot::from(hull.inner).scaled(size);
        let shortest = inner.x.min(inner.y).min(inner.z);
        let part = Spot {
            x: size.x.recip(),
            y: size.y.recip(),
            z: size.z.recip(),
        };
        let mut core = Self {
            corners: [Spot::default(); MOST],
            size,
            left: [Spot::default(); MOST],
            count: hull.corners.len(),
            margin: shortest * PHYSICS.obstacles_cores.round as f32,
            least: shortest * SIMULATION.arena_depths.least as f32,
        };
        for (number, (corner, meets)) in hull.corners.iter().zip(&hull.meets).enumerate() {
            let own = Spot::from(*corner);
            let sides = meets.map(|side| Spot::from(hull.sides[side].normal).scaled(part).unit());
            (core.corners[number], core.left[number]) =
                (own, moved(own.scaled(size), sides, core.margin));
        }
        core
    }

    /// Returns the way from one of its corners to a place (0x180028390).
    fn step(&self, place: Spot, number: usize) -> Spot {
        place - self.corners[number].scaled(self.size)
    }

    /// Returns the number of the corner that is farthest in a direction. The first one counts if several are (0x180028610).
    fn farthest(&self, way: Spot) -> usize {
        let way = way.scaled(self.size);
        let mut best = (0, f32::NEG_INFINITY);
        for (number, corner) in self.corners[..self.count].iter().enumerate() {
            let far = corner.along(way);
            if far > best.1 {
                best = (number, far);
            }
        }
        best.0
    }

    /// Returns the direction out of the body and how deep a ball is in it (0x18003b350). There is no answer if the library finds no side either.
    pub fn way_out(&self, place: Point, radius: f64) -> Option<(Point, f64)> {
        let (place, radius) = (Spot::from(place), radius as f32);
        let near = radius.min(self.least) * SIMULATION.arena_depths.near as f32;
        let (out, depth) = match self.beside(place, near) {
            Ok((out, far)) => (out, radius + self.margin - far),
            Err(simplex) => {
                let (side, far) =
                    Sides::new(self, place, near).nearest(&self.around(place, near, simplex))?;
                (-side, radius + far)
            }
        };
        Some((out.into(), f64::from(depth)))
    }

    /// Returns the direction in which a place is away from what is left of the body and how far, or some of its corners if the place is in that
    /// (0x18003ffc0).
    fn beside(&self, place: Spot, near: f32) -> Result<(Spot, f32), Simplex> {
        let ahead = Spot {
            x: 1.0,
            ..Spot::default()
        };
        let mut step = if place.dot(place) > 0.0 { place } else { ahead };
        let mut last = (step.unit(), f32::MAX);
        let mut simplex = Simplex::default();
        loop {
            let number = self.farthest(step);
            let next = place - self.left[number];
            let (out, far) = last;
            if far * (1.0 - SIMULATION.arena_depths.same as f32) < out.along(next) {
                return Ok(last);
            }
            simplex.add(Corner { step: next, number });
            step = simplex.nearest();
            let now = step.dot(step).sqrt();
            if now >= far {
                return Ok(last);
            }
            if now <= near {
                return Err(simplex);
            }
            last = (step.shared(now), now);
        }
    }

    /// Goes on with the same corners of the whole body until the place is between them (0x1800a5d20).
    fn around(&self, place: Spot, near: f32, simplex: Simplex) -> Simplex {
        let mut simplex = simplex.with(|number| self.step(place, number));
        let mut step = simplex.nearest();
        let mut last = f32::MAX;
        loop {
            let now = step.dot(step);
            if now >= last || now <= near * near {
                return simplex;
            }
            last = now;
            let number = self.farthest(step);
            simplex.add(Corner {
                step: self.step(place, number),
                number,
            });
            step = simplex.nearest();
        }
    }
}
