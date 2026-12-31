//! What is in the way of characters and shots in a map.

mod capsules;
mod columns;
mod cores;
mod crates;
mod exits;
mod floors;
mod groves;
mod hollow;
mod loose;
mod near;
mod order;
mod piles;
mod places;
mod prepared;
mod probes;
mod pushes;
mod rays;
mod shells;
mod sides;
mod soles;
mod solids;
mod spots;
mod traces;
mod trunks;

use crate::PHYSICS;
pub(crate) use capsules::is_clear;
pub use capsules::{Capsule, sweep};
use contracts::SCENARIO;
use cores::Core;
pub use crates::{Corner, Crate, Mesh};
pub use floors::Footing;
use geometry::maths::Maths;
use loose::Bodies;
pub use loose::Pace;
pub use near::{Around, Near};
use order::{Order, Room, room};
pub use prepared::{
    Cuboid, Flat, Hull, Net, Placed, Prepared, made_scale, taken_lengths, taken_scale,
};
pub use probes::Probe;
use pushes::Frame;
pub use pushes::{kept, numbers, put};
pub use rays::Ray;
pub use sides::Shell;
use sides::Side;
pub use soles::Soles;
pub use solids::{Solids, side};
pub use traces::{Block, Filling, Halt, Stop};
pub use trunks::{Form, Trunk};

use contracts::scenario::map::{Effect, Map};
use contracts::scenario::profiles::Range;
use geometry::solid::{Piece, Shape, Solid, Surface};
use geometry::space::{Point, Rims, Rotation, bounds};

/// An outline of something solid at some height: the direction out of each of its sides, and how far it
/// reaches there from the origin.
pub type Outline = Vec<Line>;

/// A side of an outline: the direction away from it, and how far it is from the origin in that direction.
pub type Line = ([f64; 2], f64);

/// Slopes that a character can walk up. They are no walls for it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Walkable {
    /// Least part of the direction out of a slope that leads up.
    pub least: f64,
    /// The height at which slopes begin to stop it.
    pub height: f64,
}

/// Some solids, ready to be searched.
#[derive(Debug, Clone, Default)]
pub struct Obstacles {
    /// The bodies that it consists of.
    bodies: Bodies,
    /// The meshes that only stop lines that ask for triangles.
    veils: Vec<Body>,
    /// What only belongs to the tree of the library of shapes.
    guests: Vec<Guest>,
    /// Whether there is a mesh without numbers in it.
    is_void: bool,
    /// Whether the bodies of a solid are one for somebody who looks for a free place.
    is_joined: bool,
}

/// Which capsules touch a box that stops nothing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Touch {
    /// None does.
    Nobody,
    /// Only one that cannot move through others.
    Solid,
    /// Each one does.
    All,
}

/// Something that stops no capsule, but belongs to the tree of the library of shapes.
#[derive(Debug, Clone)]
struct Guest {
    /// Its place among all that a map adds.
    place: usize,
    /// Whether it comes after the bodies with that, and not before.
    is_after: bool,
    /// Its box in the tree.
    room: Room,
    /// Which capsules touch it on their way.
    touch: Touch,
    /// Its body, if any of them do.
    body: Option<Body>,
    /// The number of the zone that it belongs to, if it does.
    zone: Option<usize>,
}

impl Guest {
    /// Returns the triangles of a mesh whose other shapes stop capsules.
    fn after(place: usize, room: Room) -> Self {
        Self {
            place,
            is_after: true,
            room,
            touch: Touch::Nobody,
            body: None,
            zone: None,
        }
    }

    /// Returns a mesh with a box that has no numbers along at least one axis.
    fn void(place: usize, room: Room) -> Self {
        Self {
            is_after: false,
            ..Self::after(place, room)
        }
    }

    /// Tells whether its box has no numbers along an axis, so that nothing which goes through the tree meets it.
    fn is_void(&self) -> bool {
        self.room[0].axes().iter().any(|end| end.is_nan())
    }

