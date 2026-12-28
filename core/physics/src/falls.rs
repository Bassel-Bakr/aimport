//! How long a body is in the air after a jump or a push (docs/game-logic.md).

use crate::PHYSICS;
use contracts::scenario::profiles::Movement;

#[cfg(test)]
mod tests;

/// A body that rises and falls until it lands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fall {
    /// Its height above the floor at first.
    pub height: f64,
    /// Its speed up at first.
    pub speed: f64,
    /// Acceleration of its fall.
    pull: f64,
    /// Highest speed of its fall.
    limit: f64,
}

impl Fall {
    /// Returns a body that moves like this from a height with a speed up, if anything pulls it down.
    pub fn new(movement: &Movement, height: f64, speed: f64) -> Option<Self> {
        let pull = movement.gravity;
        let most = PHYSICS.heights.fastest_fall;
        (pull > 0.0).then(|| Self {
            height,
            speed,
            pull,
            limit: movement.fall_speed.map_or(most, |limit| limit.min(most)),
        })
    }

    /// Returns when it falls as fast as it can.
    fn settles(&self) -> f64 {
        ((self.speed + self.limit) / self.pull).max(0.0)
    }

    /// Returns its height after some time, as if there were no floor.
    pub fn height_after(&self, time: f64) -> f64 {
        let free = time.min(self.settles());
        let rest = time - free;
        self.height + (self.speed - self.pull * free / 2.0) * free - self.limit * rest
    }

    /// Returns when it lands.
    pub fn time(&self) -> f64 {
        let settles = self.settles();
        let left = self.height_after(settles);
        if left > 0.0 {
            return settles + left / self.limit;
        }
        let fastest = (self.speed * self.speed + 2.0 * self.pull * self.height).sqrt();
        (self.speed + fastest) / self.pull
    }
}
