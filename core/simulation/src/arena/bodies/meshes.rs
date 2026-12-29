//! The bodies of the meshes that a model puts on the shapes of a character (`DefaultStaticCharacterModelBP` of KovaaKs, docs/porting-followup.md,
//! C-114). They come from the files of the game. A body like that has flat sides, so that a ball is no ball there.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::depths::Core;
use super::{Corners, Mold};
use geometry::gaps::gap;
use geometry::mesh::Placement;
use geometry::space::{Point, Rotation};
use physics::PHYSICS;
use physics::obstacles::{Hull, Ray, sweep};

/// The most sides that it gives one, of which each has a number of one byte.
const SIDES: usize = 256;

/// The most corners that the library of shapes gives a convex body (0x18009ddd0 in the `PhysX3Common_x64.dll` of KovaaKs).
pub(super) const MOST: usize = 255;

/// A mesh on a shape.
#[derive(Debug, Clone, PartialEq)]
pub struct Cloth {
    /// Its body.
    hull: Hull,
    /// The farthest of its corners from its origin.
    reach: f64,
    /// How it is turned on its character.
    turn: Rotation,
}

/// The meshes that a model puts on all shapes. One without a body of its own keeps the usual one.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Dress {
    /// Those of the body and the head of a box.
    pub block: [Option<Cloth>; 2],
    /// Those of the body and the head of a ball.
    pub ball: [Option<Cloth>; 2],
    /// Those of the body, the head, the upper and the lower ball of a cylinder.
    pub cylinder: [Option<Cloth>; 4],
}

/// The meshes that a character wears. Two are the same if they are at the same place in memory.
#[derive(Debug, Clone, Copy)]
pub struct Worn(&'static Dress);

/// The meshes on all shapes, as a character wears them. The order is that of [`Dress`].
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Clothes {
    /// Those of the body and the head of a box.
    pub block: [Option<&'static Cloth>; 2],
    /// Those of the body and the head of a ball.
    pub ball: [Option<&'static Cloth>; 2],
    /// Those of the body, the head, the upper and the lower ball of a cylinder.
    pub cylinder: [Option<&'static Cloth>; 4],
}

/// A mesh on a character: its own axes with their lengths, which are at right angles to each other.
#[derive(Debug, Clone, Copy)]
pub struct Shaped {
    /// The mesh.
    cloth: &'static Cloth,
    /// Where its origin is.
    place: Point,
    /// Where a unit of each of its own axes leads.
    axes: [Point; 3],
}

/// Returns the way that moves a ball out of a body with round edges, by the corners that are left without these and by how much the edges are round.
/// That leads away from the nearest place of what is left. At a corner, the ball can be in front of the round edge already, and then it only has
/// almost no way to go. There is no answer if the middle of the ball is in what is left.
pub(super) fn round_way(left: &[Point], margin: f64, place: Point, radius: f64) -> Option<Point> {
    let step = gap(&[place], left);
    let far = step.length();
    let touch = PHYSICS.obstacles_capsules.touch;
    (far > touch).then(|| step.unit() * -(radius + margin - far).max(touch))
}

impl Cloth {
    /// Returns a mesh with a body that is turned on its character, unless the body has more corners or sides than the library allows.
    pub fn new(hull: Hull, turn: Rotation) -> Option<Self> {
        let reach = hull
            .corners
            .iter()
            .map(|corner| corner.length())
            .fold(0.0, f64::max);
        let is_fine = hull.corners.len() <= MOST
            && hull.sides.len() <= SIDES
            && hull.meets.len() == hull.corners.len();
        is_fine.then_some(Self { hull, reach, turn })
    }

    /// Returns the middle of its body, seen from its place on a character that looks along the x axis, if it had these scales to the sides and upwards as that
    /// was made (0x1434d9e30).
    pub(super) fn core(&self, [wide, high]: [f64; 2]) -> Point {
        self.turn
            .apply(self.hull.middle.scaled(Point::new(wide, wide, high)))
    }

    /// Returns it on a character with its middle there, that looks to one side and has another side to its right, with its scales to the sides and
    /// upwards.
    pub(super) fn on(
        &'static self,
        place: Point,
        [ahead, right]: [Point; 2],
        [wide, high]: [f64; 2],
    ) -> Shaped {
        let sizes = [wide, wide, high];
        let level = |own: Point| ahead * own.x + right * own.y + Point::new(0.0, 0.0, own.z);
        let own = self.turn.axes();
        Shaped {
            cloth: self,
            place,
            axes: [0, 1, 2].map(|axis| level(own[axis]) * sizes[axis]),
        }
    }
}

impl Worn {
    /// Lets a character wear some meshes, which stay there until the program ends.
    pub fn new(dress: &'static Dress) -> Self {
        Self(dress)
    }

    /// Returns all of them.
    pub(super) fn all(self) -> Clothes {
        let Dress {
            block,
            ball,
            cylinder,
        } = self.0;
        Clothes {
            block: block.each_ref().map(Option::as_ref),
            ball: ball.each_ref().map(Option::as_ref),
            cylinder: cylinder.each_ref().map(Option::as_ref),
        }
    }
}

impl Clothes {
    /// Returns all meshes, those of a box first and those of a cylinder last.
    fn all(self) -> impl Iterator<Item = Option<&'static Cloth>> {
        self.block.into_iter().chain(self.ball).chain(self.cylinder)
    }

    /// Tells for each of them whether it has the same body as that of another model.
    pub(super) fn is_same(self, other: &Self) -> impl Iterator<Item = bool> {
        let hull = |cloth: Option<&'static Cloth>| cloth.map(|cloth| &cloth.hull);
        self.all()
            .zip(other.all())
            .map(move |(own, other)| hull(own) == hull(other))
    }

    /// Tells for each of them whether the body of the shape is a ball. The shapes without a mesh here are boxes, the body of a cylinder and balls.
    pub(super) fn balls(self) -> impl Iterator<Item = bool> {
        let round = [false, false, true, true, false, true, true, true];
        self.all()
            .zip(round)
            .map(|(cloth, is_round)| is_round && cloth.is_none())
    }
}

impl PartialEq for Worn {
    /// Tells whether both are the same place in memory, which is much faster than a look at all corners.
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.0, other.0)
    }
}

impl PartialEq for Shaped {
    /// Tells whether both are the same mesh at the same place.
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.cloth, other.cloth)
            && self.place == other.place
            && self.axes == other.axes
    }
}

