//! Building things that have nothing behind their flat sides, and which of their edges stick out.

use super::places::nearest_place;
use super::pushes::{Frame, Triangle, ends_after, point, small};
use super::{Body, Capsule, Filling, Obstacles, room};
use crate::PHYSICS;
use geometry::gaps::gap;
use geometry::maths::Maths;
use geometry::mesh::Placement;
use geometry::space::{Face, Point, bounds};
use geometry::turns::Turn;
use std::array;
use std::collections::BTreeMap;

/// A flat side of something that has nothing behind it.
#[derive(Debug, Clone)]
pub(super) struct Side {
    /// The side.
    pub face: Face,
    /// Whether each of its edges sticks out, beginning with the one after its first corner.
    pub is_sharp: Vec<bool>,
    /// Lowest distance along each axis.
    pub low: Point,
    /// Highest distance along each axis.
    pub high: Point,
    /// What the library of shapes knows of it, if it is a triangle.
    pub own: Triangle,
    /// The triangles that it consists of, if it has more corners than one. All of them have its first corner, and the edges between them do
    /// not stick out.
    pub(super) parts: Vec<Side>,
}

impl Side {
    /// Returns its triangles.
    pub(super) fn triangles(&self) -> &[Self] {
        if self.parts.is_empty() {
            std::slice::from_ref(self)
        } else {
            &self.parts
        }
    }

    /// Returns its place that is the nearest to the line in a capsule that touches it after a part of a way, and the triangle to which that belongs.
    pub(super) fn place(&self, capsule: &Capsule, way: Point, time: f64) -> (Point, &Self) {
        let (line, ends) = (ends_after(capsule, way, time), capsule.ends(way * time));
        let places = self.triangles().iter().map(|side| {
            let corners = array::from_fn(|index| small(side.face.corners[index]));
            (point(nearest_place(line, corners)), side)
        });
        let nearest = places.map(|(place, side)| (gap(&ends, &[place]).length(), (place, side)));
        nearest
            .reduce(|one, other| if other.0 < one.0 { other } else { one })
            .map_or((self.face.corners[0], self), |(_, found)| found)
    }

    /// Becomes a copy of a side that something stretches, turns and moves. Its corners change their order if it is mirrored.
    pub(super) fn follow(&mut self, own: &Self, scale: Point, place: &Placement) {
        let count = own.face.corners.len();
        let is_mirrored = scale.axes().iter().product::<f64>() < 0.0;
        let bent = own
            .face
            .normal
            .scaled(Point::from(scale.axes().map(f64::recip)));
        self.face.normal = place.rotation.apply(bent.unit());
        for index in 0..count {
            let [corner, edge] = if is_mirrored {
                [count - 1 - index, (2 * count - 2 - index) % count]
            } else {
                [index; 2]
            };
            self.face.corners[index] =
                place.position + place.rotation.apply(own.face.corners[corner].scaled(scale));
            self.is_sharp[index] = own.is_sharp[edge];
        }
        self.face.distance = self.face.normal.dot(self.face.corners[0]);
        (self.low, self.high) = bounds(&self.face.corners);
        for (part, own) in self.parts.iter_mut().zip(&own.parts) {
            part.follow(own, scale, place);
        }
    }

    /// Builds it with these edges.
    pub(super) fn new(face: Face, is_sharp: Vec<bool>) -> Self {
        let (low, high) = bounds(&face.corners);
        let corners = &face.corners;
        let last = corners.len() - 1;
        let parts = (1..last).filter(|_| last > 2).map(|index| {
            let triangle = Face {
                corners: vec![corners[0], corners[index], corners[index + 1]],
                ..face
            };
            Self::new(
                triangle,
                vec![
                    index == 1 && is_sharp[0],
                    is_sharp[index],
                    index + 1 == last && is_sharp[last],
                ],
            )
        });
        let parts = parts.collect();
        let own = Triangle::of(&face.corners, &is_sharp);
        Self {
            face,
            is_sharp,
            low,
            high,
            own,
            parts,
        }
    }

    /// Takes over what the library knows of a side of a mesh that a scale has already mirrored.
    pub(super) fn know(&mut self, mesh: &Self, scale: Point) {
        self.own = mesh.own.back(scale);
        for (part, own) in self.parts.iter_mut().zip(&mesh.parts) {
            part.know(own, scale);
        }
    }

