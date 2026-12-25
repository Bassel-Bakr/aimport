//! Bodies that cannot move through each other (docs/porting-followup.md, C-074).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use contracts::scenario::profiles::Hitbox;
use geometry::space::Point;
use physics::obstacles::Line;

/// How far two bodies can be in each other and still block each other. Those that are deeper in each other let each
/// other out.
const OVERLAP: f64 = 1.0;

/// A body that others cannot move through. Its ends are round.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Blocker {
    /// Where its middle is.
    middle: Point,
    /// Its radius.
    radius: f64,
    /// How far its round ends begin above and below its middle.
    straight: f64,
}

impl Blocker {
    /// Returns the body of a character whose middle is at a point.
    pub fn new(hitbox: &Hitbox, middle: Point) -> Self {
        Self {
            middle,
            radius: hitbox.radius,
            straight: (hitbox.height / 2.0 - hitbox.radius).max(0.0),
        }
    }

    /// Returns the wall that this body is for another one, unless that one can pass above or below, or is already
    /// in it.
    pub fn wall_for(&self, other: &Self) -> Option<Line> {
        let way = other.middle - self.middle;
        let gap = (way.z.abs() - self.straight - other.straight).max(0.0);
        let both = self.radius + other.radius;
        let reach = (both * both - gap * gap).max(0.0).sqrt();
        let far = way.x.hypot(way.y);
        (reach > 0.0 && far >= reach - OVERLAP).then(|| {
            let out = [way.x / far, way.y / far];
            let middle = self.middle.x * out[0] + self.middle.y * out[1];
            (out, middle + reach - other.radius)
        })
    }
}

#[cfg(test)]
mod tests;
