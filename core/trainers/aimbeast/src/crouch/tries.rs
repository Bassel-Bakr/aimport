//! The tries of a bot to crouch, which the game makes with each movement profile.

use contracts::scenario::profiles::Range;

/// Shortest interval in seconds of a new bot. Its timer is about as short if the interval allows
/// that, and at least 0.03 s.
const SHORTEST: f64 = 0.05;

/// Rest in seconds of the time of a new bot after its last try. It keeps a bot down that always
/// succeeds, even if a frame is late.
const REST: f64 = 0.02;

/// Number of equal parts of a range of times whose middles stand for all of it.
const PARTS: u32 = 100;

/// Part of the time between two tries that only comes from rounded numbers.
const ROUNDING: f64 = 1e-4;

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
            return Self::lasting(SHORTEST, chance, 1.0);
        }
        let interval = interval.max(SHORTEST);
        let between = interval / chance + REST;
        let missed = (1.0 - chance) * (1.0 + chance * REST / interval);
        let count = (missed.ln() / (1.0 - SHORTEST / between).ln()).floor();
        let count = count.max(1.0);
        let chance = 1.0 - missed.powf(count.recip());
        Self::lasting(chance * between, chance, count)
    }

    /// Returns tries of which each lasts for this number of the next ones.
    fn lasting(timer: f64, chance: f64, count: f64) -> Self {
        let time = count * timer + REST;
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
        let length = (time.max - time.min) / f64::from(PARTS);
        let parts = (0..PARTS).map(|part| time.min + (f64::from(part) + 0.5) * length);
        let mut missed = 0.0;
        let mut rest = 0.0;
        for time in parts {
            let count = (time / timer + ROUNDING).floor();
            let none = (1.0 - chance).powf(count) / f64::from(PARTS);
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