    /// Finds out which edges of some sides stick out. That are all that do not belong to exactly two of them. Those between two do if both
    /// lean back from each other by some degrees (0x180004cd0 in the `PhysX3Cooking_x64.dll` of the games).
    pub(super) fn all(faces: Vec<Face>) -> Vec<Self> {
        let marks = Self::marks(&faces, &names(&faces));
        faces
            .into_iter()
            .zip(marks)
            .map(|(face, is_sharp)| Self::new(face, is_sharp))
            .collect()
    }

    /// Tells which edges of some sides stick out whose corners have these numbers. Two sides have an edge together if both of its corners have the
    /// same ones.
    fn marks(faces: &[Face], names: &[Vec<usize>]) -> Vec<Vec<bool>> {
        let mut owners = BTreeMap::new();
        for (index, own) in names.iter().enumerate() {
            for edge in pairs(own) {
                owners.entry(edge).or_insert_with(Vec::new).push(index);
            }
        }
        let sharp = names.iter().map(|own| {
            let edges = pairs(own).map(|edge| match owners[&edge][..] {
                [one, other] => is_ridge(&faces[one], &faces[other], edge, &names[other]),
                _ => true,
            });
            edges.collect()
        });
        sharp.collect()
    }
}

/// Returns a side with some corners, if it has any. Seen from outside, they turn to the left on paper, where x leads to the right and y up. One
/// without an area has no direction. The library keeps those of a mesh that a map brings along, and only notices them where something begins a way at
/// one (0x18015ac80, 0x180156000).
fn face(corners: Vec<Point>) -> Option<Face> {
    let first = *corners.first()?;
    let pairs = corners
        .windows(2)
        .map(|pair| (pair[0] - first).cross(pair[1] - first));
    let normal = pairs.fold(Point::default(), |sum, area| sum + area).unit();
    Some(Face {
        normal,
        distance: normal.dot(first),
        corners,
    })
}

/// Returns a side as it is in its mesh, before something stretches, turns and moves that. If it is mirrored, its direction still leads out of it.
pub(super) fn back(own: &Face, at: &Placement) -> Face {
    let (turn, shares) = (
        at.rotation.inverse(),
        Point::from(at.scale.axes().map(f64::recip)),
    );
    let corners = own
        .corners
        .iter()
        .map(|corner| turn.apply(*corner - at.position).scaled(shares));
    let corners = corners.map(|corner| {
        Point::from(corner.axes().map(|part| {
            if part.abs() < PHYSICS.obstacles_shells.noise {
                0.0
            } else {
                part
            }
        }))
    });
    let side = if at.scale.axes().iter().product::<f64>() < 0.0 {
        -1.0
    } else {
        1.0
    };
    let face = face(corners.collect()).unwrap_or_else(|| own.clone());
    Face {
        normal: face.normal * side,
        distance: face.distance * side,
        ..face
    }
}

/// Returns a number for each corner of some sides, which is the same for all corners at the same place.
fn names(faces: &[Face]) -> Vec<Vec<usize>> {
    let near = PHYSICS.obstacles.rounding;
    let corners = faces.iter().enumerate();
    let corners = corners.flat_map(|(side, face)| {
        face.corners
            .iter()
            .enumerate()
            .map(move |(index, corner)| (*corner, side, index))
    });
    let mut corners: Vec<_> = corners.collect();
    corners.sort_by(|(one, ..), (other, ..)| one.x.total_cmp(&other.x));
    let mut names: Vec<Vec<usize>> = faces
        .iter()
        .map(|face| vec![0; face.corners.len()])
        .collect();
    let mut places: Vec<Point> = Vec::new();
    for (corner, side, index) in corners {
        let close = places
            .iter()
            .enumerate()
            .rev()
            .take_while(|(_, place)| corner.x - place.x <= near);
        let known = close
            .into_iter()
            .find(|(_, place)| (corner - **place).length() <= near)
            .map(|(name, _)| name);
        names[side][index] = known.unwrap_or(places.len());
        if known.is_none() {
            places.push(corner);
        }
    }
    names
}

/// Returns the edges of a side as pairs of the numbers of their corners, the smaller one first.
fn pairs(corners: &[usize]) -> impl Iterator<Item = [usize; 2]> {
    let nexts = corners.iter().cycle().skip(1);
    corners
        .iter()
        .zip(nexts)
        .map(|(one, other)| [*one.min(other), *one.max(other)])
}

