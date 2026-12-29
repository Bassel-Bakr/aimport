//! Finds the ways out of the solids that a capsule reaches into (docs/porting-followup.md, C-063).

use super::{Body, Obstacles};
use crate::PHYSICS;
use geometry::gaps::{gap, gap_to};
use geometry::space::{Point, Rotation, bounds};

/// The axis of an upright capsule.
const UP: Point = Point::new(0.0, 0.0, 1.0);

/// A capsule, which is upright for nearly everybody.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Capsule {
    /// Its middle.
    pub middle: Point,
    /// Its radius.
    pub radius: f64,
    /// Half of its height with its round ends.
    pub half: f64,
    /// The direction from its lower end to its upper one, with a length of 1.
    pub axis: Point,
    /// How the body with it is turned, if somebody knows that. It says the same as the axis, but in the last bits the library of shapes also notices to which
    /// side the body looks.
    pub turn: Option<Rotation>,
    /// By how much the game has made it larger around, which leaves the straight part between its round ends as it was.
    pub coat: f64,
}

impl Capsule {
    /// Returns an upright one with a radius and half of a height.
    pub fn upright(middle: Point, [radius, half]: [f64; 2]) -> Self {
        Self {
            middle,
            radius,
            half,
            axis: UP,
            turn: None,
            coat: 0.0,
        }
    }

    /// Returns it standing upright.
    pub fn stood_up(&self) -> Self {
        Self {
            axis: UP,
            turn: None,
            ..*self
        }
    }

    /// Tells whether it stands upright.
    fn is_upright(&self) -> bool {
        self.axis.z == 1.0
    }

    /// Returns a ball around a place.
    pub(crate) fn ball(middle: Point, radius: f64) -> Self {
        Self {
            middle,
            radius,
            half: radius,
            axis: UP,
            turn: None,
            coat: 0.0,
        }
    }

    /// Returns the same capsule with this much more around it.
    pub(crate) fn grown(&self, more: f64) -> Self {
        Self {
            radius: self.radius + more,
            half: self.half + more,
            coat: self.coat + more,
            ..*self
        }
    }

    /// Returns how far a point can move in a direction of length 1 until it gets into the capsule. One that is already in it is there
    /// at once.
    pub fn way(&self, from: Point, direction: Point) -> Option<f64> {
        if !self.is_upright() {
            return self.way_aslant(from, direction);
        }
        let ends = self.ends(Point::default());
        let [low, high] = [ends[0].z.min(ends[1].z), ends[0].z.max(ends[1].z)];
        let axis = Point::new(self.middle.x, self.middle.y, from.z.clamp(low, high));
        if (from - axis).length() <= self.radius {
            return Some(0.0);
        }
        let first = |square: f64, half: f64, rest: f64| {
            let root = half * half - square * rest;
            let way = (-half - root.sqrt()) / square;
            (square > 0.0 && root >= 0.0 && way >= 0.0).then_some(way)
        };
        let square = self.radius * self.radius;
        let balls = ends.map(|end| {
            let away = from - end;
            let dot =
                |one: Point, other: Point| one.x * other.x + one.y * other.y + one.z * other.z;
            first(1.0, dot(away, direction), dot(away, away) - square)
        });
        let [x, y] = [from.x - self.middle.x, from.y - self.middle.y];
        let level = direction.x * direction.x + direction.y * direction.y;
        let side = first(
            level,
            x * direction.x + y * direction.y,
            x * x + y * y - square,
        );
        let side = side.filter(|way| (low..=high).contains(&(from.z + way * direction.z)));
        balls.into_iter().chain([side]).flatten().reduce(f64::min)
    }

    /// Returns the same for one that does not stand upright, by turning everything until it does.
    fn way_aslant(&self, from: Point, direction: Point) -> Option<f64> {
        let axis = self.axis;
        let other = if axis.x.abs() < axis.y.abs() {
            Point::new(1.0, 0.0, 0.0)
        } else {
            Point::new(0.0, 1.0, 0.0)
        };
        let side = axis.cross(other).unit();
        let ahead = side.cross(axis);
        let turned = |way: Point| Point::new(way.dot(ahead), way.dot(side), way.dot(axis));
        let own = Self::upright(Point::default(), [self.radius, self.half]);
        own.way(turned(from - self.middle), turned(direction))
    }