    /// Returns a box that comes before the body with a place among all that a map adds.
    fn before(place: usize, solid: &Solid, touch: Touch, zone: usize) -> Self {
        let body = Body::cuboid(solid);
        Self {
            place,
            is_after: false,
            room: body.room,
            touch,
            body: (touch != Touch::Nobody).then_some(body),
            zone: Some(zone),
        }
    }

    /// Returns its body if a capsule touches it on its way, for one that can move through others or not.
    fn touched(&self, is_loose: bool) -> Option<&Body> {
        self.body
            .as_ref()
            .filter(|_| self.touch == Touch::All || !is_loose)
    }
}

/// A convex body.
#[derive(Debug, Clone, Default)]
struct Body {
    /// Its corners.
    corners: Vec<Point>,
    /// Which of them each of its sides has, as far as its shape tells that.
    rims: Rims,
    /// Lowest distance along each axis.
    low: Point,
    /// Highest distance along each axis.
    high: Point,
    /// Direction of each side, and its distance from the origin. There are none if it is a mesh of flat sides that is not convex.
    sides: Vec<(Point, f64)>,
    /// The same for its mesh before something stretches it, but already turned and at its place, if the game has prepared it.
    unstretched: Vec<(Point, f64)>,
    /// How many times as fast a line gets towards each side in its mesh before something stretches that, if the game has prepared it.
    shares: Vec<f64>,
    /// Whether it is a box.
    is_box: bool,
    /// What is behind its sides.
    filling: Filling,
    /// Its sides with their corners, if nothing is behind them, or if its mesh has several bodies. What is inside of these is missing.
    faces: Vec<Side>,
    /// Where the mesh of these is as the library of shapes knows it.
    frame: Frame,
    /// The places of these in the order in which something asks for them that stays where it is, if that is another one.
    around: Vec<usize>,
    /// The boxes around some of its flat sides at a time, in their own order and in that other one, if there are many.
    groups: [Vec<Room>; 2],
    /// Which part of the height of its triangles still belongs to them beyond their edges, for a line. If it is 0, a fixed length does.
    border: f64,
    /// Whether lines that ask for triangles meet a mesh of their own instead.
    is_veiled: bool,
    /// The box that the library of shapes takes for it to find it.
    room: Room,
    /// Its place among all that a map adds.
    place: usize,
    /// What is left of it if its edges are round.
    core: Core,
}

/// Returns the box that the library of shapes takes for a part of something with some corners: the one around the box of its mesh, which is
/// turned with it (0x18000e510 in the `PhysX3Common_x64.dll` of both games).
fn turned(rotation: Rotation, corners: &[Point]) -> Room {
    let axes = rotation.axes();
    let none = (Point::default(), Point::default());
    let (middle, half) = axes.into_iter().fold(none, |(middle, half), axis| {
        let levels = corners.iter().map(|corner| axis.dot(*corner));
        let (low, high) = levels.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), level| {
            (low.min(level), high.max(level))
        });
        let reach = Point::from(axis.axes().map(f64::abs)) * ((high - low) * 0.5);
        (middle + axis * ((low + high) * 0.5), half + reach)
    });
    room(middle, half)
}

/// Returns the box around anything that counts as near a box.
fn near([low, high]: Room) -> Room {
    let touch = SCENARIO.map.touch;
    let margin = Point::new(touch, touch, touch) * 2.0;
    [low - margin, high + margin]
}

/// Returns how far a point is at least from anything that counts as near a box, in a direction that is given by the inverse of each of its
/// parts. It is not a number if the way misses that.
fn way_to(room: Room, from: Point, inverse: Point) -> f64 {
    let [low, high] = near(room);
    let low = (low - from).scaled(inverse).axes();
    let high = (high - from).scaled(inverse).axes();
    let ends = low.into_iter().zip(high);
    let (start, end) = ends.fold((0.0_f64, f64::INFINITY), |(start, end), (low, high)| {
        (start.max(low.min(high)), end.min(low.max(high)))
    });
    if start <= end { start } else { f64::NAN }
}