/// Tells whether the edge between two sides sticks out. The other one is given with the numbers of its corners.
fn is_ridge(face: &Face, other: &Face, edge: [usize; 2], names: &[usize]) -> bool {
    let numbers = &PHYSICS.obstacles_shells;
    let (along, across) = (
        face.normal.dot(other.normal),
        face.normal.cross(other.normal).length(),
    );
    let beyond = other
        .corners
        .iter()
        .zip(names)
        .filter(|(_, name)| !edge.contains(name));
    let highest = beyond
        .map(|(corner, _)| face.normal.dot(*corner) - face.distance)
        .fold(f64::NEG_INFINITY, f64::max);
    (along < numbers.opposite || highest < 0.0) && across.arctangent_over(along) > numbers.sharp
}

impl Body {
    /// Builds something from flat sides with nothing behind them, unless there are none. Its mesh says which edges stick out and how much larger its
    /// triangles are for a line, before anything stretches it.
    pub(super) fn shell(shell: Shell) -> Option<Self> {
        let faces: Vec<Face> = shell.sides.into_iter().filter_map(face).collect();
        let names = shell.names.unwrap_or_else(|| names(&faces));
        let at = shell
            .at
            .filter(|at| at.scale.axes().iter().all(|scale| *scale != 0.0));
        let mesh: Option<Vec<_>> = at.map(|at| faces.iter().map(|face| back(face, &at)).collect());
        let marks = Side::marks(mesh.as_ref().unwrap_or(&faces), &names);
        let corners = mesh
            .iter()
            .flatten()
            .flat_map(|face| &face.corners)
            .flat_map(|corner| corner.axes());
        let largest = corners.map(f64::abs).fold(0.0, f64::max);
        let sides = faces
            .into_iter()
            .zip(marks)
            .map(|(face, is_sharp)| Side::new(face, is_sharp));
        let mut sides: Vec<_> = sides.collect();
        for (side, face) in sides.iter_mut().zip(mesh.into_iter().flatten()) {
            let own = Side::new(face, side.is_sharp.clone());
            side.know(&own, at.map_or(Point::default(), |at| at.scale));
        }
        Some(Self {
            place: shell.place,
            frame: at
                .map(|at| {
                    shell
                        .turn
                        .map_or_else(|| Frame::from(&at), |turn| Frame::kept(&at, turn))
                })
                .unwrap_or_default(),
            border: largest * PHYSICS.obstacles_shells.border,
            ..Self::of_all(sides, shell.filling)?
        })
    }

    /// Builds something from flat sides with nothing behind them, unless there are none.
    pub(super) fn of_sides(faces: Vec<Face>, filling: Filling) -> Option<Self> {
        Self::of_all(Side::all(faces), filling)
    }

    /// Does the same for sides whose edges are known.
    pub(super) fn of_all(all: Vec<Side>, filling: Filling) -> Option<Self> {
        let ends = all.iter().map(|side: &Side| (side.low, side.high));
        let (low, high) = ends.reduce(|(low, high), (one, other)| {
            (bounds(&[low, one]).0, bounds(&[high, other]).1)
        })?;
        Some(Self {
            low,
            high,
            filling,
            faces: all,
            room: room((low + high) * 0.5, (high - low) * 0.5),
            ..Self::default()
        })
    }
}

/// Something that has nothing behind its flat sides.
#[derive(Debug, Clone)]
pub struct Shell {
    /// Its place among all that the map adds.
    pub place: usize,
    /// The corners of each side.
    pub sides: Vec<Vec<Point>>,
    /// A number for each corner of each side. Those of two sides with the same number are one corner. Without any numbers, those at the same
    /// place are.
    pub names: Option<Vec<Vec<usize>>>,
    /// What is behind the sides.
    pub filling: Filling,
    /// Where its mesh is, of which each unit is 1 cm, if that is known. It helps nothing if an axis of that has no length.
    pub at: Option<Placement>,
    /// How that is turned with the numbers of the game, if somebody knows them.
    pub turn: Option<Turn>,
}

impl Obstacles {
    /// Adds things that have nothing behind their flat sides.
    pub fn with_shells(mut self, shells: impl IntoIterator<Item = Shell>) -> Self {
        self.bodies
            .still
            .change()
            .extend(shells.into_iter().filter_map(Body::shell));
        self.in_order()
    }
}
