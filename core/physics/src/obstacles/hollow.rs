//! The outside of meshes that consist of several bodies here. A mesh of a game has no sides between these, and a game that only takes the
//! triangles of a mesh has nothing behind its sides (0x142ed6eb0 in Aimbeast, 0x142ec7d00 and 0x142ea2320 in KovaaKs).

use super::crates::Mesh;
use super::loose::Loose;
use super::sides::Side;
use super::{Block, Body, Filling, Guest, Obstacles, turned};
use crate::PHYSICS;
use contracts::SCENARIO;
use contracts::scenario::map::Map;
use geometry::solid::{Solid, Surface};
use geometry::space::{Face, Point, Rotation};
use std::borrow::Borrow;
use std::mem::take;

/// Returns the part of a flat side that is behind a plane.
fn clip(corners: &[Point], normal: Point, distance: f64) -> Vec<Point> {
    let next = corners.iter().cycle().skip(1);
    let edges = corners.iter().zip(next).flat_map(|(one, other)| {
        let [far, next] = [one, other].map(|corner| normal.dot(*corner) - distance);
        let cut = (far * next < 0.0).then(|| *one + (*other - *one) * (far / (far - next)));
        (far <= 0.0).then_some(*one).into_iter().chain(cut)
    });
    edges.collect()
}

/// Returns the sides of the bodies of a mesh without what is inside of the other ones, each with the place of its body among these.
fn outside<B: Borrow<Body>>(bodies: &[B]) -> Vec<(usize, Face)> {
    let touch = SCENARIO.map.touch;
    let all = bodies.iter().map(Borrow::borrow).enumerate();
    let sides = all.clone().flat_map(|(place, own)| {
        let others = all.clone().filter(move |(other, body)| {
            let gaps = [own.low - body.high, body.low - own.high].map(Point::axes);
            *other != place && gaps.iter().flatten().all(|gap| *gap <= touch)
        });
        let left = others.fold(own.rims.faces(&own.corners), |faces, (_, body)| {
            faces
                .into_iter()
                .flat_map(|face| body.leave(face))
                .collect()
        });
        left.into_iter().map(move |face| (place, face))
    });
    sides.collect()
}

/// Lets the bodies of a mesh know their sides.
fn uncover(bodies: &mut [impl Borrow<Body> + AsMut<Body>]) {
    let (owners, faces): (Vec<_>, Vec<_>) = outside(bodies).into_iter().unzip();
    for (owner, side) in owners.into_iter().zip(Side::all(faces)) {
        bodies[owner].as_mut().faces.push(side);
    }
}

/// Returns one body with the outside of several ones and with nothing behind it, as a mesh is in the games that only consists of triangles.
fn joined<B: Borrow<Body>>(bodies: &[B], filling: Filling) -> Option<Body> {
    let place = bodies.first()?.borrow().place;
    let sides = outside(bodies).into_iter().map(|(_, face)| face);
    Body::of_sides(sides.collect(), filling).map(|body| Body { place, ..body })
}

/// Returns the bodies of a mesh from some solids. One of several without anything behind its sides is one body, as it is in the game.
fn mesh(blocks: &[Block]) -> Vec<Body> {
    let bodies = blocks.iter().flat_map(|block| {
        let bodies = Body::stretched(block.solid, block.lengths).into_iter();
        bodies.map(|body| Body {
            place: block.place,
            filling: block.filling,
            ..body
        })
    });
    let mut bodies: Vec<_> = bodies.collect();
    let is_full = bodies.iter().all(|body| !body.is_hollow());
    if bodies.len() > 1 && !is_full {
        return joined(&bodies, bodies[0].filling).into_iter().collect();
    }
    if bodies.len() > 1 || !is_full {
        uncover(&mut bodies);
    }
    bodies
}

impl AsMut<Body> for Body {
    /// Returns the body itself.
    fn as_mut(&mut self) -> &mut Self {
        self
    }
}

impl Body {
    /// Returns the parts of a side of another body that are not inside of this one. A side that lies on one of this body is inside if they
    /// face each other.
    fn leave(&self, face: Face) -> Vec<Face> {
        let touch = SCENARIO.map.touch;
        let (mut left, mut rest) = (Vec::new(), face.corners.clone());
        for (normal, distance) in &self.sides {
            let is_level = normal.dot(face.normal) > 1.0 - PHYSICS.obstacles.rounding;
            if is_level && face.distance >= distance - touch {
                return vec![face];
            }
            if !rest
                .iter()
                .any(|corner| normal.dot(*corner) - distance > touch)
            {
                continue;
            }
            left.push(clip(&rest, *normal * -1.0, -distance));
            rest = clip(&rest, *normal, *distance);
            if rest.len() < 3 {
                return vec![face];
            }
        }
        let left = left.into_iter().filter(|corners| corners.len() > 2);
        left.map(|corners| Face {
            corners,
            ..face.clone()
        })
        .collect()
    }
}

