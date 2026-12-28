//! Limits how often a bot uses its jetpack to what its fuel allows (docs/porting-followup.md, C-096).

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use contracts::scenario::Sourced;
use contracts::scenario::profiles::{Held, Jumps, Pattern, Range};
use physics::PHYSICS;
use physics::heights::dice::Dice;
use support::settings::Settings;

/// Reason for a bot whose jetpack would run out of fuel.
const LESS_OFTEN: &str = "its jetpack is on less often instead of running out of fuel";

/// The fuel of a jetpack. While the jetpack is off, some comes back.
#[derive(Debug, Clone, Copy)]
struct Tank {
    /// For how many seconds the jetpack can be on with all of its fuel.
    size: f64,
    /// How many of these seconds come back in each second.
    refill: f64,
    /// For how many seconds it can be on now. It is below 0 after it ran dry.
    fuel: f64,
    /// For how long it does nothing because it ran dry.
    blocked: f64,
}

impl Tank {
    /// Returns a full one.
    fn new(size: f64, refill: f64) -> Self {
        Self {
            size,
            refill,
            fuel: size,
            blocked: 0.0,
        }
    }

    /// Lets time pass while the jetpack is off.
    fn fill(&mut self, time: f64) {
        self.fuel = (self.fuel + self.refill * time).min(self.size);
        self.blocked = (self.blocked - time).max(0.0);
    }

    /// Lets the bot hold its key for some time, and returns for how long the jetpack is on.
    fn hold(&mut self, mut time: f64) -> f64 {
        let mut on = 0.0;
        while time > 0.0 {
            let wait = self.blocked.max(-self.fuel / self.refill).min(time);
            self.fill(wait.max(0.0));
            time -= wait.max(0.0);
            let burnt = self.fuel.clamp(0.0, time);
            self.fuel -= burnt;
            time -= burnt;
            on += burnt;
            if time > 0.0 {
                self.fuel = KOVAAKS.flight_fuel.dry;
                self.blocked = KOVAAKS.flight_fuel.block;
            }
        }
        on
    }
}

/// Returns for how long an interval lasts. The engine knows no time of 0, so such an interval never ends.
fn lasting(time: f64) -> f64 {
    if time > 0.0 {
        time.max(PHYSICS.keys.shortest)
    } else {
        f64::INFINITY
    }
}

/// Returns the share of the time with the jump key in which the jetpack is on, over runs of this length that all begin
/// with a full tank. The bot holds its key by a chance for each interval.
fn share(tank: Tank, interval: Range, chance: f64, run: f64) -> f64 {
    let mut dice = Dice(KOVAAKS.flight_fuel.seed);
    let runs = (KOVAAKS.flight_fuel.played / run).ceil() as usize;
    let [mut held, mut on] = [0.0; 2];
    for _ in 0..runs {
        let (mut tank, mut left) = (tank, run);
        while left > 0.0 {
            let is_held = dice.roll() < chance;
            let time = lasting(dice.within(interval)).min(left);
            left -= time;
            if is_held {
                held += time;
                on += tank.hold(time);
            } else {
                tank.fill(time);
            }
        }
    }
    if held > 0.0 { on / held } else { 1.0 }
}

/// Lets a bot that nothing kills hold its jump key only as often as its jetpack is on in a run with this time, and says
/// so if that changes something. Without an endless life, a bot would mostly die before its first fuel ends.
pub(crate) fn limit(
    patterns: &mut [Sourced<Pattern>],
    body: &Settings,
    run: f64,
) -> Option<&'static str> {
    let number = |key| body.number(key).unwrap_or_default();
    let [size, refill] = ["JetpackFullFuelTime", "JetpackFuelIncPerSec"].map(number);
    let refills = refill > 0.0 && body.flag("JetpackFuelRegensInAir");
    if !(body.flag("HasJetpack") && refills && run > 0.0) {
        return None;
    }
    let tank = Tank::new(size, refill);
    let mut is_limited = false;
    for jumps in patterns.iter_mut().filter_map(|it| it.value.jumps.as_mut()) {
        let Jumps { interval, held } = jumps;
        let Held::ByChance(chance) = held else {
            continue;
        };
        let part = share(tank, *interval, *chance, run);
        *chance *= part;
        is_limited |= part < 1.0;
    }
    is_limited.then_some(LESS_OFTEN)
}
