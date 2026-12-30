//! What is left of full bodies whose edges are round: how much the library of shapes takes away from them for a way that begins in one
//! (0x18003ffc0 and 0x18004e910 in the `PhysX3Common_x64.dll` of both games).

use crate::PHYSICS;
use geometry::solid::Piece;
use geometry::space::{Face, Point, bounds};
use std::array;

/// The smaller body within a full one.
#[derive(Debug, Clone, Default)]
pub(super) struct Core {
    /// How much smaller the body would be if only the length along each of its axes counted.
    share: Point,
    /// The three sides that meet at each corner. Of more, the first three count.
    meets: Vec<[usize; 3]>,
    /// The corners at both ends of each edge.
    pub edges: Vec<[usize; 2]>,
    /// How much smaller the body is.
    pub margin: f64,
    /// The corners that are left.
    pub corners: Vec<Point>,
}

/// Returns the middle of the mass of a convex body with these sides (0x18001af30 in `PhysX3Cooking_x64.dll`).
fn centre(faces: &[Face]) -> Point {
    let start = faces
        .first()
        .map(|face| face.corners[0])
        .unwrap_or_default();
    let pieces = faces.iter().flat_map(|face| {
        let first = face.corners[0] - start;
        face.corners[1..].windows(2).map(move |pair| {
            let [one, other] = [pair[0] - start, pair[1] - start];
            let volume = first.dot(one.cross(other)).abs();
            (volume, (first + one + other) * (volume * 0.25))
        })
    });
    let none = (0.0, Point::default());
    let (volume, sum) = pieces.fold(none, |(volume, sum), (more, part)| {
        (volume + more, sum + part)
    });
    start + sum * volume.recip()
}

/// Returns half of the lengths of a box within a convex body. It is as long as the body allows along the longest axis of that, and as wide
/// as it can be then (0x18001b360 and 0x18001b3e0 in `PhysX3Cooking_x64.dll`).
fn inner_box(corners: &[Point], faces: &[Face]) -> Point {
    let (low, high) = bounds(corners);
    let lengths = (high - low).axes();
    let level = usize::from(lengths[0] < lengths[1]);
    let long = if lengths[level] < lengths[2] {
        2
    } else {
        level
    };
    let [one, other] = [(long + 1) % 3, (long + 2) % 3];
    let [wide, thin] = if lengths[one] < lengths[other] {
        [other, one]
    } else {
        [one, other]
    };
    let centre = centre(faces);
    let sides = faces
        .iter()
        .map(|face| (face.normal.axes(), face.distance - face.normal.dot(centre)));
    let least = sides
        .clone()
        .map(|(_, far)| far.abs())
        .fold(f64::INFINITY, f64::min)
        / 3.0_f64.sqrt();
    let fit = |best: f64, (far, slope): (f64, f64)| {
        let is_met = slope.abs() >= PHYSICS.obstacles_cores.level;
        if is_met {
            best.min((far / slope).abs().max(least))
        } else {
            best
        }
    };
    let ends = sides.clone().flat_map(|(out, far)| {
        let [one, other] = [least * out[wide], least * out[thin]];
        [-one - other, one - other, other - one, one + other].map(|step| (far + step, out[long]))
    });
    let length = ends.fold(f64::INFINITY, fit);
    let beside = sides.flat_map(|(out, far)| {
        let step = out[long] * length;
        let slopes = [out[wide] + out[thin], out[wide] - out[thin]];
        slopes
            .into_iter()
            .flat_map(move |slope| [(far - step, slope), (far + step, slope)])
    });
    let width = beside.fold(f64::INFINITY, fit);
    Point::from(array::from_fn(
        |axis| if axis == long { length } else { width },
    ))
}

impl Core {
    /// Finds it for a box, whose corners have numbers of which each bit tells on which side along an axis they are.
    pub fn of_box(half: Point) -> Self {
        let meets = (0..8)
            .map(|corner| array::from_fn(|axis| 2 * axis + usize::from(corner >> axis & 1 == 0)));
        Self {
            share: half * PHYSICS.obstacles_exits.core,
            meets: meets.collect(),
            ..Self::default()
        }
    }

    /// Finds it for another convex body with these corners and sides. Its mesh has other corners before something stretches it.
    pub fn of_hull(corners: &[Point], faces: &[Face], (mesh, scale): (&Piece, Point)) -> Self {
        let is_at = |face: &Face, corner: Point| face.corners.contains(&corner);
        let meets = corners.iter().filter_map(|corner| {
            let mut own = (0..faces.len()).filter(|side| is_at(&faces[*side], *corner));
            Some([own.next()?, own.next()?, own.next()?])
        });
        let number = |corner: Point| corners.iter().position(|other| *other == corner);
        let edges = faces.iter().flat_map(|face| {
            let next = face.corners.iter().cycle().skip(1);
            face.corners
                .iter()
                .zip(next)
                .filter_map(|(one, other)| Some([number(*one)?, number(*other)?]))
        });
        Self {
            share: inner_box(&mesh.corners, &mesh.faces()).scaled(scale)
                * PHYSICS.obstacles_cores.round,
            meets: meets.collect(),
            edges: edges.collect(),
            ..Self::default()
        }
    }

    /// Takes it as a game has prepared it for a body: how much smaller that would be along each of its axes, the three sides that count at each
    /// corner, and the corners at both ends of each edge.
    pub fn prepared(share: Point, meets: Vec<[usize; 3]>, edges: Vec<[usize; 2]>) -> Self {
        Self {
            share,
            meets,
            edges,
            ..Self::default()
        }
    }

    /// Fits it to the body after something stretched it along its axes. Each corner is where the three sides meet that are moved into the body.
    pub fn fit(&mut self, scale: Point, sides: &[(Point, f64)]) {
        let shares = self.share.scaled(scale).axes().map(f64::abs);
        self.margin = shares.into_iter().fold(f64::INFINITY, f64::min);
        let margin = self.margin;
        self.corners.clear();
        self.corners.extend(self.meets.iter().map(|own| {
            let [one, other, last] = own.map(|side| (sides[side].0, sides[side].1 - margin));
            let around = [
                other.0.cross(last.0),
                last.0.cross(one.0),
                one.0.cross(other.0),
            ];
            let sum = around[0] * one.1 + around[1] * other.1 + around[2] * last.1;
            sum * one.0.dot(around[0]).recip()
        }));
    }
}
