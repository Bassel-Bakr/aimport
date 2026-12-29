//! When the bodies of a character in the physics follow its size (docs/porting-followup.md, "Size and speed of the bots").

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use crate::SIMULATION;

/// Tells whether a body with a scale takes another one. A small change along each axis does nothing, in numbers of 32 bits (0x142e8a520), unless its
/// game has no such rule.
pub fn takes<const AXES: usize>(last: [f64; AXES], next: [f64; AXES], follows_all: bool) -> bool {
    let least = SIMULATION.growth.least as f32;
    let is_far = |(last, next): (&f64, f64)| (*last as f32 - next as f32).abs() > least;
    (follows_all && last != next) || last.iter().zip(next).any(is_far)
}

/// Returns what the body of a ball keeps of a scale: the smallest part for all axes. So it follows each change while these parts differ by enough
/// (0x142e731e0 and 0x142e8a520).
pub fn of_ball<const AXES: usize>(scale: [f64; AXES]) -> [f64; AXES] {
    [scale.into_iter().fold(f64::INFINITY, f64::min); AXES]
}

/// Returns what the body of a capsule keeps of a scale: the larger one of its two widths for both (0x142e731e0).
pub fn of_capsule([ahead, aside, up]: [f64; 3]) -> [f64; 3] {
    let wide = ahead.max(aside);
    [wide, wide, up]
}

/// Returns how big something is compared to something else, which is exactly 1 if both are the same.
pub fn part(own: f64, other: f64) -> f64 {
    if own == other { 1.0 } else { own / other }
}