/// Returns the body of a block without anything behind its sides, from the pieces of which it consists here or from the sides of its mesh, if it is round. The
/// library of shapes takes a box around it that is turned with its mesh.
fn emptied(mut pieces: Vec<Body>, mesh: Option<&Mesh>) -> Option<Body> {
    if let Some((mesh, outside)) = mesh.and_then(|mesh| Some((mesh, mesh.round.as_ref()?))) {
        return Body::rounded(pieces.first()?.place, mesh, outside);
    }
    pieces
        .iter_mut()
        .for_each(|body| body.filling = Filling::Open);
    if pieces.len() > 1 {
        let corners: Vec<_> = pieces
            .iter()
            .flat_map(|body| &body.corners)
            .copied()
            .collect();
        let turn = mesh.map_or_else(Rotation::default, |mesh| mesh.at.rotation);
        return joined(&pieces, Filling::Open).map(|body| Body {
            room: turned(turn, &corners),
            corners,
            ..body
        });
    }
    uncover(&mut pieces);
    pieces.pop()
}

/// Returns the things of some that follow each other and belong together.
fn together<T>(all: Vec<T>, is_same: impl Fn(&T, &T) -> bool) -> Vec<Vec<T>> {
    let mut groups: Vec<Vec<T>> = Vec::new();
    for own in all {
        match groups.last_mut() {
            Some(group) if is_same(&group[0], &own) => group.push(own),
            _ => groups.push(vec![own]),
        }
    }
    groups
}

impl Obstacles {
    /// Collects some solids with what the library of shapes knows of them. Those of the same mesh follow each other. A full one also has its triangles in
    /// the tree of the library, after its other shapes (0x142ea2320).
    pub fn filled<'a>(blocks: impl IntoIterator<Item = Block<'a>>) -> Self {
        let blocks: Vec<_> = blocks.into_iter().collect();
        let meshes = blocks.chunk_by(|one, other| one.mesh == other.mesh);
        let full = meshes
            .clone()
            .filter(|blocks| blocks[0].filling == Filling::Full);
        let guests = full.map(|blocks| {
            let corners: Vec<_> = blocks
                .iter()
                .flat_map(|block| block.solid.bodies())
                .flatten()
                .collect();
            Guest::after(
                blocks[blocks.len() - 1].place,
                turned(blocks[0].solid.rotation, &corners),
            )
        });
        Self {
            guests: guests.collect(),
            bodies: meshes.flat_map(mesh).collect(),
            ..Self::default()
        }
        .in_order()
    }

    /// Adds meshes that only stop lines that ask for triangles, such as looks, each with its place among all that the map adds and its solids.
    pub fn with_veils(mut self, veils: impl IntoIterator<Item = (usize, Vec<Solid>)>) -> Self {
        let veils = veils.into_iter().filter_map(|(place, solids)| {
            let bodies: Vec<_> = solids.iter().flat_map(Body::all).collect();
            let corners: Vec<_> = solids.iter().flat_map(Solid::bodies).flatten().collect();
            let sides = outside(&bodies).into_iter().map(|(_, face)| face);
            let room = turned(solids.first()?.rotation, &corners);
            Body::of_sides(sides.collect(), Filling::Open).map(|body| Body {
                place,
                room,
                ..body
            })
        });
        self.veils.extend(veils);
        self.guests.extend(
            self.veils
                .iter()
                .map(|veil| Guest::after(veil.place, veil.room)),
        );
        self.in_order()
    }

    /// Takes away what is behind the sides of everything in it, so that these only stop what comes from outside. Each block is one body then, also if it
    /// consists of several pieces here, because the game only takes the triangles of its mesh (0x142ed6eb0). It also gets to know that mesh, as far as the game
    /// tells it. There is one for each solid of the map, and for each thing that can change, where that is at first.
    pub fn emptied(
        mut self,
        map: &Map,
        stops: fn(Surface) -> bool,
        [solids, things]: [&[Option<Mesh>]; 2],
    ) -> Self {
        let own = map
            .solids
            .iter()
            .enumerate()
            .filter(|(_, solid)| stops(solid.surface));
        let own: Vec<_> = own
            .map(|(index, _)| solids.get(index).and_then(Option::as_ref))
            .collect();
        let mesh = |place: usize| own.get(place).copied().flatten();
        let block = |body: &Body| mesh(body.place).map_or(Err(body.place), |mesh| Ok(mesh.block));
        let still = together(take(self.bodies.still.change()), |one, other| {
            block(one) == block(other)
        });
        let still = still.into_iter().filter_map(|pieces| {
            let mesh = mesh(pieces.first()?.place);
            emptied(pieces, mesh).map(Body::in_groups)
        });
        self.bodies.still = still.collect::<Vec<_>>().into();
        let loose = together(take(&mut self.bodies.loose), |one, other| {
            one.thing == other.thing
        });
        let loose = loose.into_iter().filter_map(|pieces| {
            let thing = pieces.first()?.thing;
            let mesh = things
                .get(thing)
                .and_then(Option::as_ref)
                .map(Mesh::unmoved);
            Some(Loose::new(
                thing,
                emptied(
                    pieces.into_iter().map(|loose| loose.shape).collect(),
                    mesh.as_ref(),
                )?,
            ))
        });
        self.bodies.loose = loose.collect();
        self.with_crates(mesh, |thing| things.get(thing)?.as_ref())
            .in_order()
    }
}