    /// Returns the upright capsule that the middle of another upright one must not get into, so that both do not touch.
    fn around(&self, other: &Self) -> Self {
        Self {
            radius: self.radius + other.radius,
            half: self.half + other.half,
            ..*self
        }
    }

    /// Returns how far another capsule can move on a way until both touch, if they do. One that already touches it is there at once.
    pub fn stops(&self, other: &Self, way: Point) -> Option<f64> {
        if self.is_upright() && other.is_upright() {
            return self.around(other).way(other.middle, way.unit());
        }
        let (nowhere, ends) = (Point::default(), self.ends(Point::default()));
        let radius = self.radius + other.radius;
        if gap(&other.ends(nowhere), &ends).length() <= radius {
            return Some(0.0);
        }
        let stop = sweep(|step| other.ends(step), &ends, radius, way);
        stop.map(|(part, _)| part * way.length())
    }

    /// Returns how far it reaches from its middle along each axis of the map.
    pub fn reach(&self) -> [f64; 3] {
        if self.is_upright() {
            return [self.radius, self.radius, self.half.max(self.radius)];
        }
        let straight = (self.half - self.radius).max(0.0);
        self.axis
            .axes()
            .map(|part| part.abs() * straight + self.radius)
    }

    /// Returns the middles of its round ends after a step.
    pub(crate) fn ends(&self, step: Point) -> [Point; 2] {
        let length = (self.half - self.radius).max(0.0);
        let straight = if self.is_upright() {
            Point::new(0.0, 0.0, length)
        } else {
            self.axis * length
        };
        let middle = self.middle + step;
        [middle - straight, middle + straight]
    }

    /// Returns how far the line between the middles of its round ends is outside of a side with this
    /// direction and distance from the origin. It is less than 0 inside.
    pub(super) fn beyond(&self, normal: Point, distance: f64) -> f64 {
        let [low, high] = self.ends(Point::default());
        normal.dot(low).min(normal.dot(high)) - distance
    }
}

/// Tells whether something round is so far away from a convex body on all of a way that no rounding decides whether both touch. Only the boxes around both count, so it often does not know that.
/// The middles of its round ends are given at the start and at the end of the way.
pub(crate) fn is_clear([start, end]: [&[Point]; 2], corners: &[Point], radius: f64) -> bool {
    let numbers = &PHYSICS.obstacles_trunks;
    let far = radius * numbers.wider + numbers.spare;
    let [(low, high), (lower, higher), (least, most)] = [start, end, corners].map(|points| {
        let (low, high) = bounds(points);
        (low.axes(), high.axes())
    });
    (0..3).any(|axis| {
        least[axis] - high[axis].max(higher[axis]) > far
            || low[axis].min(lower[axis]) - most[axis] > far
    })
}

/// Returns the part of a way after which something round meets a convex body, and the direction out of that body there, if it does and is
/// not in it before. The middles of its round ends are given after any step. The gap between both tells how far it can go at least, again
/// and again. A gap that is almost nothing has no direction of its own any more, so that of the last one counts then, which matters for something
/// without a radius.
pub fn sweep<const ENDS: usize>(
    ends: impl Fn(Point) -> [Point; ENDS],
    corners: &[Point],
    radius: f64,
    way: Point,
) -> Option<(f64, Point)> {
    let start = ends(Point::default());
    if is_clear([&start, &ends(way)], corners, radius) {
        return None;
    }
    let first = gap_to(&start, corners);
    let (part, out, _) = sweep_on(ends, corners, radius, way, first)?;
    Some((part, out))
}

/// Returns the same as [`sweep`] and the place of the body that is the nearest one then, for something whose gap to the body at the start of the way is
/// known already, with where that ends.
pub(super) fn sweep_on<const ENDS: usize>(
    ends: impl Fn(Point) -> [Point; ENDS],
    corners: &[Point],
    radius: f64,
    way: Point,
    first: (Point, Point),
) -> Option<(f64, Point, Point)> {
    let (mut part, mut into) = (0.0, Point::default());
    let (mut gap, mut place) = first;
    for round in 0..PHYSICS.obstacles_capsules.rounds {
        if round > 0 {
            (gap, place) = gap_to(&ends(way * part), corners);
        }
        let left = gap.length() - radius;
        into = if gap.length() > PHYSICS.obstacles_capsules.touch {
            gap.unit()
        } else {
            into
        };
        let speed = into.dot(way);
        if round == 0 && left < 0.0 || speed <= 0.0 {
            return None;
        }
        if left <= PHYSICS.obstacles_capsules.touch {
            return Some((part, into * -1.0, place));
        }
        part += left / speed;
        if part > 1.0 {
            return None;
        }
    }
    let (_, place) = gap_to(&ends(way * part), corners);
    Some((part, into * -1.0, place))
}

