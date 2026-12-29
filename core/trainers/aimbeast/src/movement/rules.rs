//! Works out how fast a character gets on the ground under the movement rules of older games.
//!
//! A constant friction takes away a part of the speed at each moment, also while a key is pressed, so the speed may end below the
//! highest one. The other rules do not cut the speed to the highest one either, so it may also end above it. This game has a
//! highest speed and an acceleration that stays the same until then, so the character gets those with which it falls behind by
//! the same way (docs/porting-followup.md, C-055).

#[cfg(test)]
mod tests;

use contracts::scenario::profiles::{Movement, Rules};

/// Reason for a character with the movement rules of older games.
const RULES: &str = "the movement rules of another game become a steady acceleration up to the speed \
                     that it reaches with them";

/// Reason for a character that keeps its speed up or down when it lands.
const SLOPES: &str = "it does not keep its speed when it jumps on a slope";

/// How a character speeds up on the ground.
struct Ground {
    /// Acceleration while a key is pressed, along the key or against it.
    acceleration: f64,
    /// Part of the speed that friction takes away each second, whatever the speed is.
    friction: f64,
    /// Part of the speed that braking takes away each second above the highest speed.
    braking: f64,
    /// Deceleration by braking above the highest speed.
    deceleration: f64,
    /// Whether nothing cuts the speed to the highest one.
    is_free: bool,
}

/// Where a speed ends by itself.
#[derive(Clone, Copy)]
struct End {
    /// The speed.
    speed: f64,
    /// Part of the way to it that the speed goes each second.
    rate: f64,
}

impl Ground {
    /// Takes over how a character speeds up.
    fn new(movement: &Movement) -> Self {
        Self {
            acceleration: movement.acceleration.abs(),
            friction: movement.rules.ground.loss,
            braking: movement.friction * movement.braking_friction,
            deceleration: movement.braking_deceleration,
            is_free: movement.rules.is_free,
        }
    }

    /// Returns where the speed of a character with a highest speed ends, unless that is the highest
    /// speed.
    fn end(&self, highest: f64) -> Option<End> {
        let end = |acceleration: f64, rate: f64| End {
            speed: acceleration / rate,
            rate,
        };
        let below = end(self.acceleration, self.friction);
        let above = end(
            self.acceleration - self.deceleration,
            self.friction + self.braking,
        );
        if highest <= 0.0 {
            None
        } else if below.speed < highest {
            Some(below)
        } else {
            Some(above).filter(|it| self.is_free && it.speed.is_finite() && it.speed > highest)
        }
    }
}

/// Changes the speed and the acceleration of a character that walks to those that it really has, and leaves its rules out.
/// Returns what the report has to say about that.
pub(crate) fn settle(movement: &mut Movement) -> Vec<&'static str> {
    let rules = movement.rules;
    let ground = Ground::new(movement);
    movement.rules = Rules::default();
    let slopes = rules.keeps_fall.then_some(SLOPES);
    let end = ground.end(movement.speed);
    let Some(end) = end.filter(|_| movement.flight.is_none()) else {
        return slopes.into_iter().collect();
    };
    let turning = if end.speed < movement.speed {
        movement.friction + end.rate / 2.0
    } else {
        end.rate / 2.0
    };
    let crouching = ground.end(movement.crouch_speed);
    movement.speed = end.speed;
    movement.crouch_speed = crouching.map_or(movement.crouch_speed, |crouching| crouching.speed);
    movement.acceleration = (end.speed * end.rate / 2.0).copysign(movement.acceleration);
    movement.friction = turning;
    let changed = rules.air_speed.is_some().then_some(RULES);
    changed.into_iter().chain(slopes).collect()
}
