//! Lines and balls on their way through a map, also those that begin inside of something (0x142b0afd0 and 0x142b0c240 in KovaaKs, and
//! what its library of shapes does for them).

use super::piles::{Kind, Pile};
use super::shells::Contact;
use super::{Body, Capsule, Obstacles, Probe, Ray, Room, way_to};
use crate::PHYSICS;
use geometry::solid::Solid;
use geometry::space::Point;

/// What is behind the sides of a solid for whatever is already in there.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Filling {
    /// It is solid all through.
    #[default]
    Full,
    /// Nothing. Its sides are triangles that only stop what comes from outside.
    Open,
    /// Nothing. Its sides are triangles that stop things from inside too.
    Closed,
}

/// What a ball meets on a way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stop {
    /// After which part of the way.
    pub part: f64,
    /// The direction out of it.
    pub out: Point,
    /// The direction out of the side of it that stops the ball.
    pub side: Point,
    /// How far the ball was in it before the way began, if it was.
    pub depth: Option<f64>,
}

/// Something that a ball is in from the beginning.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Halt {
    /// Something of the map.
    Wall(Stop),
    /// One of the others that somebody else knows, with its number.
    Other(usize),
}

impl Stop {
    /// Returns what a ball meets on its way, for the part of that, and the directions out of it and out of the side.
    fn ahead(part: f64, [out, side]: [Point; 2]) -> Self {
        Self {
            part,
            out,
            side,
            depth: None,
        }
    }

    /// Returns what a ball is in from the beginning, for the direction and the length of the way out of that.
    fn around((out, depth): (Point, f64)) -> Self {
        Self {
            part: 0.0,
            out,
            side: out,
            depth: Some(depth),
        }
    }

    /// Returns how far along a way of some length it is, less than nothing if the ball is in it before.
    fn far(&self, length: f64) -> f64 {
        self.depth.map_or(self.part * length, |depth| -depth)
    }
}

impl From<Contact> for Stop {
    /// Takes what a ball meets of flat sides.
    fn from(contact: Contact) -> Self {
        Self {
            part: contact.time,
            out: contact.normal,
            side: contact.side,
            depth: contact.depth,
        }
    }
}

impl Body {
    /// Returns how far away a line meets the body, and the direction out of the side there. A line that begins in a full body is there at once, and that
    /// direction leads back then (0x18002e980 and 0x18002f7d0 in the library, and 0x180030350 for triangles).
    pub(super) fn cut(&self, ray: &Ray) -> Option<(f64, Point)> {
        if self.is_hollow() {
            return self.cross(ray.from, ray.direction);
        }
        if let (true, Ok(corners)) = (self.is_box, self.corners.as_slice().try_into()) {
            return ray.block(corners);
        }
        let shares = self.shares.iter().copied().chain(std::iter::repeat(1.0));
        let (far, side) = ray.convex(
            self.sides
                .iter()
                .zip(shares)
                .map(|((out, distance), share)| (*out, *distance, share)),
        )?;
        side.map_or_else(
            || ray.inside(),
            |side| self.sides.get(side).map(|(out, _)| (far, *out)),
        )
    }

    /// Returns the same by all sides in one way, without the small distances for which the library makes up.
    fn part(&self, ray: &Ray) -> Option<(f64, Point)> {
        let (from, direction) = (ray.from, ray.direction);
        if self.is_hollow() {
            return self.cross(from, direction);
        }
        let is_inside = self
            .sides
            .iter()
            .all(|(normal, distance)| normal.dot(from) <= *distance);
        if is_inside {
            Some((0.0, direction * -1.0))
        } else {
            self.meet(from, direction)
        }
    }

    /// Returns the same for a line that asks for triangles.
    fn look(&self, from: Point, direction: Point) -> Option<(f64, Point)> {
        if self.faces.is_empty() {
            self.meet(from, direction)
        } else {
            self.cross(from, direction)
        }
    }

