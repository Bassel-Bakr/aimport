//! Where the shots of a weapon go besides its random spread and recoil.

/// Where the shots of a weapon go.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Aiming {
    /// Place of each bullet of one shot off the crosshair. Without any, all of them fly there.
    pub places: Vec<Turn>,
}

/// An angle in degrees off the view.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Turn {
    /// Angle upwards, negative downwards.
    pub up: f64,
    /// Angle to the right, negative to the left.
    pub right: f64,
}

impl Turn {
    /// Returns the angle between both directions.
    pub fn size(self) -> f64 {
        self.up.hypot(self.right)
    }
}
