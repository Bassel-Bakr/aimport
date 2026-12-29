//! Solids that move, turn, grow and vanish while others are around them, such as the containers of Aimbeast.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::columns::Still;
use super::pushes::numbers;
use super::{Body, Capsule, Frame, Obstacles, Order};
use geometry::GEOMETRY;
use geometry::maths::Maths;
use geometry::mesh::Placement;
use geometry::solid::Solid;
use geometry::space::{Point, Rotation, bounds};
use geometry::turns::Turn;
use std::ops::Deref;
use std::sync::{PoisonError, RwLock, RwLockReadGuard};

/// The bodies of some solids.
#[derive(Debug, Clone, Default)]
pub(super) struct Bodies {
    /// Those that never change.
    pub still: Still,
    /// Those that can.
    pub loose: Vec<Loose>,
    /// The order in which the library of shapes goes through those that never change. The others come after them.
    pub order: Order,
}

/// A body that can change.
#[derive(Debug)]
pub(super) struct Loose {
    /// The number of the thing to which it belongs.
    pub thing: usize,
    /// How it is where nothing has moved, turned or stretched it.
    pub shape: Body,
    /// How it is turned at first, and the numbers of that in the file, if the game tells them.
    pub first: Option<(Rotation, Turn)>,
    /// How it is now.
    now: RwLock<Now>,
}

/// How a body that can change is now.
#[derive(Debug, Clone)]
pub(super) struct Now {
    /// The body.
    pub body: Body,
    /// Whether it is there.
    pub is_there: bool,
    /// Where somebody has put it last.
    place: Option<Placement>,
    /// Where it was at the end of the last frame.
    last: Option<Placement>,
    /// How fast it moved and turned in the last frame.
    pace: Pace,
}

/// How fast a thing moved and turned in a frame. The physics only finds that out at the end of it, from the way and the shorter turn between the places
/// at both of its ends (0x18011a880 of `PhysX3_x64`, which 0x142e97570 and 0x142e97350 of Aimbeast ask for).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Pace {
    /// How fast its middle moved.
    pub speed: Point,
    /// The axis around which it turned, as long as the angle in radians per second.
    pub turn: Point,
}

impl Pace {
    /// Returns that of a thing that was at two places at the ends of a frame.
    fn between([before, after]: [Placement; 2], frame: f64) -> Self {
        let speed = (after.position - before.position) * (1.0 / frame);
        if before.rotation == after.rotation {
            return Self {
                speed,
                ..Self::default()
            };
        }
        let [old, new] =
            [before.rotation, after.rotation].map(|it| (Point::new(it.x, it.y, it.z), it.w));
        let axis = new.0 * old.1 - old.0 * new.1 - new.0.cross(old.0);
        let part = new.1 * old.1 + new.0.dot(old.0);
        let (axis, part) = if part < 0.0 {
            (axis * -1.0, -part)
        } else {
            (axis, part)
        };
        let far = axis.length();
        let turn = if far > 0.0 {
            axis * (2.0 * far.arctangent_over(part) / far / frame)
        } else {
            Point::default()
        };
        Self { speed, turn }
    }
}

impl Clone for Loose {
    /// Copies it as it is now.
    fn clone(&self) -> Self {
        Self {
            thing: self.thing,
            shape: self.shape.clone(),
            first: self.first,
            now: RwLock::new(self.look().clone()),
        }
    }
}

impl Loose {
    /// Returns a body of a thing with a number that is not there yet, as it is where nothing has moved, turned or stretched it.
    pub fn new(thing: usize, shape: Body) -> Self {
        Self {
            thing,
            first: None,
            now: RwLock::new(Now {
                body: shape.clone(),
                is_there: false,
                place: None,
                last: None,
                pace: Pace::default(),
            }),
            shape,
        }
    }

    /// Forgets where it was, so that it becomes a copy of its shape that is not there.
    pub fn begin(&mut self) {
        self.now = Self::new(self.thing, self.shape.clone()).now;
    }

    /// Returns the numbers with which the engine gets a turn of it: those of the file as long as it is turned as it was at first.
    fn turn(&self, turn: Rotation) -> Turn {
        self.first
            .filter(|(first, _)| *first == turn)
            .map_or_else(|| numbers(turn), |(_, own)| own)
    }

    /// Returns how it is now.
    pub fn look(&self) -> RwLockReadGuard<'_, Now> {
        self.now.read().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A body that somebody looks at.
pub(super) enum Held<'a> {
    /// One that never changes.
    Still(&'a Body),
    /// One that can.
    Loose(RwLockReadGuard<'a, Now>),
}

impl Deref for Held<'_> {
    type Target = Body;

    fn deref(&self) -> &Body {
        match self {
            Self::Still(body) => body,
            Self::Loose(now) => &now.body,
        }
    }
}

impl FromIterator<Body> for Bodies {
    /// Collects bodies that never change.
    fn from_iter<I: IntoIterator<Item = Body>>(bodies: I) -> Self {
        let mut still = Vec::new();
        still.extend(bodies);
        Self {
            still: still.into(),
            loose: Vec::new(),
            order: Order::default(),
        }
    }
}

impl Bodies {
    /// Returns all that are there.
    pub fn iter(&self) -> impl Iterator<Item = Held<'_>> {
        self.still.iter().map(Held::Still).chain(self.loose())
    }

