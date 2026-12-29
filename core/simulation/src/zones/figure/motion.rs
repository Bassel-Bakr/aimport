//! What the physics and others know of how a body of a character of KovaaKs moves: its capsule, one of its shapes, or one on a bone of its model
//! (docs/porting-followup.md, C-107).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use crate::SIMULATION;
use crate::zones::crowd::Blocker;
use geometry::maths::Maths;
use geometry::space::{Point, Rotation};

/// How such a body moves.
#[derive(Debug, Clone, Copy, Default)]
pub struct Motion {
    /// Where its middle was when the physics moved it last, or where something has put it since then.
    place: Point,
    /// How it was turned then.
    turn: Rotation,
    /// How fast it moved in the last step of the physics.
    drift: Point,
    /// How fast it turned around each axis in that, in radians a second.
    spin: Point,
    /// The speed that others hear of first: that at the end of its last movement, or none after a stop (+0x140 of its capsule, 0x142b7af10). Only a capsule
    /// has one.
    told: Point,
    /// Whether something has put it somewhere, and what hangs on it does not know that yet.
    is_put: bool,
}

/// Tells whether two turns differ along an axis, so that the game turns a part from one to the other at all (0x142b6e5d0).
pub(super) fn differ(one: Rotation, other: Rotation) -> bool {
    let axes = |turn: Rotation| [turn.x, turn.y, turn.z, turn.w];
    let is_far = |sign: f64| {
        let mut pairs = axes(one).into_iter().zip(axes(other));
        pairs.any(|(one, other)| (one - sign * other).abs() > SIMULATION.zones_figure.same_turn)
    };
    is_far(1.0) && is_far(-1.0)
}

/// Returns the angle of a turn around each axis in radians, the shorter way around (0x18011a880 of `PhysX3_x64.dll`).
fn angles(turn: Rotation) -> Point {
    let axis = Point::new(turn.x, turn.y, turn.z) * if turn.w < 0.0 { -1.0 } else { 1.0 };
    let length = axis.length();
    if length * length < SIMULATION.zones_figure.no_turn {
        return Point::default();
    }
    axis * (2.0 * length.arctangent_over(turn.w.abs()) / length)
}

impl Motion {
    /// Returns that of a body that has not moved yet.
    pub fn new(place: Point, turn: Rotation) -> Self {
        Self {
            place,
            turn,
            drift: Point::default(),
            spin: Point::default(),
            told: Point::default(),
            is_put: false,
        }
    }

    /// Tells others the speed with which a movement has ended, or that it has none any more.
    pub(super) fn tell(&mut self, speed: Point) {
        self.told = speed;
    }

    /// Is put somewhere at once with a turn, so that the physics does not think that it has moved or turned there. That is also so if only one of both
    /// is new (0x142e748f0).
    pub fn jump(&mut self, place: Point, turn: Rotation) {
        (self.place, self.turn, self.is_put) = (place, turn, true);
    }

    /// Returns where something has put it last and how it was turned there, once. That puts all that hangs on it too (0x142b9e7b0).
    pub(super) fn hear_put(&mut self) -> Option<(Point, Rotation)> {
        std::mem::take(&mut self.is_put).then_some((self.place, self.turn))
    }

    /// Lets the physics move it to where it is now and turn it as it is turned, in a frame of the game with a length. This is when the physics finds out how
    /// fast that was. One of its steps is never longer than some time (0x142ede310, and 0x18011a880 of `PhysX3_x64.dll`).
    pub fn step(&mut self, place: Point, turn: Rotation, frame: f64) {
        let rate = frame.min(SIMULATION.zones_figure.step).recip();
        self.drift = (place - self.place) * rate;
        self.spin = angles(turn.after(self.turn.inverse())) * rate;
        (self.place, self.turn) = (place, turn);
    }

    /// Returns its body with the speeds that others find when they ask for them, given the one that its character has now. The first one that is not nothing
    /// counts: the one that it has told, that of its character, and that of the physics (0x142af9ee0, 0x142efec30, 0x142e7d0b0 and 0x142e7cfc0).
    pub(super) fn of(&self, body: Blocker, own: Point) -> Blocker {
        let speed = if self.told == Point::default() {
            own
        } else {
            self.told
        };
        self.felt(body.moving(speed))
    }

    /// Tells whether something has put it somewhere, and what hangs on it does not know that yet.
    pub fn is_put(&self) -> bool {
        self.is_put
    }

    /// Returns how it is turned, where it is, how fast it moves and turns, and what others hear of that first.
    pub fn numbers(&self) -> (Rotation, [Point; 4]) {
        (self.turn, [self.place, self.drift, self.spin, self.told])
    }

    /// Returns a body with the speeds that the physics has found for it (0x142e7cfc0 and 0x142e7cdb0).
    pub fn felt(&self, body: Blocker) -> Blocker {
        body.drifting(self.drift).turning(self.spin)
    }
}
