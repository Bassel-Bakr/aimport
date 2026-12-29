//! Counts the charges of an ability while a bot tries to use it.

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use crate::common::ability::is_tried_once;
use support::settings::Settings;

/// The charges of an ability, while a bot tries to use it.
pub(crate) struct Charges {
    /// Time for which each try blocks the next ones. The timer that ends it ignores a time of 0, so then it is infinite.
    block: f64,
    /// Time after a use in which there is no other one.
    rest: f64,
    /// Time until another charge is there.
    recharge: f64,
    /// Most charges that it can have.
    most: f64,
    /// Charges after the last look at them.
    charges: f64,
    /// Time of that look.
    counted: f64,
    /// Time of the last try that was not blocked.
    tried: f64,
    /// Time of the last use.
    used: f64,
}

impl Charges {
    /// Returns the charges that an ability has after a spawn.
    pub(crate) fn new(ability: &Settings) -> Self {
        let number = |key| ability.number(key).unwrap_or_default();
        Self {
            block: if is_tried_once(ability) {
                f64::INFINITY
            } else {
                number("AIReuseTimer")
            },
            rest: number("DelayAfterUse"),
            recharge: recharge(ability),
            most: number("MaxCharges"),
            charges: number("ChargesOnSpawn"),
            counted: 0.0,
            tried: f64::NEG_INFINITY,
            used: f64::NEG_INFINITY,
        }
    }

    /// Tries to use the ability at a time, and tells whether that works.
    pub(crate) fn take(&mut self, time: f64) -> bool {
        if !is_over(self.tried, self.block, time) {
            return false;
        }
        self.tried = time;
        self.react(time)
    }

    /// Uses the ability at a time because of a hit, which no try blocks, and tells whether that works.
    pub(crate) fn react(&mut self, time: f64) -> bool {
        let gain = (time - self.counted - KOVAAKS.common_ability.rounding) / self.recharge;
        if self.recharge > 0.0 || self.charges < self.most {
            self.charges = (self.charges + gain).min(self.most);
        }
        self.counted = time;
        let is_ready = self.charges >= 1.0 && is_over(self.used, self.rest, time);
        if is_ready {
            self.charges -= 1.0;
            self.used = time;
        }
        is_ready
    }
}

/// Returns the time until another charge of an ability is there. Below 0, its charges go away instead, unless it has all of them.
fn recharge(ability: &Settings) -> f64 {
    let time = ability.signed("ChargeTimer");
    if time < 0.0 {
        time
    } else {
        time.max(KOVAAKS.common_ability.shortest_try)
    }
}

/// Tells whether a time after a start is over.
fn is_over(start: f64, length: f64, now: f64) -> bool {
    start.is_infinite() || now > start + length + KOVAAKS.common_ability.rounding
}
