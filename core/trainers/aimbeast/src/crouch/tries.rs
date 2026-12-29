//! The tries of a bot to crouch, which the game makes with each movement profile.

use crate::AIMBEAST;
use contracts::scenario::profiles::Range;
use geometry::maths::Maths;

/// When a bot crouches with a movement profile in the game.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Tries {
    /// Time between two tries.
    pub(crate) timer: f64,
    /// Chance of each.
    pub(crate) chance: f64,
    /// How long a success lasts.
    pub(crate) time: Range,
}

impl Tries {
    /// Returns the tries of a bot that crouches in intervals of this mean length by this chance.
    pub(crate) fn new(interval: f64, chance: f64) -> Self {
        if chance == 1.0 {
            return Self::lasting(AIMBEAST.crouch_tries.shortest, chance, 1.0);
        }
        let interval = interval.max(AIMBEAST.crouch_tries.shortest);
        let between = interval / chance + AIMBEAST.crouch_tries.rest;
        let missed = (1.0 - chance) * (1.0 + chance * AIMBEAST.crouch_tries.rest / interval);
        let count = (missed.logarithm()
            / (1.0 - AIMBEAST.crouch_tries.shortest / between).logarithm())
        .floor();
        let count = count.max(1.0);
        let chance = 1.0 - missed.power(count.recip());
        Self::lasting(chance * between, chance, count)
    }

    /// Returns tries of which each lasts for this number of the next ones.
    fn lasting(timer: f64, chance: f64, count: f64) -> Self {
        let time = count * timer + AIMBEAST.crouch_tries.rest;
        Self {
            timer,
            chance,
            time: Range::new(time, time),
        }
    }

    /// Returns the interval and the chance of a bot that crouches as often and as long.
    pub(crate) fn intervals(self) -> (f64, f64) {
        let Self {
            timer,
            chance,
            time,
        } = self;
        let length = (time.max - time.min) / f64::from(AIMBEAST.crouch_tries.parts);
        let parts = (0..AIMBEAST.crouch_tries.parts)
            .map(|part| time.min + (f64::from(part) + 0.5) * length);
        let mut missed = 0.0;
        let mut rest = 0.0;
        for time in parts {
            let count = (time / timer + AIMBEAST.crouch_tries.rounding).floor();
            let none = (1.0 - chance).power(count) / f64::from(AIMBEAST.crouch_tries.parts);
            missed += none;
            rest += none * (time - count * timer);
        }
        if missed == 0.0 {
            return (timer, 1.0);
        }
        let rest = rest / missed;
        let stands = timer / chance - rest;
        let share = 1.0 - stands * chance * missed / timer;
        (stands * share, share)
    }
}
