//! How a character is turned. That only depends on the angle at which it looks and on how it leans, so it is worked out anew only if one of them is not as
//! it was the last time.

use crate::zones::lean::Lean;
use geometry::maths::Maths;
use geometry::space::Rotation;
use geometry::turns::{exact, quaternion};
use physics::obstacles::kept;
use std::cell::Cell;

/// The turns of an upright character at an angle.
#[derive(Debug, Clone, Copy)]
pub(super) struct Turns {
    /// The direction on the map at that angle.
    pub way: [f64; 2],
    /// That of its body.
    pub body: Rotation,
    /// That of its capsule in the physics, which has fewer digits.
    pub capsule: Rotation,
}

impl Turns {
    /// Returns those at an angle to the right of the x axis, in degrees.
    fn at(front: f64) -> Self {
        let (y, x) = front.to_radians().sine_cosine();
        Self {
            way: [x, y],
            body: Rotation::from_degrees(0.0, 0.0, front),
            capsule: exact(kept(quaternion([0.0, front as f32, 0.0]))),
        }
    }
}

/// The turns at the last angle about which somebody asked, with the bits of that.
#[derive(Debug, Clone, Default)]
pub(super) struct Turned {
    /// Those of an upright character.
    upright: Cell<Option<(u64, Turns)>>,
    /// That of its body while it leans, and how it does.
    aslant: Cell<Option<(u64, Lean, Rotation)>>,
}

impl Turned {
    /// Returns the turns at an angle to the right of the x axis, in degrees.
    pub fn at(&self, front: f64) -> Turns {
        let bits = front.to_bits();
        let last = self.upright.get().filter(|(last, _)| *last == bits);
        let (_, turns) = last.unwrap_or_else(|| (bits, Turns::at(front)));
        self.upright.set(Some((bits, turns)));
        turns
    }

    /// Returns how a body is turned at an angle while it leans.
    pub fn leaning(&self, front: f64, lean: Lean) -> Rotation {
        let bits = front.to_bits();
        let last = self.aslant.get();
        let last = last.filter(|(last, other, _)| *last == bits && *other == lean);
        let turn = last.map_or_else(
            || Rotation::from_axes(lean.axes(self.at(front).way)),
            |(_, _, turn)| turn,
        );
        self.aslant.set(Some((bits, lean, turn)));
        turn
    }
}

#[cfg(test)]
mod tests;
