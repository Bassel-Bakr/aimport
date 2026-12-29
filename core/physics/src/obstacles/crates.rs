//! What a game knows of the meshes of blocks that are boxes here: where their origins are, how their corners are rounded, and into which triangles their sides
//! are cut. With numbers of 32 bits, all of that decides which way leads out of them (docs/porting-followup.md, "Way out of triangles").

use super::pushes::{Frame, Triangle, first_met, numbers};
use super::sides::{Shell, Side, back};
use super::{Body, Filling, Obstacles, turned};
use crate::PHYSICS;
use geometry::maths::Maths;
use geometry::mesh::Placement;
use geometry::rounds::Outside;
use geometry::space::{Face, Point, Rotation};
use geometry::turns::Turn;
use std::array;
use std::sync::Arc;

/// A corner of a box, by whether it is the higher one of two along each axis.
pub type Corner = [bool; 3];

/// The mesh of a block.
#[derive(Debug, Clone, PartialEq)]
pub struct Mesh {
    /// The number of its block in the map. All solids that stand for the same one have it.
    pub block: usize,
    /// Where it is.
    pub at: Placement,
    /// How it is turned, as the file of the map says it.
    pub turn: Turn,
    /// The box in it, if it is one.
    pub cuboid: Option<Crate>,
    /// Its flat sides, if it is round.
    pub round: Option<Arc<Outside>>,
}

/// A mesh that is a box.
#[derive(Debug, Clone, PartialEq)]
pub struct Crate {
    /// Its lowest and its highest corner.
    pub ends: [Point; 2],
    /// By which angle it is turned around the axis forward from there, from the one to the right to the one up.
    pub lean: f64,
    /// The corners of its triangles, in their order there. Seen from outside, they turn to the left on paper, where x leads to the right and y up. There are
    /// none if nobody knows them. Each side is cut from its first corner then.
    pub triangles: Vec<[Corner; 3]>,
}

impl Mesh {
    /// Returns it where nothing has moved, turned or stretched it.
    pub(super) fn unmoved(&self) -> Self {
        let none = Rotation::default();
        Self {
            at: Placement {
                position: Point::default(),
                rotation: none,
                scale: Point::new(1.0, 1.0, 1.0),
            },
            turn: numbers(none),
            ..self.clone()
        }
    }
}

impl Crate {
    /// Returns a place of the box after its turn.
    fn leaned(&self, place: Point) -> Point {
        let (sin, cos) = self.lean.sine_cosine();
        Point::new(
            place.x,
            place.y * cos - place.z * sin,
            place.z * cos + place.y * sin,
        )
    }

    /// Returns its triangles in a map, in their order in the mesh. Their edges stick out where two sides meet. In the map, the box has no lean, because that is
    /// less than what the numbers there tell apart.
    fn sides(&self, at: &Placement) -> Vec<Side> {
        let is_mirrored = at.scale.axes().iter().product::<f64>() < 0.0;
        let sides = self.triangles.iter().map(|corners| {
            let sharp = array::from_fn(|index| {
                let [one, other] = [corners[index], corners[(index + 1) % 3]];
                one.iter()
                    .zip(other)
                    .filter(|(one, other)| **one != *other)
                    .count()
                    == 1
            });
            let places = corners.map(|corner| {
                Point::from(array::from_fn(|axis| {
                    self.ends[usize::from(corner[axis])].axes()[axis]
                }))
            });
            let own = Triangle::new(places.map(|place| self.leaned(place)), sharp);
            let [one, two, three] =
                places.map(|place| at.position + at.rotation.apply(place.scaled(at.scale)));
            let ([first, middle, last], corners) = (sharp, [one, two, three]);
            let (sharp, [one, two, three]) = if is_mirrored {
                ([last, middle, first], [one, three, two])
            } else {
                (sharp, corners)
            };
            let normal = (two - one).cross(three - one).unit();
            let face = Face {
                normal,
                distance: normal.dot(one),
                corners: vec![one, two, three],
            };
            Side {
                own,
                ..Side::new(face, sharp.to_vec())
            }
        });
        sides.collect()
    }
}