impl Body {
    /// Returns the part of a way after which a capsule meets the body, and the direction out of it there, if it does and is not in it
    /// before.
    pub(super) fn stop(&self, capsule: &Capsule, way: Point) -> Option<(f64, Point)> {
        if self.is_hollow() {
            let contact = self
                .graze(capsule, way)
                .filter(|contact| contact.depth.is_none());
            return contact.map(|contact| (contact.time, contact.normal));
        }
        sweep(
            |step| capsule.ends(step),
            &self.corners,
            capsule.radius,
            way,
        )
    }

    /// Returns the part of a way after which a capsule meets the body, which is none if it is already in it. Of flat sides, only those count for that against which
    /// the way leads.
    fn halt_part(&self, capsule: &Capsule, way: Point) -> Option<f64> {
        if self.is_hollow() {
            return self.graze(capsule, way).map(|contact| contact.time);
        }
        if self.holds(capsule) {
            Some(0.0)
        } else {
            self.stop(capsule, way).map(|(part, _)| part)
        }
    }
}

impl Body {
    /// Tells whether a capsule reaches into it, or touches one of its sides if nothing is behind these.
    pub(super) fn holds(&self, capsule: &Capsule) -> bool {
        if self.is_hollow() {
            return self.is_touched(capsule);
        }
        gap(&capsule.ends(Point::default()), &self.corners).length() < capsule.radius
    }
}

impl Obstacles {
    /// Returns the part of a way that a capsule can move until it meets something, which is none if it is already in something (0x142b4fa30 and 0x142b34cd0 in
    /// Aimbeast).
    pub fn free_part(&self, capsule: &Capsule, way: Point) -> f64 {
        self.bodies
            .iter()
            .filter_map(|body| body.halt_part(capsule, way))
            .fold(1.0, f64::min)
    }

    /// Returns the part of a way that a capsule can move until it meets one of some others or something beside a thing that can change.
    /// What it is already in does not count.
    pub fn free_part_beside(
        &self,
        thing: usize,
        capsule: &Capsule,
        way: Point,
        others: &[Capsule],
    ) -> f64 {
        let still = self
            .bodies
            .still
            .iter()
            .filter_map(|body| body.stop(capsule, way));
        let loose = self.bodies.loose.iter().filter(|body| body.thing != thing);
        let loose = loose.map(|body| body.look()).filter(|now| now.is_there);
        let stops = still.chain(loose.filter_map(|now| now.body.stop(capsule, way)));
        let stops = stops.chain(others.iter().filter_map(|other| {
            let radius = capsule.radius + other.radius;
            sweep(
                |step| capsule.ends(step),
                &other.ends(Point::default()),
                radius,
                way,
            )
        }));
        stops.map(|(part, _)| part).fold(1.0, f64::min)
    }

    /// Returns the part of a way after which a capsule meets something, and the direction out of that there, if it does. What it is already
    /// in does not count.
    pub fn first_stop(&self, capsule: &Capsule, way: Point) -> Option<(f64, Point)> {
        let stops = self
            .bodies
            .iter()
            .filter_map(|body| body.stop(capsule, way));
        stops.min_by(|(one, _), (other, _)| one.total_cmp(other))
    }

    /// Returns the shortest way out of each body that a capsule reaches into.
    pub fn ways_out(&self, capsule: &Capsule) -> Vec<Point> {
        self.exits(*capsule).collect()
    }

    /// Returns the same one after the other.
    pub fn exits(&self, capsule: Capsule) -> impl Iterator<Item = Point> {
        self.bodies
            .iter()
            .filter_map(move |body| body.way_out(&capsule).map(|[way, _]| way))
    }
}

#[cfg(test)]
mod tests;
