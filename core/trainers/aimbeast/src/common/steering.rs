//! Imitates friction in the air, which Aimbeast does not have. Friction turns a character around
//! faster, and a stronger acceleration does about the same (docs/porting-followup.md, C-037).

#[cfg(test)]
mod tests;

use contracts::model::profiles::Bot;
use contracts::model::profiles::Movement;
use contracts::model::profiles::Pattern;

/// Reason for a bot that turns around in the air without the help of friction.
const STRONGER: &str =
    "its acceleration is stronger instead of friction in the air, so it turns around about as fast";

/// Reason for a character that keeps more of its speed in the air.
pub(crate) const DRIFTS: &str = "friction in the air does not slow it down";

/// Smallest share of its friction on the ground that a bot keeps, so that it still stops there.
const LEAST: f64 = 0.01;

/// How often the interval with the friction on the ground is cut in half.
const HALVINGS: usize = 40;

/// What turns a character around and stops it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Steering {
    /// Acceleration.
    pub acceleration: f64,
    /// Friction on the ground.
    pub friction: f64,
    /// Factor of the friction while stopping.
    pub braking_friction: f64,
    /// Share of the acceleration that is left in the air.
    pub air_control: f64,
}

impl Steering {
    /// Takes over the settings of a character.
    fn plain(movement: &Movement) -> Self {
        Self {
            acceleration: movement.acceleration,
            friction: movement.friction,
            braking_friction: movement.braking_friction,
            air_control: movement.air_control,
        }
    }

    /// Returns what a bot needs to turn around in the air about as fast as with friction. Its control
    /// in the air cannot be more than 1. Beyond that, its whole acceleration grows, and its friction on
    /// the ground shrinks so that it turns there as before. All of it can be stronger by a factor.
    pub fn of_bot(bot: &Bot, strength: f64) -> Self {
        let movement = &bot.character.movement;
        let plain = Self::plain(movement);
        let wanted = wanted_control(movement).filter(|_| is_in_air(bot));
        if wanted.is_none() && strength == 1.0 {
            return plain;
        }
        let control = wanted.unwrap_or(movement.air_control.min(1.0)) * strength;
        let stronger = control.max(1.0);
        let acceleration = movement.acceleration * stronger;
        let friction = matching_friction(movement, acceleration);
        let share = if friction > 0.0 {
            movement.friction / friction
        } else {
            1.0
        };
        Self {
            acceleration,
            friction,
            braking_friction: movement.braking_friction * share,
            air_control: control / stronger,
        }
    }

    /// Returns how a character moves with it, without friction in the air and without bouncing.
    pub fn applied(self, movement: &Movement) -> Movement {
        Movement {
            acceleration: self.acceleration,
            friction: self.friction,
            braking_friction: self.braking_friction,
            air_control: self.air_control,
            air_friction: 0.0,
            bounces: false,
            ..movement.clone()
        }
    }

    /// Returns the control in the air of a player, who has to walk as before.
    pub fn player_control(movement: &Movement) -> f64 {
        wanted_control(movement).map_or(movement.air_control, |control| control.min(1.0))
    }
}

/// Returns what a bot loses of its friction in the air.
pub(crate) fn losses(bot: &Bot) -> impl Iterator<Item = &'static str> {
    let movement = &bot.character.movement;
    let is_slowed = movement.air_friction > 0.0 && movement.speed > 0.0;
    let turns = is_in_air(bot) && wanted_control(movement).is_some();
    let drifts = if is_in_air(bot) {
        !turns || pauses(bot)
    } else {
        movement.flight.is_some() && pauses(bot)
    };
    let found = [(turns, STRONGER), (drifts, DRIFTS)];
    let found = found
        .into_iter()
        .filter(move |(is_lost, _)| is_slowed && *is_lost);
    found.map(|(_, reason)| reason)
}

/// Tells whether friction in the air changes how a bot turns around: if it floats, jumps or is pushed.
/// One that flies only slows down with it while it stops (docs/porting-followup.md, C-002 and C-012).
pub(crate) fn is_in_air(bot: &Bot) -> bool {
    let movement = &bot.character.movement;
    let jumps = bot.patterns.iter().any(|it| it.value.jumps.is_some());
    movement.flight.is_none()
        && (movement.gravity == 0.0 || bot.character.knockback != 0.0 || jumps)
}

/// Tells whether a bot uses no key for a while with any of its patterns.
fn pauses(bot: &Bot) -> bool {
    let stops = |pattern: &Pattern| match pattern.sideways {
        Some(swing) => swing.pause.max > 0.0,
        None => pattern.distance.is_some(),
    };
    let mut patterns = bot.patterns.iter().map(|pattern| &pattern.value);
    patterns.any(|pattern| pattern.forward.is_none() && stops(pattern))
}

/// Returns the control in the air with which a character turns around about as fast as with its friction
/// there, if it has one and can turn at all.
fn wanted_control(movement: &Movement) -> Option<f64> {
    let control = movement.air_control.min(1.0);
    let acceleration = movement.acceleration * control;
    let is_turned = movement.air_friction > 0.0 && movement.speed > 0.0 && acceleration > 0.0;
    is_turned.then(|| control * gain(movement.air_friction * movement.speed / acceleration))
}

/// Returns how many times stronger an acceleration must be to turn a character around like one with
/// friction. The friction is given as its deceleration at full speed compared to the acceleration. The
/// result is the geometric middle between a turn that takes as long and one that ends at the same place.
fn gain(friction: f64) -> f64 {
    if friction < 1e-6 {
        return 1.0;
    }
    let double = 2.0 * friction;
    let time = double.ln_1p() / double;
    let way = (1.0 - time) / double;
    2.0 / ((time + 1.0) * (time + way + 0.5)).sqrt()
}

/// Returns the friction on the ground with which a character turns around there as before, although it
/// has this acceleration. If there is none, it is the smallest one that is allowed.
fn matching_friction(movement: &Movement, acceleration: f64) -> f64 {
    let strength =
        |friction: f64, acceleration| acceleration * gain(friction * movement.speed / acceleration);
    let goal = strength(movement.friction, movement.acceleration);
    let mut limits = [movement.friction * LEAST, movement.friction];
    for _ in 0..HALVINGS {
        let middle = (limits[0] + limits[1]) / 2.0;
        limits[usize::from(strength(middle, acceleration) >= goal)] = middle;
    }
    limits[1]
}

/// Returns the factor of the speed of a bot that moves back, and may move sideways at
/// the same time.
pub(crate) fn back_factor(movement: &Movement, is_diagonal: bool) -> f64 {
    if is_diagonal {
        movement.directions.back_sideways
    } else {
        movement.directions.back
    }
}
