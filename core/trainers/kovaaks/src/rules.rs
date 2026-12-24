//! Works out how fast a character gets on the ground under the movement rules of another game.
//!
//! A constant friction takes away a part of the speed at each moment, also while a key is pressed, so
//! the speed may end below the highest one. The rules of another game do not cut the speed to the
//! highest one either, so it may also end above it. The model has a highest speed and an acceleration
//! that stays the same until then, so the character gets those with which it falls behind by the same
//! way (docs/porting-followup.md, C-055).

use crate::model::Sourced;
use crate::model::profiles::Movement;
use crate::settings::Settings;

/// Reason for a character with the movement rules of another game.
const RULES: &str = "the movement rules of another game become a steady acceleration up to the speed \
                     that it reaches with them";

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
            braking: number("Friction") * number("BrakingFrictionFactor"),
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
pub(super) fn apply(profile: &Settings, movement: Movement) -> Movement {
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

/// Forgets the reason for the movement rules of a character with which they change nothing.
pub(super) fn forget_unused(body: &mut Sourced<Settings>) {
    let highest = body.value.number("MaxSpeed").unwrap_or_default();
    if Ground::read(&body.value).end(highest).is_none() {
        body.caveats.retain(|caveat| *caveat != RULES);
    }
}

#[cfg(test)]
mod tests {
    use super::RULES;
    use crate::games::kovaaks::kinds::CHARACTER;
    use crate::model::profiles::Movement;

    /// Returns how a character with these settings moves, and whether its rules have a reason.
    fn read(settings: &[(&'static str, &'static str)]) -> (Movement, bool) {
        let settings = CHARACTER.settings(settings.iter().copied());
        let has_reason = settings.losses().contains(&RULES);
        (
            crate::games::kovaaks::profiles::movement(&settings),
            has_reason,
        )
    }

    /// Settings of a body in TRACKHEAD VALORANT REGEN.
    const SLOW: [(&str, &str); 7] = [
        ("MaxSpeed", "540"),
        ("Acceleration", "1875"),
        ("Friction", "7"),
        ("BrakingFrictionFactor", "1"),
        ("BrakingDeceleration", "4650"),
        ("ContinuousGroundFriction", "3.75"),
        ("EnableQuakeMovement", "true"),
    ];

    /// A constant friction ends the speed below the highest one, with half the acceleration and more
    /// friction in turns. That does not need the rules of another game.
    #[test]
    fn friction_ends_the_speed_early() {
        let (movement, has_reason) = read(&SLOW);
        assert_eq!(movement.speed, 500.0);
        assert_eq!(movement.acceleration, 937.5);
        assert_eq!(movement.friction, 8.875);
        assert!(has_reason);
        let (without, has_reason) = read(&SLOW[..6]);
        assert_eq!(without, movement);
        assert!(!has_reason);
    }

    /// Under the rules of another game, only friction and braking end the speed above the highest
    /// one, unless a setting cuts it there.
    #[test]
    fn rules_do_not_cut_the_speed() {
        let fast = [
            ("MaxSpeed", "650"),
            ("Acceleration", "10000"),
            ("Friction", "1"),
            ("BrakingFrictionFactor", "1"),
            ("BrakingDeceleration", "0"),
            ("ContinuousGroundFriction", "4"),
            ("EnableQuakeMovement", "true"),
        ];
        let (movement, _) = read(&fast);
        assert_eq!(movement.speed, 2000.0);
        assert_eq!(movement.acceleration, 5000.0);
        assert_eq!(movement.friction, 2.5);
        for cut in [
            &fast[..6],
            &[&fast[..], &[("ClampVelocityToInputSpeed", "true")]].concat(),
        ] {
            let (movement, _) = read(cut);
            assert_eq!([movement.speed, movement.acceleration], [650.0, 10_000.0]);
        }
    }

    /// A character without a constant friction or without a speed keeps its values, and so does one
    /// whose speed nothing ends.
    #[test]
    fn other_characters_stay_the_same() {
        for (key, value, speed) in [
            ("MaxSpeed", "0", 0.0),
            ("ContinuousGroundFriction", "0", 540.0),
            ("IsFlyer", "true", 540.0),
        ] {
            let mut settings = SLOW.to_vec();
            settings.retain(|(other, _)| *other != key);
            settings.push((key, value));
            let (movement, _) = read(&settings);
            assert_eq!(movement.speed, speed, "{key}");
            assert_eq!(movement.acceleration, 1875.0, "{key}");
        }
    }
}