impl Body {
    /// Tells whether it is closer to a point than a distance.
    fn is_within(&self, point: Point, distance: f64) -> bool {
        if self.is_hollow() {
            return self.is_grazed(&Capsule::ball(point, distance));
        }
        let gap = |at: f64, low: f64, high: f64| (low - at).max(at - high).max(0.0);
        let to_box = Point::new(
            gap(point.x, self.low.x, self.high.x),
            gap(point.y, self.low.y, self.high.y),
            gap(point.z, self.low.z, self.high.z),
        );
        let mut sides = self.sides.iter();
        to_box.length() < distance
            && sides.all(|(normal, side)| normal.dot(point) - side < distance)
            && (self.nearest(point) - point).length() < distance
    }

    /// Tells whether a ball around a point touches one of its sides that does not look along a direction. Looking for what is in a ball, the
    /// library for physics leaves out the others (0x180112500).
    fn faces_back(&self, point: Point, distance: f64, direction: Point) -> bool {
        if self.is_hollow() {
            return self.is_grazed_against(&Capsule::ball(point, distance), direction);
        }
        let mut near = self.sides.iter().filter(|(normal, side)| {
            normal.dot(direction) <= 0.0 && (normal.dot(point) - side).abs() <= distance
        });
        self.is_within(point, distance)
            && near.any(|(normal, side)| {
                let back = (*normal * -1.0, -side);
                let place = projected(point, self.sides.iter().chain([&back]));
                (place - point).length() <= distance
            })
    }

    /// Returns its point that is nearest to another one.
    fn nearest(&self, point: Point) -> Point {
        projected(point, self.sides.iter())
    }

    /// Builds a body, whose mesh is this one and is stretched this much.
    fn new(own: Piece, mesh: (&Piece, Point)) -> Self {
        let (low, high) = bounds(&own.corners);
        let faces = own.faces();
        let sides: Vec<_> = faces
            .iter()
            .map(|side| (side.normal, side.distance))
            .collect();
        let mut core = Core::of_hull(&own.corners, &faces, mesh);
        core.fit(Point::new(1.0, 1.0, 1.0), &sides);
        Self {
            corners: own.corners,
            rims: own.rims,
            low,
            high,
            sides,
            room: room((low + high) * 0.5, (high - low) * 0.5),
            core,
            ..Self::default()
        }
    }

    /// Builds the body of a box.
    fn cuboid(solid: &Solid) -> Self {
        let axes = solid.rotation.axes();
        let half = (solid.size * 0.5).axes().map(f64::abs);
        let sides = axes.into_iter().zip(half).flat_map(|(axis, half)| {
            let middle = axis.dot(solid.position);
            [(axis, half + middle), (axis * -1.0, half - middle)]
        });
        let sides: Vec<_> = sides.collect();
        let mut core = Core::of_box(half.into());
        core.fit(Point::new(1.0, 1.0, 1.0), &sides);
        let edges = axes.into_iter().zip(half);
        let reach = edges.fold(Point::default(), |sum, (axis, half)| {
            sum + Point::from(axis.axes().map(f64::abs)) * half
        });
        let [ahead, right, up] = axes;
        let corners = (0..8).map(|corner| {
            let side = |bit: u8, axis: Point, half: f64| {
                axis * if corner & bit == 0 { -half } else { half }
            };
            solid.position
                + side(1, ahead, half[0])
                + side(2, right, half[1])
                + side(4, up, half[2])
        });
        Self {
            corners: corners.collect(),
            low: solid.position - reach,
            high: solid.position + reach,
            sides,
            is_box: true,
            room: room(solid.position, reach),
            core,
            ..Self::default()
        }
    }

    /// Builds the bodies of a solid, whose mesh is as long as it is wide and high.
    fn all(solid: &Solid) -> Vec<Self> {
        Self::stretched(solid, Point::new(1.0, 1.0, 1.0))
    }