impl Side {
    /// Takes over what the game knows of its mesh.
    fn take(&mut self, mesh: &Mesh) {
        let face = back(&self.face, &mesh.at);
        let own = mesh.cuboid.as_ref();
        let corners = face
            .corners
            .iter()
            .map(|corner| own.map_or(*corner, |own| own.leaned(*corner)));
        let leaned = Face {
            corners: corners.collect(),
            ..face
        };
        self.know(&Self::new(leaned, self.is_sharp.clone()), mesh.at.scale);
    }
}

impl Body {
    /// Builds a round block with a place among all that the map adds from its mesh, which has nothing behind its sides.
    pub(super) fn rounded(place: usize, mesh: &Mesh, outside: &Outside) -> Option<Self> {
        let at = &mesh.at;
        let is_mirrored = at.scale.axes().iter().product::<f64>() < 0.0;
        let corners: Vec<_> = outside
            .corners
            .iter()
            .map(|corner| at.position + at.rotation.apply(corner.scaled(at.scale)))
            .collect();
        let mut names = outside.sides.clone();
        if is_mirrored {
            names.iter_mut().for_each(|side| side[1..].reverse());
        }
        let shell = Shell {
            place,
            sides: names
                .iter()
                .map(|side| side.iter().map(|number| corners[*number]).collect())
                .collect(),
            names: Some(names),
            filling: Filling::Open,
            at: Some(*at),
            turn: Some(mesh.turn),
        };
        Some(Self {
            room: turned(at.rotation, &corners),
            corners,
            ..Self::shell(shell)?
        })
    }

    /// Takes over what the game knows of its mesh, if it has nothing behind its sides.
    fn take(&mut self, mesh: &Mesh) {
        if self.is_hollow()
            && mesh.round.is_none()
            && mesh.at.scale.axes().iter().all(|scale| *scale != 0.0)
        {
            match mesh.cuboid.as_ref().filter(|own| !own.triangles.is_empty()) {
                Some(own) => self.faces = own.sides(&mesh.at),
                None => self.faces.iter_mut().for_each(|side| side.take(mesh)),
            }
            let corners = self
                .faces
                .iter()
                .flat_map(Side::triangles)
                .map(|side| side.own.reach());
            self.border = f64::from(corners.fold(0.0, f32::max)) * PHYSICS.obstacles_shells.border;
            self.frame = Frame::kept(&mesh.at, mesh.turn);
        }
    }
}

impl Obstacles {
    /// Returns where a line of a length straight down from a place first meets something that has nothing behind its sides, as the library reports it: the
    /// numbers of the triangle and of its mesh say where that is, so it is not quite below the place (0x142b0afd0 and 0x180100db0).
    pub fn place_below(&self, from: Point, depth: f64) -> Option<Point> {
        let [x, y, z] = from.axes().map(|part| part as f32);
        let way = (z - depth as f32) - z;
        let long = way.abs();
        let line = [[x, y, z], [0.0, 0.0, way * (1.0 / long)]];
        let bodies = self
            .bodies
            .iter()
            .enumerate()
            .filter(|(_, body)| body.is_hollow());
        let mets = bodies.filter_map(|(index, body)| {
            let triangles = body
                .faces
                .iter()
                .flat_map(Side::triangles)
                .map(|side| &side.own);
            let how = (body.border as f32, body.filling == Filling::Closed);
            let (far, place) = first_met(&body.frame, line, long, how, triangles)?;
            Some((index, f64::from(far), Point::from(place.map(f64::from))))
        });
        self.bodies.order.first(Point::new(0.0, 0.0, -depth), mets)
    }

    /// Lets the things that have nothing behind their sides know their meshes: those that never change by their places among all that the map adds, and
    /// the others by their numbers. The meshes of these are where they are at first.
    pub fn with_crates<'a>(
        mut self,
        still: impl Fn(usize) -> Option<&'a Mesh>,
        loose: impl Fn(usize) -> Option<&'a Mesh>,
    ) -> Self {
        for body in self.bodies.still.change() {
            if let Some(mesh) = still(body.place) {
                body.take(mesh);
            }
        }
        for body in &mut self.bodies.loose {
            if let Some(mesh) = loose(body.thing) {
                body.shape.take(&mesh.unmoved());
                body.first = Some((mesh.at.rotation, mesh.turn));
                body.begin();
            }
        }
        self
    }
}
