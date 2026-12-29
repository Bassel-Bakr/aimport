//! Works out how often hits make a bot use an ability.
//!
//! The game adds up the damage of the hits, and forgets it some time after the last one. If the sum reaches a threshold,
//! it begins anew, and a chance decides whether the bot reacts. Then the ability comes after a random delay, which each
//! further reaction starts again, and only if it is ready. The neutral scenario only knows a chance for each hit, so
//! the hits of the player are played, and the chance becomes the share of them with a dash
//! (docs/porting-followup.md, C-046).

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use crate::common::ability::{Stream, reaction_delay};
use contracts::scenario::profiles::Range;
use physics::heights::dice::Dice;
use support::settings::Settings;

/// The damage of the hits so far, and when it makes a bot use an ability.
#[derive(Debug, Clone, Copy)]
pub(super) struct Counter {
    /// Damage that the ability needs.
    threshold: f64,
    /// Time after the last hit at which the damage is forgotten, which is never if it is infinite.
    memory: f64,
    /// Chance that the bot does not react.
    ignored: f64,
    /// Time from the reaction to the use.
    delay: Range,
    /// Damage since the last reaction.
    sum: f64,
    /// Time of the last hit.
    last: f64,
    /// When the ability is due, which is never if it is infinite.
    pub(super) due: f64,
}

impl Counter {
    /// Begins without any hit.
    pub(super) fn new(ability: &Settings) -> Self {
        let number = |key| ability.number(key).unwrap_or_default();
        let reset = ability.number("AIDamageReactionResetTimer");
        Self {
            threshold: number("AIDamageReactionThreshold"),
            memory: match reset {
                Some(time) if time <= 0.0 => f64::INFINITY,
                _ => reset.unwrap_or_default(),
            },
            ignored: number("AIDamageReactionIgnoreChance"),
            delay: reaction_delay(ability),
            sum: 0.0,
            last: f64::NEG_INFINITY,
            due: f64::INFINITY,
        }
    }

    /// Returns when the ability was due if that is over, and forgets it.
    pub(super) fn take(&mut self, now: f64) -> Option<f64> {
        (self.due <= now).then(|| std::mem::replace(&mut self.due, f64::INFINITY))
    }

    /// Adds a hit. If its damage is enough, the time to the use begins anew.
    pub(super) fn hit(&mut self, now: f64, damage: f64, dice: &mut Dice) {
        let is_kept = now - self.last < self.memory;
        self.sum = if is_kept { self.sum } else { 0.0 } + damage;
        self.last = now;
        if self.sum >= self.threshold {
            self.sum = 0.0;
            if dice.roll() >= self.ignored {
                let delay = dice.within(self.delay);
                self.due = if delay > 0.0 {
                    now + delay
                } else {
                    f64::INFINITY
                };
            }
        }
    }
}

/// When an ability that hits make a bot use is ready.
#[derive(Debug, Clone, Copy)]
struct Reaction {
    /// Time after a dash in which there is no other one.
    rest: f64,
    /// Most charges that it can have.
    charges: f64,
    /// Time in which a charge comes back.
    recharge: f64,
    /// How long a dash takes.
    time: f64,
}

/// Returns the chance for each hit with which a bot dashes as often as in the game, while the player shoots all the time.
pub(crate) fn chance(ability: &Settings, stream: Stream) -> f64 {
    let number = |key| ability.number(key).unwrap_or_default();
    let reaction = Reaction {
        rest: number("DelayAfterUse"),
        charges: number("MaxCharges").max(1.0),
        recharge: number("ChargeTimer"),
        time: number("AbilityDuration"),
    };
    play(&reaction, Counter::new(ability), stream)
}

/// Plays the shots, and returns the share of the hits with a dash. Hits during a dash do not count.
fn play(reaction: &Reaction, mut counter: Counter, stream: Stream) -> f64 {
    let mut dice = Dice(KOVAAKS.dash_hurts.seed);
    let (mut charges, mut before, mut ready, mut end) = (reaction.charges, 0.0, 0.0, 0.0);
    let [mut dashes, mut hits] = [0.0; 2];
    for shot in 0..KOVAAKS.dash_hurts.shots {
        let now = shot as f64 * stream.interval;
        if let Some(time) = counter.take(now) {
            charges = f64::min(
                charges + (time - before) / reaction.recharge.max(f64::EPSILON),
                reaction.charges,
            );
            before = time;
            if charges >= 1.0 && time >= ready {
                charges -= 1.0;
                ready = time + reaction.rest;
                end = time + reaction.time;
                dashes += 1.0;
            }
        }
        if dice.roll() >= KOVAAKS.dash_hurts.accuracy {
            continue;
        }
        hits += f64::from(u8::from(now >= end));
        counter.hit(now, stream.damage, &mut dice);
    }
    f64::min(dashes / f64::max(hits, 1.0), 1.0)
}