    /// Builds the bodies of a solid, whose mesh has these lengths before anything stretches it.
    fn stretched(solid: &Solid, lengths: Point) -> Vec<Self> {
        if solid.shape == Shape::Box {
            return vec![Self::cuboid(solid)];
        }
        let shares = Point::from(solid.size.axes().map(f64::recip)).scaled(lengths);
        let scale = Point::from(shares.axes().map(f64::recip));
        let back = solid.rotation.inverse();
        let pieces = solid.pieces().into_iter();
        let bodies = pieces.map(|own| {
            let mesh = own
                .corners
                .iter()
                .map(|corner| back.apply(*corner - solid.position).scaled(shares));
            let mesh = Piece {
                corners: mesh.collect(),
                rims: own.rims.clone(),
            };
            Self {
                room: turned(solid.rotation, &own.corners),
                ..Self::new(own, (&mesh, scale))
            }
        });
        bodies.collect()
    }

    /// Returns the heights between which the body is above a point.
    fn column(&self, x: f64, y: f64) -> Option<Range> {
        let is_near =
            (self.low.x..=self.high.x).contains(&x) && (self.low.y..=self.high.y).contains(&y);
        if !is_near || self.is_hollow() {
            return None;
        }
        let mut heights = Range::new(self.low.z, self.high.z);
        let rounding = PHYSICS.obstacles.rounding;
        for (normal, distance) in &self.sides {
            let left = distance - normal.x * x - normal.y * y;
            if normal.z.abs() < rounding {
                if left < -rounding {
                    return None;
                }
            } else if normal.z > 0.0 {
                heights.max = heights.max.min(left / normal.z);
            } else {
                heights.min = heights.min.max(left / normal.z);
            }
        }
        (heights.min <= heights.max).then_some(heights)
    }

    /// Tells whether a point is in the box around the body, or nearly.
    fn is_near(&self, point: Point) -> bool {
        let [low, high] = [point - self.low, self.high - point].map(Point::axes);
        let touch = SCENARIO.map.touch;
        low.iter().chain(&high).all(|distance| *distance >= -touch)
    }

    /// Tells whether a point is in the body.
    fn contains(&self, point: Point) -> bool {
        let mut sides = self.sides.iter();
        !self.is_hollow()
            && self.is_near(point)
            && sides.all(|(normal, distance)| normal.dot(point) <= *distance)
    }

    /// Returns how far a point is at least from anything that counts as near the body, in a direction
    /// that is given by the inverse of each of its parts. It is not a number if the way misses that.
    fn way_to_box(&self, from: Point, inverse: Point) -> f64 {
        way_to([self.low, self.high], from, inverse)
    }

    /// Returns how far a point is from the body in a direction, and the direction out of the side that it meets,
    /// unless it is inside.
    fn meet(&self, from: Point, direction: Point) -> Option<(f64, Point)> {
        if self.is_hollow() {
            return self.cross(from, direction);
        }
        let mut way = Range::new(f64::NEG_INFINITY, f64::INFINITY);
        let mut out = Point::default();
        let rounding = PHYSICS.obstacles.rounding;
        for (normal, distance) in &self.sides {
            let left = distance - normal.dot(from);
            let speed = normal.dot(direction);
            if speed.abs() < rounding {
                if left < 0.0 {
                    return None;
                }
            } else if speed > 0.0 {
                way.max = way.max.min(left / speed);
            } else if left / speed > way.min {
                (way.min, out) = (left / speed, *normal);
            }
        }
        let is_hit = way.min > 0.0 && way.min <= way.max + rounding;
        (is_hit && self.is_near(from + direction * way.min)).then_some((way.min, out))
    }

    /// Returns its outline at a height, or at the nearest one that it has. Slopes that somebody can walk up have
    /// their own height.
    fn outline(
        &self,
        height: f64,
        walkable: Option<Walkable>,
    ) -> impl Iterator<Item = Line> + Clone {
        let level = height.clamp(self.low.z, self.high.z);
        let flat = PHYSICS.obstacles.flat;
        self.sides.iter().filter_map(move |(normal, distance)| {
            let own = walkable.filter(|slopes| normal.z >= slopes.least);
            let height = own.map_or(level, |slopes| slopes.height);
            let length = normal.x.hypotenuse(normal.y);
            let direction = [normal.x / length, normal.y / length];
            (length > flat).then(|| (direction, (distance - normal.z * height) / length))
        })
    }