    /// Returns what a ball meets of the body on a way, if it does.
    fn halt(&self, ball: &Capsule, way: Point) -> Option<Stop> {
        if self.is_hollow() {
            return self.graze(ball, way).map(Stop::from);
        }
        let around = self
            .exit(ball)
            .map(|(out, depth, _)| Stop::around((out, depth)));
        around.or_else(|| {
            let (part, out) = self.stop(ball, way)?;
            let point = ball.middle + way * part - out * ball.radius;
            Some(Stop::ahead(part, [out, self.side(way, out, point)]))
        })
    }

    /// Returns the same if the ball only touches the body before, but with the way out that the engine finds then (0x142b17780).
    fn settled(&self, ball: &Capsule, stop: Stop) -> Stop {
        if stop.depth == Some(0.0) {
            Stop::around(self.way_away(ball))
        } else {
            stop
        }
    }
}

/// A solid with what the library of shapes knows of it.
#[derive(Debug, Clone, Copy)]
pub struct Block<'a> {
    /// Its place among all that the map adds.
    pub place: usize,
    /// The place of the first solid of its mesh.
    pub mesh: usize,
    /// The solid.
    pub solid: &'a Solid,
    /// What is behind its sides.
    pub filling: Filling,
    /// How long its mesh is along each of its axes, in any unit, before anything stretches it.
    pub lengths: Point,
}

impl Obstacles {
    /// Tells whether a line meets something that asks for triangles, as looks do. All meshes have some for these, which only stop it from
    /// outside unless they work from both sides (0x142ec7d00 and 0x142ea2320).
    pub fn stops_look(&self, from: Point, way: Point) -> bool {
        let (length, direction) = (way.length(), way.unit());
        let inverse = Point::from(direction.axes().map(f64::recip));
        let is_met = |body: &Body| {
            let is_near = body.way_to_box(from, inverse) <= length;
            is_near
                && body
                    .look(from, direction)
                    .is_some_and(|(far, _)| far <= length)
        };
        let search = self.search(|| Probe::line(from, way));
        let stops = |index: usize, body: &Body| {
            self.opens((false, index), search.as_ref()) && !body.is_veiled && is_met(body)
        };
        let gets_to = |room: &Room| way_to(*room, from, inverse) <= length;
        let mut loose = (self.bodies.still.len()..).zip(self.bodies.loose());
        length > PHYSICS.obstacles_traces.least
            && (self.bodies.still.any(gets_to, stops)
                || loose.any(|(index, body)| stops(index, &body))
                || self.veils.iter().any(is_met))
    }

    /// Returns the part of a way after which a line meets something, and the direction out of that, if it does. One that is hardly long
    /// meets nothing (0x142b0afd0).
    pub fn line(&self, from: Point, way: Point) -> Option<(f64, Point)> {
        self.line_by(from, way, Body::cut)
    }

    /// Returns the same for the searches of the converter, which only need to know about how far something is.
    pub fn reach(&self, from: Point, way: Point) -> Option<(f64, Point)> {
        self.line_by(from, way, Body::part)
    }

    /// Returns the same by a rule for how far away a line meets a body.
    fn line_by(
        &self,
        from: Point,
        way: Point,
        cut: impl Fn(&Body, &Ray) -> Option<(f64, Point)>,
    ) -> Option<(f64, Point)> {
        let ray = Ray::new(from, way);
        let length = ray.length;
        if length <= PHYSICS.obstacles_traces.least {
            return None;
        }
        let inverse = Point::from(ray.direction.axes().map(f64::recip));
        let search = self.search(|| Probe::line(from, way));
        let bodies = self.bodies.iter().enumerate();
        let bodies = bodies.filter(|(_, body)| body.way_to_box(from, inverse) <= length);
        let bodies = bodies.filter(|(index, _)| self.opens((false, *index), search.as_ref()));
        let ends = bodies.filter_map(|(index, body)| {
            cut(&body, &ray).map(|(far, out)| (index, far, (far, out)))
        });
        let first = self.bodies.order.first(way, ends);
        first
            .filter(|(far, _)| *far <= length)
            .map(|(far, out)| (far / length, out))
    }

