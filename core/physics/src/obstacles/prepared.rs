//! What a game has prepared of its meshes for the library of shapes, and the bodies of that in a map (0x142ea2320, 0x142e9a1f0, 0x142e9a410 and
//! 0x142e9a000 in KovaaKs).

use super::pushes::Triangle;
use super::sides::Side;
use super::{Body, Core, Filling, Frame, Guest, Obstacles, Room, turned};
use crate::PHYSICS;
use geometry::mesh::Placement;
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::{Face, Point, Rotation, bounds};
use geometry::turns::Turn;

/// What a game has prepared of a mesh.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Prepared {
    /// Its boxes.
    pub boxes: Vec<Cuboid>,
    /// Its other full bodies, each with the same one mirrored along the x axis.
    pub hulls: Vec<[Hull; 2]>,
    /// Its triangles.
    pub net: Net,
    /// Whether everything meets its triangles, and not only what asks for them.
    pub is_hollow: bool,
}

/// A box of a mesh.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cuboid {
    /// Its middle.
    pub middle: Point,
    /// How it is turned.
    pub turn: Rotation,
    /// How long it is along each of its axes.
    pub size: Point,
}

/// A convex body of a mesh.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Hull {
    /// Its corners.
    pub corners: Vec<Point>,
    /// Its sides.
    pub sides: Vec<Flat>,
    /// The numbers of the three sides that count at each corner.
    pub meets: Vec<[usize; 3]>,
    /// Half of the lengths of the box within it.
    pub inner: Point,
    /// The middle of its volume.
    pub middle: Point,
}

/// A side of a convex body.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Flat {
    /// The direction out of it.
    pub normal: Point,
    /// How far it is from the origin in that direction.
    pub distance: f64,
    /// The numbers of its corners, one after the other around it.
    pub corners: Vec<usize>,
}

/// The triangles of a mesh.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Net {
    /// The corners of all of them.
    pub corners: Vec<Point>,
    /// The numbers of the corners of each one, in the order in which a way through the mesh asks for them. They turn to the left seen from outside.
    pub triangles: Vec<[usize; 3]>,
    /// Whether each edge of each one sticks out, beginning with the one after its first corner.
    pub sharp: Vec<[bool; 3]>,
    /// The places of the triangles in this list, in the order in which something asks for them that stays where it is.
    pub around: Vec<usize>,
    /// Which part of the height of a triangle still belongs to it beyond each of its edges, for a line.
    pub border: f64,
}

/// A prepared mesh in a map.
#[derive(Debug, Clone, Copy)]
pub struct Placed<'a> {
    /// Its place among all that the map adds.
    pub place: usize,
    /// The mesh.
    pub mesh: &'a Prepared,
    /// Where it is.
    pub at: Placement,
    /// How it is turned with the numbers of the game, if somebody knows them.
    pub turn: Option<Turn>,
}

/// Returns the scale that a convex body or triangles get from the one of their object. One that is too small or too large leaves them as they were made,
/// with a scale of 1 (0x142e731e0).
pub fn taken_scale(scale: Point) -> Point {
    let [least, most] = PHYSICS.obstacles_solids.scales;
    let fits = scale
        .axes()
        .iter()
        .all(|scale| (least..=most).contains(&scale.abs()));
    if fits {
        scale
    } else {
        Point::new(1.0, 1.0, 1.0)
    }
}

/// Returns the lengths of a box as its body has them. Each of its sides is at least a little away from its middle (0x142e93180, 0x142e9a1f0 and 0x142e731e0).
pub fn taken_lengths(lengths: Point) -> Point {
    let least = 2.0 * PHYSICS.obstacles_solids.least;
    Point::from(lengths.axes().map(|length| length.abs().max(least)))
}