    /// Tells whether one flat side has all points in front of it.
    fn is_behind(&self, points: &[Point]) -> bool {
        let touch = SCENARIO.map.touch;
        self.sides.iter().any(|(normal, distance)| {
            let mut points = points.iter();
            points.all(|point| normal.dot(*point) >= distance - touch)
        })
    }
}

/// Returns the place in front of no side that is nearest to another one, by turns to all sides (Dykstra's projection).
fn projected<'a>(point: Point, sides: impl Iterator<Item = &'a (Point, f64)> + Clone) -> Point {
    let mut found = point;
    let mut left_over = vec![0.0_f64; sides.clone().count()];
    for _ in 0..PHYSICS.obstacles.projections {
        for ((normal, side), left) in sides.clone().zip(&mut left_over) {
            let beyond = normal.dot(found) + *left - side;
            found = found + *normal * (*left - beyond.max(0.0));
            *left = beyond.max(0.0);
        }
    }
    found
}

impl Obstacles {
    /// Returns everything in a map that stops characters.
    pub fn of(map: &Map) -> Self {
        let solids = map.solids.iter();
        Self::new(solids.filter(|solid| solid.surface.stops_characters()))
    }

    /// Returns the same, but with a single way out of each solid, also if it is cut into several bodies here. For a game, it is one mesh.
    pub fn joined(self) -> Self {
        Self {
            is_joined: true,
            ..self
        }
    }

    /// Returns everything in a map that nobody can see or shoot through.
    pub fn screens(map: &Map) -> Self {
        let solids = map.solids.iter();
        Self::new(solids.filter(|solid| solid.surface.stops_shots()))
    }

    /// Adds the boxes of the launch pads and teleporters of a map, which end the way of a ball.
    pub fn with_zones(mut self, map: &Map) -> Self {
        let boxes = map
            .zones
            .iter()
            .filter(|zone| !matches!(zone.effect, Effect::Hurt(_)));
        let boxes = boxes.map(|zone| Solid {
            shape: Shape::Box,
            position: zone.position,
            rotation: zone.rotation,
            size: zone.size,
            surface: Surface::ShotClip,
        });
        let place = self.bodies.still.last().map_or(0, |body| body.place + 1);
        let boxes = boxes.flat_map(|solid| Body::all(&solid));
        self.bodies
            .still
            .change()
            .extend(boxes.map(|body| Body { place, ..body }));
        self.in_order()
    }

    /// Returns everything in a map that stops both characters and shots.
    pub fn walls(map: &Map) -> Self {
        let solids = map.solids.iter();
        Self::new(solids.filter(|solid| solid.surface.is_solid()))
    }