impl Shaped {
    /// Returns its form and where that is.
    pub(super) fn mold(&self) -> (Mold, Placement) {
        let place = Placement {
            position: self.place,
            rotation: Rotation::from_axes(self.axes.map(Point::unit)),
            scale: Point::from(self.axes.map(|axis| axis.length())),
        };
        (Mold::Cloth(&self.cloth.hull), place)
    }

    /// Returns it somewhere else, for something that moves all places in the same way.
    pub(super) fn moved(self, place: impl Fn(Point) -> Point) -> Self {
        let own = place(self.place);
        Self {
            place: own,
            axes: self.axes.map(|axis| place(self.place + axis) - own),
            ..self
        }
    }

    /// Writes all of its corners into a list with enough room, and returns them.
    fn corners<'a>(&self, room: &'a mut [Point; MOST]) -> &'a [Point] {
        let own = &self.cloth.hull.corners;
        for (corner, own) in room.iter_mut().zip(own) {
            *corner = self.place + self.lead(*own);
        }
        &room[..own.len()]
    }

    /// Returns where a way leads that is seen from its axes.
    fn lead(&self, own: Point) -> Point {
        let [ahead, right, up] = self.axes;
        ahead * own.x + right * own.y + up * own.z
    }

    /// Returns a way as it is seen from its axes. An axis without a length has no way along it.
    fn own(&self, way: Point) -> Point {
        let [x, y, z] = self.shares().map(|axis| axis.dot(way));
        Point::new(x, y, z)
    }

    /// Returns its axes divided by the squares of their lengths.
    fn shares(&self) -> [Point; 3] {
        self.axes
            .map(|axis| axis * axis.dot(axis).max(f64::MIN_POSITIVE).recip())
    }

    /// Returns the direction out of each side, and how far away this side is in it.
    pub(super) fn faces(&self) -> impl Iterator<Item = (Point, f64)> + Clone + '_ {
        let [ahead, right, up] = self.shares();
        self.cloth.hull.sides.iter().map(move |side| {
            let bent = ahead * side.normal.x + right * side.normal.y + up * side.normal.z;
            let share = bent.length().max(f64::MIN_POSITIVE).recip();
            let out = bent * share;
            (out, side.distance * share + out.dot(self.place))
        })
    }

    /// Returns the middle of a ball around it, and the radius of that.
    pub(super) fn ball(&self) -> (Point, f64) {
        (self.place, self.reach())
    }

    /// Returns how far it reaches from its origin at most.
    fn reach(&self) -> f64 {
        let longest = self
            .axes
            .iter()
            .map(|axis| axis.dot(*axis))
            .fold(0.0, f64::max)
            .sqrt();
        self.cloth.reach * longest
    }

    /// Tells whether something round can touch it on a straight way, as far as a ball around all of it tells.
    pub(super) fn is_near(&self, [from, to]: [Point; 2], radius: f64) -> bool {
        gap(&[self.place], &[from, to]).length() <= self.reach() + radius
    }

    /// Tells whether a place is in it.
    fn holds(&self, place: Point) -> bool {
        let own = self.own(place - self.place);
        self.cloth
            .hull
            .sides
            .iter()
            .all(|side| side.normal.dot(own) <= side.distance)
    }

    /// Returns how far away a line meets it, and the direction out of it there. The library moves the line to the mesh for that, but keeps its
    /// length.
    pub(super) fn cut(&self, ray: &Ray) -> Option<(f64, Point)> {
        if !self.is_near([ray.from, ray.from + ray.direction * ray.length], 0.0) {
            return None;
        }
        let own = Ray {
            from: self.own(ray.from - self.place),
            direction: self.own(ray.direction),
            ..*ray
        };
        let sides = self
            .cloth
            .hull
            .sides
            .iter()
            .map(|side| (side.normal, side.distance, 1.0));
        match own.convex(sides)? {
            (_, None) => ray.inside(),
            (far, Some(index)) => self.faces().nth(index).map(|(out, _)| (far, out)),
        }
    }

    /// Returns the part of a way after which a ball meets it, and the direction out of it there, if it does and is not in it before.
    pub(super) fn stop(&self, place: Point, radius: f64, way: Point) -> Option<(f64, Point)> {
        if !self.is_near([place, place + way], radius) {
            return None;
        }
        sweep(
            |step| [place + step],
            self.corners(&mut [Point::default(); MOST]),
            radius,
            way,
        )
    }

    /// Returns the shortest step from a place to it. It is nothing if the place is in it.
    pub(super) fn step_from(&self, place: Point) -> Point {
        gap(&[place], self.corners(&mut [Point::default(); MOST]))
    }

    /// Returns the way that moves a ball out of it that begins in it, as the library looks for it. If that finds none, the nearest side counts.
    pub(super) fn way_out(&self, place: Point, radius: f64) -> Option<Point> {
        let axes = self.axes.map(Point::unit);
        let [x, y, z] = axes.map(|axis| axis.dot(place - self.place));
        let Some((out, depth)) = Core::new(&self.cloth.hull, self.axes.map(Point::length))
            .way_out(Point::new(x, y, z), radius)
        else {
            return self.leave(place, radius);
        };
        let [ahead, right, up] = axes;
        Some(
            (ahead * out.x + right * out.y + up * out.z)
                * depth.max(PHYSICS.obstacles_capsules.touch),
        )
    }

    /// Returns the shortest way that moves a ball out through one of its sides.
    fn leave(&self, place: Point, radius: f64) -> Option<Point> {
        let ways = self
            .faces()
            .map(|(side, far)| (side, far - side.dot(place)));
        let (side, way) = ways.min_by(|(_, one), (_, other)| one.total_cmp(other))?;
        Some(side * (way + radius))
    }

    /// Tells whether it touches a box.
    pub(super) fn touches(&self, corners: &Corners) -> bool {
        let ends = [corners[0], corners[7]];
        let half = (ends[1] - ends[0]).length() / 2.0;
        let near = self.is_near([(ends[0] + ends[1]) * 0.5; 2], half);
        near && gap(self.corners(&mut [Point::default(); MOST]), corners).length() <= 0.0
    }

    /// Tells whether a ball touches it that goes straight from one place to another. Without a radius, it stays where it is.
    pub(super) fn meets(&self, way: &[Point; 2], radius: f64) -> bool {
        if !self.is_near(*way, radius) {
            return false;
        }
        if radius <= 0.0 {
            return self.holds(way[0]);
        }
        gap(self.corners(&mut [Point::default(); MOST]), way).length() <= radius
    }
}
