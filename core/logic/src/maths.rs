//! What the values of rules are worked out with, both by running them and by compiled ones, so that both get the same digits.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

/// Returns the smaller value, or the only one that is a number. Of two zeros, it is the second one, like for `min` and `max` of Rust on a computer.
#[inline(always)]
pub(crate) fn smaller(first: f64, second: f64) -> f64 {
    if first < second || second.is_nan() {
        first
    } else {
        second
    }
}

/// Returns the larger value, or the only one that is a number. Of two zeros, it is the second one, like for `min` and `max` of Rust on a computer.
#[inline(always)]
pub(crate) fn larger(first: f64, second: f64) -> f64 {
    if first > second || second.is_nan() {
        first
    } else {
        second
    }
}

/// Returns the nearest number of 32 bits, as the games have after each step.
#[inline(always)]
pub fn single(value: f64) -> f64 {
    f64::from(value as f32)
}

/// Returns -1, 0 or 1.
#[inline(always)]
pub(crate) fn sign(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value.signum() }
}

/// Returns a value between two others.
#[inline(always)]
pub(crate) fn clamp(value: f64, low: f64, high: f64) -> f64 {
    if value < low {
        low
    } else {
        smaller(value, high)
    }
}

/// Moves a value towards another one by at most a step. With one below 0, it goes away from it by that much: down if the other one is at least that far above it, and else up
/// (0x14129462e and 0x14129464e to 0x141294668 in Aimbeast). It reckons with 32 bits like that, so it does not always get there to the last digit.
#[inline(always)]
pub(crate) fn toward(value: f64, goal: f64, step: f64) -> f64 {
    let (way, step) = (single(goal - value), single(step));
    let way = if way < -step {
        -step
    } else {
        smaller(way, step)
    };
    single(way + value)
}

/// Returns a random number between two others.
#[inline(always)]
pub(crate) fn random(low: f64, high: f64, roll: &mut (impl FnMut() -> f64 + ?Sized)) -> f64 {
    if low == high {
        low
    } else {
        low + (high - low) * roll()
    }
}

/// Returns a random number between two others, with 32 bits after each step (0x1410359f0 in KovaaKs).
#[inline(always)]
pub(crate) fn random_single(low: f64, high: f64, roll: &mut (impl FnMut() -> f64 + ?Sized)) -> f64 {
    if low == high {
        low
    } else {
        single(single(single(high - low) * single(roll())) + low)
    }
}

/// Tells whether something with a chance happens.
#[inline(always)]
pub(crate) fn chance(chance: f64, roll: &mut (impl FnMut() -> f64 + ?Sized)) -> bool {
    if chance <= 0.0 {
        return false;
    }
    roll() < chance
}

/// Tells whether something with a chance happens, also if the random number is the chance itself.
#[inline(always)]
pub(crate) fn weighted(chance: f64, roll: &mut (impl FnMut() -> f64 + ?Sized)) -> bool {
    if chance <= 0.0 {
        return false;
    }
    roll() <= chance
}
