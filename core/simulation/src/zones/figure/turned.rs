//! How an upright character is turned. That only depends on the angle at which it looks, so it is worked out anew only for another angle than the last one.

use geometry::space::Rotation;
use geometry::turns::{exact, quaternion};
use physics::obstacles::kept;
use std::cell::Cell;

/// The turns at an angle.
#[derive(Debug, Clone, Copy)]
pub(super) struct Turns {
    /// That of its body.
    pub body: Rotation,
    /// That of its capsule in the physics, which has fewer digits.
    pub capsule: Rotation,
}

impl Turns {
    /// Returns those at an angle to the right of the x axis, in degrees.
    fn at(front: f64) -> Self {
        Self {
            body: Rotation::from_degrees(0.0, 0.0, front),
            capsule: exact(kept(quaternion([0.0, front as f32, 0.0]))),
        }
    }
}

/// The turns at the last angle about which somebody asked, with the bits of that.
#[derive(Debug, Clone, Default)]
pub(super) struct Turned(Cell<Option<(u64, Turns)>>);

impl Turned {
    /// Returns the turns at an angle to the right of the x axis, in degrees.
    pub fn at(&self, front: f64) -> Turns {
        let bits = front.to_bits();
        let last = self.0.get().filter(|(last, _)| *last == bits);
        let (_, turns) = last.unwrap_or_else(|| (bits, Turns::at(front)));
        self.0.set(Some((bits, turns)));
        turns
    }
}

#[cfg(test)]
mod tests;