/// Returns the scale of triangles whose body is only made when their object already has a scale, or nothing if they get no body with it. An axis without
/// any scale counts as if it was below 0, so that it mirrors them (0x142b6fcc0, 0x142ea2320 and 0x142e9a000).
pub fn made_scale(scale: Point) -> Option<Point> {
    let numbers = &PHYSICS.obstacles_solids;
    let least = numbers.least;
    let own = scale.axes();
    if own.iter().all(|scale| scale.abs() <= least) {
        return Some(Point::new(least, least, least));
    }
    let made = own.map(|scale| {
        if scale > 0.0 {
            scale.max(least)
        } else {
            scale.min(-least)
        }
    });
    made.iter()
        .all(|scale| scale.abs() <= numbers.scales[1])
        .then(|| made.into())
}

impl Body {
    /// Returns it with the boxes around some of its flat sides at a time, if it has many and never changes.
    pub(super) fn in_groups(self) -> Self {
        let many = self.faces.len() > PHYSICS.obstacles_shells.group;
        let groups = if many {
            groups(self.faces.iter())
        } else {
            Vec::new()
        };
        Self {
            groups: [groups.clone(), groups],
            ..self
        }
    }
}

/// Returns the boxes around some flat sides at a time.
fn groups<'a>(sides: impl Iterator<Item = &'a Side>) -> Vec<Room> {
    let ends: Vec<_> = sides.map(|side| [side.low, side.high]).collect();
    let groups = ends.chunks(PHYSICS.obstacles_shells.group);
    groups
        .map(|ends| bounds(ends.as_flattened()).into())
        .collect()
}

impl Hull {
    /// Returns its body in a map, from the one of two that has the right side ahead. It is stretched by a scale without a negative product.
    pub(super) fn body(&self, at: &Placement) -> Body {
        let numbers = &PHYSICS.obstacles_cores;
        let shares = Point::from(at.scale.axes().map(f64::recip));
        let corners = self
            .corners
            .iter()
            .map(|corner| at.position + at.rotation.apply(corner.scaled(at.scale)));
        let corners: Vec<_> = corners.collect();
        let sides = self.sides.iter().map(|side| {
            let bent = side.normal.scaled(shares);
            let share = bent.length().recip();
            let normal = at.rotation.apply(bent * share);
            (normal, side.distance * share + normal.dot(at.position))
        });
        let sides: Vec<_> = sides.collect();
        let paces = self
            .sides
            .iter()
            .map(|side| side.normal.scaled(shares).length());
        let signs = Point::from(at.scale.axes().map(f64::signum));
        let unstretched = self.sides.iter().map(|side| {
            let normal = at.rotation.apply(side.normal.scaled(signs));
            (normal, side.distance + normal.dot(at.position))
        });
        let edges = self.sides.iter().flat_map(|side| {
            let next = side.corners.iter().cycle().skip(1);
            side.corners
                .iter()
                .zip(next)
                .map(|(one, other)| [*one, *other])
        });
        let share = self.inner.scaled(at.scale) * numbers.round;
        let mut core = Core::prepared(share, self.meets.clone(), edges.collect());
        core.fit(Point::new(1.0, 1.0, 1.0), &sides);
        let (low, high) = bounds(&corners);
        Body {
            room: turned(at.rotation, &corners),
            corners,
            low,
            high,
            sides,
            unstretched: unstretched.collect(),
            shares: paces.collect(),
            core,
            ..Body::default()
        }
    }
}

impl Cuboid {
    /// Returns its body in a map. A scale that mirrors its mesh moves it, but does not turn it (0x142e731e0).
    fn body(&self, at: &Placement) -> Body {
        let size = taken_lengths(self.size.scaled(at.scale)).axes();
        Body::cuboid(&Solid {
            shape: Shape::Box,
            position: at.position + at.rotation.apply(self.middle.scaled(at.scale)),
            rotation: at.rotation.after(self.turn),
            size: size.into(),
            surface: Surface::Wall,
        })
    }
}

