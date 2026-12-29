//! Bodies that cannot move through each other (docs/porting-followup.md, C-074).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use crate::SIMULATION;
use contracts::scenario::profiles::Hitbox;
use geometry::maths::Maths;
use geometry::space::Point;
use physics::obstacles::{Capsule, Line};

/// A body that others cannot move through. Its ends are round.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Blocker {
    /// Where its middle is.
    middle: Point,
    /// Its radius.
    radius: f64,
    /// How far its round ends begin above and below its middle.
    straight: f64,
    /// The direction from its lower end to its upper one.
    axis: Point,
    /// Its speed.
    speed: Point,
    /// How fast it turns around each axis, in radians per second. The one up is that from ahead to the right.
    turn: Point,
    /// The place around which it turns: its own one, or that of the bone on which it hangs.
    root: Point,
    /// How fast the physics found it to move in the last frame, which counts if it has no speed itself.
    drift: Point,
}

impl From<Capsule> for Blocker {
    /// Returns the body with this capsule.
    fn from(
        Capsule {
            middle,
            radius,
            half,
            axis,
            ..
        }: Capsule,
    ) -> Self {
        Self {
            middle,
            radius,
            straight: half - radius,
            axis,
            speed: Point::default(),
            turn: Point::default(),
            root: middle,
            drift: Point::default(),
        }
    }
}

impl From<Blocker> for Capsule {
    /// Returns the capsule of a body.
    fn from(body: Blocker) -> Self {
        Self {
            middle: body.middle,
            radius: body.radius,
            half: body.straight + body.radius,
            axis: body.axis,
            turn: None,
            coat: 0.0,
        }
    }
}

/// Returns the speed that somebody with a middle takes along who leaves the one whose outside is closest to a place: the speed of that one, and
/// that by which it turns under the middle (0x142b37fb0 and 0x142af9c30 in KovaaKs, 0x1429fb4f0 and 0x142b3dd50 in Aimbeast).
pub fn carry(bodies: &[Blocker], place: Point, middle: Point) -> Point {
    let gaps = bodies
        .iter()
        .map(|body| (gap(&body.capsule(), place), body));
    let closest = gaps.min_by(|(one, _), (other, _)| one.total_cmp(other));
    closest
        .map(|(_, body)| body.speed_at(middle))
        .unwrap_or_default()
}

/// Returns how far a place is from the outside of a capsule, or from it to the inside.
fn gap(capsule: &Capsule, place: Point) -> f64 {
    let straight = capsule.half - capsule.radius;
    let away = place - capsule.middle;
    let end = capsule.axis * away.dot(capsule.axis).clamp(-straight, straight);
    ((away - end).length() - capsule.radius).abs()
}

impl Blocker {
    /// Returns the body of a character whose middle is at a point.
    pub fn new(hitbox: &Hitbox, middle: Point) -> Self {
        Self {
            middle,
            radius: hitbox.radius,
            straight: (hitbox.height / 2.0 - hitbox.radius).max(0.0),
            axis: Point::new(0.0, 0.0, 1.0),
            speed: Point::default(),
            turn: Point::default(),
            root: middle,
            drift: Point::default(),
        }
    }

    /// Returns this body with a speed.
    pub fn moving(self, speed: Point) -> Self {
        Self { speed, ..self }
    }

    /// Returns its speed.
    pub fn speed(&self) -> Point {
        self.speed
    }

    /// Returns this body if it turns that fast around each axis, in radians per second.
    pub fn turning(self, turn: Point) -> Self {
        Self { turn, ..self }
    }

    /// Returns this body if it turns around a place (0x142af9da0).
    pub fn around(self, root: Point) -> Self {
        Self { root, ..self }
    }

    /// Returns this body if the physics found it to move that fast in the last frame.
    pub fn drifting(self, drift: Point) -> Self {
        Self { drift, ..self }
    }

    /// Returns this body after its movement in a frame, in which the physics still knows of it what it knew before.
    pub fn after(self, before: &Self) -> Self {
        Self {
            turn: before.turn,
            drift: before.drift,
            ..self
        }
    }

    /// Returns its speed with that at a place which turns with it. If it has none itself, that counts which the physics has found out, for example
    /// because something carried it (0x142af9ee0 and 0x142af9c30 in KovaaKs, 0x1429fb4f0, 0x142b3dfe0 and 0x142b3dd50 in Aimbeast).
    pub fn speed_at(&self, place: Point) -> Point {
        let way = place - self.root;
        let speed = if self.speed == Point::default() {
            self.drift
        } else {
            self.speed
        };
        let turns = self
            .turn
            .axes()
            .iter()
            .any(|turn| turn.abs() > SIMULATION.zones_crowd.slowest_turn);
        if turns {
            speed + self.turn.cross(way)
        } else {
            speed
        }
    }

    /// Returns this body as a capsule.
    pub fn capsule(&self) -> Capsule {
        Capsule {
            middle: self.middle,
            radius: self.radius,
            half: self.straight + self.radius,
            axis: self.axis,
            turn: None,
            coat: 0.0,
        }
    }

    /// Returns the wall that this body is for another one, unless that one can pass above or below, or is already
    /// in it.
    pub fn wall_for(&self, other: &Self) -> Option<Line> {
        let way = other.middle - self.middle;
        let gap = (way.z.abs() - self.straight - other.straight).max(0.0);
        let both = self.radius + other.radius;
        let reach = (both * both - gap * gap).max(0.0).sqrt();
        let far = way.x.hypotenuse(way.y);
        (reach > 0.0 && far >= reach - SIMULATION.zones_crowd.overlap).then(|| {
            let out = [way.x / far, way.y / far];
            let middle = self.middle.x * out[0] + self.middle.y * out[1];
            (out, middle + reach - other.radius)
        })
    }
}

#[cfg(test)]
mod tests;