    /// Collects some solids.
    pub fn new<'a>(solids: impl IntoIterator<Item = &'a Solid>) -> Self {
        let solids = solids.into_iter().enumerate();
        let bodies = solids.flat_map(|(place, solid)| {
            Body::all(solid)
                .into_iter()
                .map(move |body| Body { place, ..body })
        });
        Self {
            bodies: bodies.collect(),
            ..Self::default()
        }
        .in_order()
    }

    /// Finds out in which order the library of shapes goes through the bodies.
    fn in_order(mut self) -> Self {
        self.bodies.still.change().sort_by_key(|body| body.place);
        self.guests
            .sort_by_key(|guest| (guest.place, guest.is_after));
        let guests = self
            .guests
            .iter()
            .map(|guest| (guest.place, if guest.is_after { 2 } else { 0 }, guest.room));
        let mut all: Vec<_> = guests
            .chain(
                self.bodies
                    .still
                    .iter()
                    .map(|body| (body.place, 1, body.room)),
            )
            .collect();
        all.sort_by_key(|(place, rank, _)| (*place, *rank));
        let rooms: Vec<_> = all.iter().map(|(.., room)| *room).collect();
        self.bodies.order = Order::new(&rooms).apart(all.iter().map(|(_, rank, _)| *rank == 1));
        self
    }

    /// Adds boxes that stop nothing, but belong to the tree of the library of shapes too. Each comes with the place of the next body among all that a
    /// map adds, with who touches it, and with the number of its zone.
    pub fn among<'a>(
        mut self,
        guests: impl IntoIterator<Item = (usize, &'a Solid, Touch, usize)>,
    ) -> Self {
        self.guests.extend(
            guests
                .into_iter()
                .map(|(place, solid, touch, zone)| Guest::before(place, solid, touch, zone)),
        );
        self.in_order()
    }

    /// Adds meshes without numbers along at least one axis, each with its place among all that the map adds and the box around it. No way meets them,
    /// but they hide others from the tree of the library.
    pub fn with_voids(mut self, voids: impl Iterator<Item = (usize, [Point; 2])>) -> Self {
        self.guests
            .extend(voids.map(|(place, room)| Guest::void(place, room)));
        self.is_void = self.guests.iter().any(Guest::is_void);
        self.in_order()
    }

    /// Returns a search, if there is a mesh without numbers. Else, it finds everything that it meets.
    fn search(&self, probe: impl FnOnce() -> Probe) -> Option<Probe> {
        self.is_void.then(probe)
    }

    /// Tells whether a search gets to a thing in the tree of the library, which is a number, and whether that is one of those that stop nothing.
    fn opens(&self, thing: (bool, usize), probe: Option<&Probe>) -> bool {
        probe.is_none_or(|probe| self.bodies.order.opens(thing, probe))
    }

    /// Tells whether a search finds the zone with a number, which a mesh without numbers can hide.
    pub fn notices(&self, zone: usize, probe: impl FnOnce() -> Probe) -> bool {
        let probe = self.search(probe);
        let mut own = self
            .guests
            .iter()
            .enumerate()
            .filter(|(_, guest)| guest.zone == Some(zone));
        probe.is_none() || own.any(|(index, _)| self.opens((true, index), probe.as_ref()))
    }

    /// Returns only what is at some places among all that a map adds. The library still goes through it as if everything was there.
    pub fn only(&self, stays: impl Fn(usize) -> bool) -> Self {
        let bodies = self
            .bodies
            .still
            .iter()
            .filter(|body| stays(body.place))
            .cloned();
        let mut own = Self {
            bodies: bodies.collect(),
            veils: self
                .veils
                .iter()
                .filter(|body| stays(body.place))
                .cloned()
                .collect(),
            guests: self.guests.clone(),
            is_void: self.is_void,
            is_joined: self.is_joined,
        };
        own.bodies.order = self
            .bodies
            .order
            .clone()
            .only(self.bodies.still.iter().map(|body| stays(body.place)));
        own
    }

    /// Returns how far a point can move in a direction of length 1 until it gets into something.
    /// What it is already in does not count.
    pub fn way(&self, from: Point, direction: Point) -> Option<f64> {
        self.meet(from, direction).map(|(way, _)| way)
    }

    /// Returns the same, unless it is farther than a limit.
    pub fn way_within(&self, from: Point, direction: Point, limit: f64) -> Option<f64> {
        self.meet_within(from, direction, limit).map(|(way, _)| way)
    }

    /// Tells whether nothing is in a box between two corners or counts as near it, by the boxes around everything. If so, no line meets anything in it.
    pub fn is_empty(&self, [low, high]: [Point; 2]) -> bool {
        let gets_to = |room: &Room| {
            let [first, last] = near(*room);
            let axes = first.axes().into_iter().zip(last.axes());
            let own = low.axes().into_iter().zip(high.axes());
            axes.zip(own)
                .all(|((first, last), (low, high))| first <= high && low <= last)
        };
        let still = &self.bodies.still;
        let is_in = |_: usize, body: &Body| gets_to(&[body.low, body.high]);
        !self.can_change() && !still.any(gets_to, is_in)
    }

    /// Returns how far that is, and the direction out of the side that the point meets.
    pub fn meet(&self, from: Point, direction: Point) -> Option<(f64, Point)> {
        self.meet_within(from, direction, f64::INFINITY)
    }

    /// Returns the same, unless it is farther away than a limit. Whoever only wants to know whether something is that close does not have to look for the rest.
    fn meet_within(&self, from: Point, direction: Point, limit: f64) -> Option<(f64, Point)> {
        let inverse = Point::from(direction.axes().map(f64::recip));
        let next = |nearest: Option<(f64, Point)>, room: &Room, body: &Body| {
            let most = nearest.map_or(limit, |(way, _)| way);
            let is_open = way_to(*room, from, inverse) <= most;
            let found = is_open.then(|| body.meet(from, direction)).flatten();
            let is_first = |way: f64| way < most || nearest.is_none() && way <= limit;
            found.filter(|(way, _)| is_first(*way)).or(nearest)
        };
        let still = &self.bodies.still;
        let found = if [direction.x, direction.y] == [0.0; 2] {
            let bodies = still.over(from, 0.0);
            bodies.fold(None, |nearest, body| {
                next(nearest, &[body.low, body.high], body)
            })
        } else {
            let way = |room: &Room| way_to(*room, from, inverse);
            let meet = |room: &Room, body: &Body, most: f64| {
                let is_open = way(room) <= most;
                is_open.then(|| body.meet(from, direction)).flatten()
            };
            still
                .first(limit, way, meet)
                .map(|(way, _, side)| (way, side))
        };
        self.bodies.loose().fold(found, |nearest, body| {
            next(nearest, &[body.low, body.high], &body)
        })
    }

    /// Returns the outlines of everything between two heights, each at some height or the nearest one that
    /// it has.
    pub fn outlines(&self, ends: [f64; 2], height: f64) -> Vec<Outline> {
        let bodies = self.between(ends);
        bodies
            .map(|body| body.outline(height, None).collect())
            .collect()
    }

    /// Returns everything between two heights that never changes.
    fn between(&self, [low, high]: [f64; 2]) -> impl Iterator<Item = &Body> {
        let bodies = self.bodies.still.iter();
        bodies.filter(move |body| !body.sides.is_empty() && body.low.z < high && body.high.z > low)
    }

    /// Tells whether the upper side of something is steeper than one angle in degrees, but not than another.
    pub fn has_slope(&self, [low, high]: [f64; 2]) -> bool {
        let heights = [high, low].map(|angle| angle.to_radians().cosine());
        let mut sides = self.bodies.still.iter().flat_map(|body| &body.sides);
        sides.any(|(normal, _)| (heights[0]..heights[1]).contains(&normal.z))
    }

    /// Tells whether something is around a point.
    pub fn contains(&self, point: Point) -> bool {
        let mut bodies = self.bodies.over(point, 0.0);
        bodies.any(|body| body.contains(point))
    }

    /// Tells whether a ball around a point touches anything.
    pub fn touch(&self, middle: Point, radius: f64) -> bool {
        let ball = Capsule::ball(middle, radius);
        let search = self.search(|| Probe::staying(&ball));
        let mut bodies = self.bodies.around(&ball, Point::default(), None);
        bodies.any(|(index, body)| {
            self.opens((false, index), search.as_ref()) && body.is_within(middle, radius)
        })
    }

    /// Tells whether a ball around a point touches a side that does not look along a direction.
    pub fn faces_back(&self, middle: Point, radius: f64, direction: Point) -> bool {
        self.bodies
            .iter()
            .any(|body| body.faces_back(middle, radius, direction))
    }

    /// Tells whether everything has a flat side with all points in front of it, so that nobody who
    /// only gets to these points and between them touches anything.
    pub fn is_behind(&self, points: &[Point]) -> bool {
        self.bodies.iter().all(|body| body.is_behind(points))
    }

    /// Returns the heights at which something is above or below a point, with
    /// the lowest first. Touching bodies count as one.
    pub fn column(&self, x: f64, y: f64) -> Vec<Range> {
        let bodies = self.bodies.iter();
        let mut found: Vec<_> = bodies.filter_map(|body| body.column(x, y)).collect();
        found.sort_by(|a, b| a.min.total_cmp(&b.min));
        let mut merged: Vec<Range> = Vec::new();
        for next in found {
            match merged.last_mut() {
                Some(last) if next.min <= last.max + SCENARIO.map.touch => {
                    last.max = last.max.max(next.max)
                }
                _ => merged.push(next),
            }
        }
        merged
    }
}

#[cfg(test)]
mod tests;