impl Net {
    /// Returns its body in a map, unless it has no triangles. If something mirrors it, two corners of each one change places.
    fn body(&self, at: &Placement) -> Option<Body> {
        let is_mirrored = at.scale.axes().iter().product::<f64>() < 0.0;
        let corners = self
            .corners
            .iter()
            .map(|corner| at.position + at.rotation.apply(corner.scaled(at.scale)));
        let corners: Vec<_> = corners.collect();
        let sides = self
            .triangles
            .iter()
            .zip(&self.sharp)
            .map(|(numbers, sharp)| {
                let marks = *sharp;
                let [one, two, three] = numbers.map(|number| corners[number]);
                let (own, sharp) = if is_mirrored {
                    ([one, three, two], [sharp[2], sharp[1], sharp[0]])
                } else {
                    ([one, two, three], *sharp)
                };
                let normal = (own[1] - own[0]).cross(own[2] - own[0]).unit();
                let face = Face {
                    normal,
                    distance: normal.dot(one),
                    corners: own.to_vec(),
                };
                let mesh = Triangle::new(numbers.map(|number| self.corners[number]), marks);
                let mut side = Side::new(face, sharp.to_vec());
                side.own = mesh;
                side
            });
        let body = Body::of_all(sides.collect(), Filling::Open)?;
        Some(Body {
            frame: Frame::from(at),
            room: turned(at.rotation, &corners),
            groups: [
                groups(body.faces.iter()),
                groups(self.around.iter().map(|place| &body.faces[*place])),
            ],
            around: self.around.clone(),
            border: self.border,
            ..body
        })
    }
}

impl Placed<'_> {
    /// Returns where all of it is but its boxes.
    fn taken(&self) -> Placement {
        Placement {
            scale: taken_scale(self.at.scale),
            ..self.at
        }
    }

    /// Returns its bodies in the order in which the engine adds them: its boxes, and then the others. Of these, it takes the mirrored one if its
    /// scale mirrors the mesh, and turns that so that both look the same.
    fn bodies(&self) -> impl Iterator<Item = Body> {
        let (mesh, at) = (self.mesh, self.at);
        let taken = self.taken();
        let is_mirrored = taken.scale.axes().iter().product::<f64>() < 0.0;
        let turned = Placement {
            scale: if is_mirrored {
                taken.scale.scaled(Point::new(-1.0, 1.0, 1.0))
            } else {
                taken.scale
            },
            ..at
        };
        let is_full = !mesh.is_hollow;
        let boxes = mesh
            .boxes
            .iter()
            .filter(move |_| is_full)
            .map(move |own| own.body(&at));
        let hulls = mesh
            .hulls
            .iter()
            .filter(move |_| is_full)
            .map(move |own| own[usize::from(is_mirrored)].body(&turned));
        let net = mesh.is_hollow.then(|| mesh.net.body(&taken)).flatten();
        let net = net.map(|body| Body {
            frame: self.turn.map_or(body.frame, |turn| body.frame.facing(turn)),
            ..body
        });
        let place = self.place;
        boxes.chain(hulls).chain(net).map(move |body| Body {
            place,
            is_veiled: is_full,
            ..body
        })
    }
}

impl Obstacles {
    /// Adds meshes that a game has prepared. Lines that ask for triangles meet those of each one, also if the others meet full bodies.
    pub fn with_meshes<'a>(mut self, meshes: impl IntoIterator<Item = Placed<'a>>) -> Self {
        for mesh in meshes {
            self.bodies.still.change().extend(mesh.bodies());
            let veil = (!mesh.mesh.is_hollow)
                .then(|| mesh.mesh.net.body(&mesh.taken()))
                .flatten();
            let veil = veil.map(|body| Body {
                place: mesh.place,
                ..body
            });
            self.guests
                .extend(veil.iter().map(|veil| Guest::after(veil.place, veil.room)));
            self.veils.extend(veil);
        }
        self.in_order()
    }
}
