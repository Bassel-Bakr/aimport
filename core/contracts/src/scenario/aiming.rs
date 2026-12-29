//! Where the shots of a weapon go besides its random spread and recoil.

use geometry::maths::Maths;

/// Where the shots of a weapon go.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Aiming {
    /// Place of each bullet of one shot off the crosshair. Without any, all of them fly there.
    pub places: Vec<Turn>,
    /// How each shot in a row turns the view and the next shots, if that is always the same.
    pub pattern: Option<Pattern>,
    /// What changes while the player aims down the sights.
    pub sights: Sights,
}

/// Recoil that turns by another angle for each shot in a row.
#[derive(Debug, Clone, PartialEq)]
pub struct Pattern {
    /// Turn after each shot, of which there is at least one.
    pub kicks: Vec<Turn>,
    /// Index of the turn that follows on the last one.
    pub restart: usize,
    /// Part of each turn that the view follows. Bullets fly by all of it.
    pub tracking: f64,
    /// Time that a turn takes.
    pub time: f64,
    /// Degrees in a second by which the view goes back, if it does. That starts when no turn is
    /// left.
    pub recovery: Option<f64>,
    /// Factor of all turns while the player crouches.
    pub crouched: f64,
}

/// Factors for a player who aims down the sights.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sights {
    /// Factor of the player's speed.
    pub speed: f64,
    /// Factor of the recoil.
    pub recoil: f64,
    /// Factor of the spread.
    pub spread: f64,
}

impl Default for Sights {
    /// Changes nothing.
    fn default() -> Self {
        Self {
            speed: 1.0,
            recoil: 1.0,
            spread: 1.0,
        }
    }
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
        self.up.hypotenuse(self.right)
    }
}
