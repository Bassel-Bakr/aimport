//! How a body leans because its spawn point does, or a teleporter: up or down, and to its side.
//!
//! In Aimbeast, a spawn point leans its bot up or down for a whole life (`GetNextSpawnPoint` 1361 to 1407 in `AI_Spawner_Manager`, `AB_M_BOT` 922), and its player also to
//! a side (`AB_C_Trainer` 66240). The body turns to the sides as ever, but nothing takes this from it: its controller only turns it to the sides
//! (0x142e935b0), and the engine stands no character upright that does not turn to where it moves (0x142a03831).
//!
//! In KovaaKs, a spawn point and a teleporter give a body their whole turn (0x141064600 and 0x142a0c050). Its controller only turns it to the
//! sides there too (0x142e79440), until it turns to a target or a waypoint or as a recording does.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use geometry::maths::Maths;
use geometry::space::{Point, Rotation};

/// How a body leans.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Lean {
    /// Its directions ahead, to its right and from its feet to its head, if it turns along the x axis.
    axes: [Point; 3],
}

impl Default for Lean {
    /// Returns that of an upright body.
    fn default() -> Self {
        Self {
            axes: [
                Point::new(1.0, 0.0, 0.0),
                Point::new(0.0, 1.0, 0.0),
                Point::new(0.0, 0.0, 1.0),
            ],
        }
    }
}

/// Returns a direction after a turn to the side that leads the x axis to another one on the map.
fn turned(way: Point, [x, y]: [f64; 2]) -> Point {
    Point::new(x * way.x - y * way.y, y * way.x + x * way.y, way.z)
}

impl Lean {
    /// Returns that of a body that looks like this, without what leans it to its side.
    pub fn of(turn: Rotation) -> Self {
        let ahead = turn.apply(Point::new(1.0, 0.0, 0.0));
        if ahead.z == 0.0 {
            return Self::default();
        }
        let (rise, level) = (ahead.z, ahead.x.hypotenuse(ahead.y));
        Self {
            axes: [
                Point::new(level, 0.0, rise),
                Point::new(0.0, 1.0, 0.0),
                Point::new(-rise, 0.0, level),
            ],
        }
    }

    /// Returns that of a body that is turned so many degrees up and to its right side.
    pub fn turned([up, aside]: [f64; 2]) -> Self {
        if [up, aside] == [0.0; 2] {
            return Self::default();
        }
        Self {
            axes: Rotation::from_degrees(aside, up, 0.0).axes(),
        }
    }

    /// Returns its directions ahead, to its right and from its feet to its head, if it turns along the x axis.
    pub fn directions(&self) -> [Point; 3] {
        self.axes
    }

    /// Tells whether the body does not stand upright.
    pub fn is_aslant(&self) -> bool {
        let [_, _, up] = self.axes;
        up.z != 1.0
    }

    /// Returns how far the turn of the body around the vertical axis alone is from where it looks, in degrees to the right. It only is if the body leans up
    /// and to its side at once (0x1415566d0 of KovaaKs).
    pub fn twist(&self) -> f64 {
        let turn = Rotation::from_axes(self.axes);
        (2.0 * turn.z.arctangent_over(turn.w)).to_degrees()
    }

    /// Returns how far it is turned up and to its right side, in degrees.
    pub fn angles(&self) -> [f64; 2] {
        let [ahead, right, up] = self.axes;
        [
            ahead.z.arctangent_over(ahead.x),
            (-right.z).arctangent_over(up.z),
        ]
        .map(f64::to_degrees)
    }

    /// Returns the level part of its direction ahead.
    pub fn level(&self) -> f64 {
        let [ahead, _, _] = self.axes;
        ahead.x
    }

    /// Returns its directions ahead, to its right and from its feet to its head, if it turns to a direction on the map.
    pub fn axes(&self, front: [f64; 2]) -> [Point; 3] {
        self.axes.map(|axis| turned(axis, front))
    }

    /// Returns its direction ahead, if it turns to one on the map.
    pub fn ahead(&self, front: [f64; 2]) -> Point {
        let [ahead, _, _] = self.axes;
        turned(ahead, front)
    }

    /// Returns the direction from its feet to its head then.
    pub fn up(&self, front: [f64; 2]) -> Point {
        let [_, _, up] = self.axes;
        turned(up, front)
    }

    /// Returns the keys ahead and to the right as what their level parts are, and how much of a whole key these are together, which is never more
    /// than one (0x1429f80e0 and 0x142a065a0 of Aimbeast, for the ways of `AB_C_Trainer` 29001 to 29684).
    pub fn pressed(&self, [ahead, right]: [f64; 2]) -> ([f64; 2], f64) {
        if !self.is_aslant() {
            return ([ahead, right], 1.0);
        }
        let [front, side, _] = self.axes;
        let keys = [
            ahead * front.x + right * side.x,
            ahead * front.y + right * side.y,
        ];
        (keys, keys[0].hypotenuse(keys[1]).min(1.0))
    }

    /// Returns a way from its middle as it is while it leans, from what it is while it stands upright and turns to a direction on the map.
    pub fn tilt(&self, front: [f64; 2], away: Point) -> Point {
        let [x, y] = front;
        let own = turned(away, [x, -y]);
        let [ahead, right, up] = self.axes(front);
        ahead * own.x + right * own.y + up * own.z
    }
}

#[cfg(test)]
mod tests;