    /// Returns all that are there and may be this close to an upright line through a place. None of the others is.
    pub fn over(&self, place: Point, reach: f64) -> impl Iterator<Item = Held<'_>> {
        self.still
            .over(place, reach)
            .map(Held::Still)
            .chain(self.loose())
    }

    /// Returns all that are there and may touch a capsule on a way, but not those of the thing with a number. None of the others does. Each has its number
    /// among all that [`Self::iter_but`] returns.
    pub fn around(
        &self,
        capsule: &Capsule,
        way: Point,
        thing: Option<usize>,
    ) -> impl Iterator<Item = (usize, Held<'_>)> {
        let [wide, deep, _] = capsule.reach();
        let reach = (wide + way.x.abs()).max(deep + way.y.abs());
        let still = self.still.around(capsule.middle, reach);
        let still = still.map(|(index, body)| (index, Held::Still(body)));
        still.chain((self.still.len()..).zip(self.loose_but(thing)))
    }

    /// Returns those that can change and are there.
    pub fn loose(&self) -> impl Iterator<Item = Held<'_>> {
        self.loose_but(None)
    }

    /// Returns those that can change and are there, but not those of the thing with a number.
    fn loose_but(&self, thing: Option<usize>) -> impl Iterator<Item = Held<'_>> {
        let loose = self
            .loose
            .iter()
            .filter(move |body| thing != Some(body.thing));
        loose
            .map(Loose::look)
            .filter(|now| now.is_there)
            .map(Held::Loose)
    }

    /// Returns all that are there, but not those of the thing with a number.
    pub fn iter_but(&self, thing: Option<usize>) -> impl Iterator<Item = Held<'_>> {
        self.still
            .iter()
            .map(Held::Still)
            .chain(self.loose_but(thing))
    }
}

impl Body {
    /// Returns how much a place stretches it along each axis, so that it has at least some length there.
    pub(super) fn scale_at(&self, place: &Placement, thinnest: f64) -> [f64; 3] {
        let sizes = (self.high - self.low).axes();
        std::array::from_fn(|axis| {
            let scale = place.scale.axes()[axis];
            scale.abs().max(thinnest / sizes[axis]).copysign(scale)
        })
    }

    /// Becomes a copy of a body that something moves, turns and stretches. It has at least some length along each axis.
    pub(super) fn follow(&mut self, shape: &Self, place: &Placement, thinnest: f64) {
        let scale = shape.scale_at(place, thinnest);
        let shares = Point::from(scale.map(f64::recip));
        let scale = Point::from(scale);
        self.corners.clear();
        let corners = shape.corners.iter().map(|corner| corner.scaled(scale));
        self.corners
            .extend(corners.map(|corner| place.position + place.rotation.apply(corner)));
        self.sides.clear();
        self.sides
            .extend(shape.sides.iter().map(|(normal, distance)| {
                let bent = normal.scaled(shares);
                let share = bent.length().recip();
                let normal = place.rotation.apply(bent * share);
                (normal, distance * share + normal.dot(place.position))
            }));
        self.shares.clear();
        let paces = shape.shares.iter().zip(&shape.sides);
        self.shares
            .extend(paces.map(|(share, (normal, _))| share * normal.scaled(shares).length()));
        for (side, own) in self.faces.iter_mut().zip(&shape.faces) {
            side.follow(own, scale, place);
        }
        self.frame = Frame::from(&Placement { scale, ..*place });
        self.core.fit(scale, &self.sides);
        (self.low, self.high) = bounds(&self.corners);
    }
}

impl Obstacles {
    /// Adds the solids of a thing with a number, as they are where nothing has moved, turned or stretched them. They are not there until
    /// somebody puts them somewhere.
    pub fn add<'a>(&mut self, thing: usize, solids: impl Iterator<Item = &'a Solid>) {
        let solids = solids.enumerate();
        let shapes = solids.flat_map(|(place, solid)| {
            Body::all(solid)
                .into_iter()
                .map(move |body| Body { place, ..body })
        });
        self.bodies
            .loose
            .extend(shapes.map(|shape| Loose::new(thing, shape)));
    }

    /// Puts the solids of a thing somewhere, or takes them away.
    pub fn put(&self, thing: usize, place: Option<&Placement>) {
        for body in self.bodies.loose.iter().filter(|body| body.thing == thing) {
            let mut now = body.now.write().unwrap_or_else(PoisonError::into_inner);
            now.is_there = place.is_some();
            if let Some(place) = place {
                now.place = Some(*place);
                now.body.follow(&body.shape, place, GEOMETRY.mesh.thinnest);
                now.body.frame = now.body.frame.facing(body.turn(place.rotation));
            }
        }
    }

    /// Returns where a thing is that can change, if it is there and consists of anything.
    pub fn place(&self, thing: usize) -> Option<Placement> {
        let body = self.bodies.loose.iter().find(|body| body.thing == thing)?;
        let now = body.look();
        now.place.filter(|_| now.is_there)
    }

    /// Begins a frame that is this long, in which its things can be put somewhere else. Until its end, they count as so fast as they were in the last one.
    pub fn begin_frame(&self, frame: f64) {
        for body in &self.bodies.loose {
            let mut now = body.now.write().unwrap_or_else(PoisonError::into_inner);
            let ends = now.last.zip(now.place);
            now.pace = ends.map_or_else(Pace::default, |(before, after)| {
                Pace::between([before, after], frame)
            });
            now.last = now.place;
        }
    }

    /// Returns how fast a thing that can change moved and turned in the last frame.
    pub fn pace(&self, thing: usize) -> Option<Pace> {
        let body = self.bodies.loose.iter().find(|body| body.thing == thing)?;
        let pace = body.look().pace;
        Some(pace)
    }

    /// Tells whether anything in it can change, so that nobody may remember what is around them.
    pub fn can_change(&self) -> bool {
        !self.bodies.loose.is_empty()
    }
}
