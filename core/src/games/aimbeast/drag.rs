//! Imitates friction in the air, which Aimbeast does not have. Friction turns a character around
//! faster, and a stronger acceleration does about the same (docs/porting-followup.md, C-037).

use crate::model::profiles::{Bot, Movement, Pattern};

/// Reason for a bot that turns around in the air without the help of friction.
const STRONGER: &str =
    "its acceleration is stronger instead of friction in the air, so it turns around about as fast";

/// Reason for a character that keeps more of its speed in the air.
pub(super) const DRIFTS: &str = "friction in the air does not slow it down";

/// Smallest share of its friction on the ground that a bot keeps, so that it still stops there.
const LEAST: f64 = 0.01;

/// How often the interval with the friction on the ground is cut in half.
const HALVINGS: usize = 40;

/// What turns a character around and stops it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Steering {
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
pub(super) fn losses(bot: &Bot) -> impl Iterator<Item = &'static str> {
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
pub(super) fn is_in_air(bot: &Bot) -> bool {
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

/// Tests for the imitation of friction in the air.
#[cfg(test)]
mod tests {
    use super::{LEAST, Steering, gain, matching_friction};
    use crate::heights::pushed::samples::sphere;
    use crate::model::profiles::Movement;

    /// Time of a step in seconds.
    const STEP: f64 = 0.0001;

    /// Returns where a character is after a second, and the mean of its speeds without their signs. It
    /// turns around from full speed at first, as in both games: friction turns the speed to the key, and
    /// then the key accelerates.
    fn turn(speed: f64, acceleration: f64, friction: f64) -> [f64; 2] {
        let steps = (1.0 / STEP) as usize;
        let (mut now, mut place, mut sum) = (-speed, 0.0, 0.0);
        for _ in 0..steps {
            now += (now.abs() - now) * friction * STEP;
            now = (now + acceleration * STEP).min(speed);
            place += now * STEP;
            sum += now.abs() * STEP;
        }
        [place, sum]
    }

    /// Without friction nothing changes, and more friction needs more acceleration.
    #[test]
    fn more_friction_needs_more_acceleration() {
        let found = [0.0, 1e-7, 0.1, 0.5, 1.0, 3.0].map(gain);
        assert_eq!(found[..2], [1.0; 2]);
        assert!(
            found[1..].is_sorted_by(|one, other| one < other),
            "{found:?}"
        );
        assert!((found[4] - 1.4233).abs() < 1e-3, "{found:?}");
    }

    /// A stronger acceleration brings a turn closer to that with friction: less than half of the way is
    /// missing afterwards.
    #[test]
    fn turns_are_like_with_friction() {
        for friction in [0.3, 1.0, 4.0] {
            let [speed, acceleration] = [800.0, 3000.0];
            let [goal, _] = turn(speed, acceleration, friction);
            let [before, _] = turn(speed, acceleration, 0.0);
            let stronger = acceleration * gain(friction * speed / acceleration);
            let [after, _] = turn(speed, stronger, 0.0);
            let ways = [goal, before, after];
            assert!(
                (after - goal).abs() < 0.5 * (before - goal).abs(),
                "{friction}: {ways:?}"
            );
        }
    }

    /// Less friction on the ground makes up for the stronger acceleration there, as far as it can.
    #[test]
    fn turns_on_the_ground_stay_the_same() {
        let movement = Movement {
            speed: 800.0,
            acceleration: 3000.0,
            friction: 4.0,
            ..Movement::default()
        };
        let friction = matching_friction(&movement, 3600.0);
        assert!((1.0..4.0).contains(&friction), "{friction}");
        let [goal, same, other] = [(3000.0, 4.0), (3600.0, 4.0), (3600.0, friction)]
            .map(|(acceleration, friction)| turn(800.0, acceleration, friction));
        for index in [0, 1] {
            let [before, after] = [same, other].map(|it| (it[index] - goal[index]).abs());
            assert!(after < 0.6 * before, "{goal:?} {same:?} {other:?}");
        }
        let least = matching_friction(&movement, 90_000.0);
        assert!((least - 4.0 * LEAST).abs() < 1e-9, "{least}");
        let smooth = Movement {
            friction: 0.0,
            ..movement
        };
        assert_eq!(matching_friction(&smooth, 3600.0), 0.0);
    }

    /// A stronger control in the air first takes what is left of it, and then the whole acceleration grows.
    /// On the ground, less friction makes up for that.
    #[test]
    fn control_in_the_air_can_be_stronger() {
        let mut bot = sphere();
        let movement = &mut bot.character.movement;
        movement.speed = 800.0;
        movement.acceleration = 3000.0;
        movement.friction = 4.0;
        movement.air_control = 0.5;
        movement.air_friction = 0.0;
        let found = [1.0, 2.0, 4.0].map(|strength| Steering::of_bot(&bot, strength));
        assert_eq!(found.map(|it| it.air_control), [0.5, 1.0, 1.0]);
        assert_eq!(found.map(|it| it.acceleration), [3000.0, 3000.0, 6000.0]);
        assert!(found[2].friction < found[1].friction);
        let applied = found[2].applied(&bot.character.movement);
        assert_eq!((applied.acceleration, applied.bounces), (6000.0, false));
    }

    /// A player only gets more control in the air, and no more than the whole.
    #[test]
    fn players_walk_as_before() {
        let movement = Movement {
            speed: 800.0,
            acceleration: 3000.0,
            air_control: 0.5,
            air_friction: 1.0,
            ..Movement::default()
        };
        let found = Steering::player_control(&movement);
        assert!((0.6..0.8).contains(&found), "{found}");
        let full = Movement {
            air_control: 1.0,
            ..movement.clone()
        };
        assert_eq!(Steering::player_control(&full), 1.0);
        let plain = Movement {
            air_friction: 0.0,
            ..movement
        };
        assert_eq!(Steering::player_control(&plain), 0.5);
    }
}