    /// Returns what a ball is in on a way, in the order in which the engine hears of that. The parts of characters are in the same list
    /// (0x142ae6550). Nobody can know where the tree has them, so they are behind the map here. Each comes with its number and the part of the way
    /// before it, or nothing if the ball is in it. No zone answers to a projectile, so there are none in the list.
    pub fn halts(
        &self,
        middle: Point,
        radius: f64,
        way: Point,
        others: impl Iterator<Item = (usize, Option<f64>)>,
    ) -> impl Iterator<Item = Halt> {
        let ball = Capsule::ball(middle, radius);
        let count = self.bodies.still.len() + self.bodies.loose.len();
        let mut found = Pile::default();
        for (index, stop) in self.numbered_halts(middle, radius, way) {
            match stop.depth {
                Some(_) => found.add(index, 0.0, Kind::Inside),
                None => found.add(index, stop.part, Kind::Ahead),
            }
        }
        for (index, part) in others {
            found.add(
                count + index,
                part.unwrap_or_default(),
                if part.is_some() {
                    Kind::Ahead
                } else {
                    Kind::Inside
                },
            );
        }
        if found.is_deep() {
            found.arrange(&self.bodies.order, way);
        }
        (0..found.inside().count()).filter_map(move |place| {
            let index = found.inside().nth(place)?;
            if index >= count {
                return Some(Halt::Other(index - count));
            }
            let stop = self.bodies.iter().nth(index)?.halt(&ball, way)?;
            Some(Halt::Wall(self.settled(index, &ball, stop)))
        })
    }

    /// Returns the same with the number of each body.
    fn numbered_halts(
        &self,
        middle: Point,
        radius: f64,
        way: Point,
    ) -> impl Iterator<Item = (usize, Stop)> {
        let ball = Capsule::ball(middle, radius);
        let (from, to) = (middle.axes(), (middle + way).axes());
        let bodies = self.bodies.iter().enumerate().filter(move |(_, body)| {
            let (low, high) = (body.low.axes(), body.high.axes());
            (0..3).all(|axis| {
                from[axis].min(to[axis]) - radius <= high[axis]
                    && from[axis].max(to[axis]) + radius >= low[axis]
            })
        });
        let search = self.search(|| Probe::moving(&ball, way));
        let bodies = bodies.filter(move |(index, _)| self.opens((false, *index), search.as_ref()));
        bodies.filter_map(move |(index, body)| body.halt(&ball, way).map(|stop| (index, stop)))
    }

    /// Returns what a ball meets first on a way. If it begins in several bodies, that is the first one in the order of the library
    /// (0x142b0c240).
    pub fn first_halt(&self, middle: Point, radius: f64, way: Point) -> Option<Stop> {
        let length = way.length();
        let halts = self.numbered_halts(middle, radius, way);
        let first = self.bodies.order.first(
            way,
            halts.map(|(index, stop)| (index, stop.far(length), (index, stop))),
        );
        first.map(|(index, stop)| self.settled(index, &Capsule::ball(middle, radius), stop))
    }

    /// Returns what a ball meets of the body with a number, as the engine passes it on.
    fn settled(&self, index: usize, ball: &Capsule, stop: Stop) -> Stop {
        self.bodies
            .iter()
            .nth(index)
            .map_or(stop, |body| body.settled(ball, stop))
    }

    /// Returns what a ball meets first on a way that does not already begin in it.
    pub fn next_halt(&self, middle: Point, radius: f64, way: Point) -> Option<Stop> {
        let halts = self
            .numbered_halts(middle, radius, way)
            .filter(|(_, stop)| stop.depth.is_none());
        self.bodies
            .order
            .first(way, halts.map(|(index, stop)| (index, stop.part, stop)))
    }

    /// Tells whether a ball touches anything at a place.
    pub fn holds(&self, middle: Point, radius: f64) -> bool {
        let ball = Capsule::ball(middle, radius);
        let search = self.search(|| Probe::staying(&ball));
        let mut bodies = self
            .bodies
            .iter()
            .enumerate()
            .filter(|(index, _)| self.opens((false, *index), search.as_ref()));
        bodies.any(|(_, body)| body.holds(&ball))
    }
}
