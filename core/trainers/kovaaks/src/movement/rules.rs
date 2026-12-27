//! Works out how fast a character gets on the ground under the movement rules of another game.
//!
//! A constant friction takes away a part of the speed at each moment, also while a key is pressed, so
//! the speed may end below the highest one. The rules of another game do not cut the speed to the
//! highest one either, so it may also end above it. The neutral scenario has a highest speed and an acceleration
//! that stays the same until then, so the character gets those with which it falls behind by the same
//! way (docs/porting-followup.md, C-055).

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use contracts::scenario::Sourced;
use contracts::scenario::profiles::Movement;
use support::settings::Settings;

/// Reason for a character with the movement rules of another game.
const RULES: &str = "the movement rules of another game become a steady acceleration up to the speed \
                     that it reaches with them";

/// Reason for a character that stops with another friction.
const STOPS: &str = "KovaaKs has no factor for the friction of a stop, so it stops in another time";

/// How a character speeds up on the ground.
struct Ground {
    /// Acceleration while a key is pressed.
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
    /// Reads how a character speeds up.
    fn read(profile: &Settings) -> Self {
        let number = |key| profile.number(key).unwrap_or_default();
        Self {
            acceleration: number("Acceleration"),
            friction: number("ContinuousGroundFriction"),
            braking: number("Friction") * KOVAAKS.common_engine.braking,
            deceleration: number("BrakingDeceleration"),
            is_free: profile.flag("EnableQuakeMovement")
                && !profile.flag("ClampVelocityToInputSpeed"),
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

/// Changes the speed and the acceleration of a character that walks to those that it really has.
pub(crate) fn apply(profile: &Settings, movement: Movement) -> Movement {
    let ground = Ground::read(profile);
    let Some(end) = ground
        .end(movement.speed)
        .filter(|_| movement.flight.is_none())
    else {
        return movement;
    };
    let turning = if end.speed < movement.speed {
        movement.friction + end.rate / 2.0
    } else {
        end.rate / 2.0
    };
    Movement {
        speed: end.speed,
        crouch_speed: ground
            .end(movement.crouch_speed)
            .map_or(movement.crouch_speed, |crouching| crouching.speed),
        acceleration: end.speed * end.rate / 2.0,
        friction: turning,
        ..movement
    }
}

/// Returns the reason for a character that walks and had another factor for the friction while it stops.
pub(crate) fn stop_reason(movement: &Movement) -> Option<&'static str> {
    let has_friction = movement.speed > 0.0 && movement.friction > 0.0;
    (has_friction && movement.braking_friction != KOVAAKS.common_engine.braking).then_some(STOPS)
}

/// Forgets the reason for the movement rules of a character with which they change nothing.
pub(crate) fn forget_unused(body: &mut Sourced<Settings>) {
    let highest = body.value.number("MaxSpeed").unwrap_or_default();
    if Ground::read(&body.value).end(highest).is_none() {
        body.caveats.retain(|caveat| *caveat != RULES);
    }
}
