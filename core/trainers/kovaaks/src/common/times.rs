//! Reads times that the game gives to its timers, which never run for one of 0 or less (0x1430496d0, docs/porting-followup.md, C-107).

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use contracts::scenario::profiles::Range;
use support::settings::Settings;

/// Reason for a bot that draws times of which some never run.
pub(crate) const STOPS: &str = "some of the times that it draws are 0 or less, after which it does the same for good, but here it goes on";

/// Reads how long something may take. All times of 0 or less are the same.
pub(crate) fn times(profile: &Settings, min: &str, max: &str) -> Range {
    counted(profile.range(min, max))
}

/// Reads how long a character that comes back stays hidden at its new place (0x141064600, offsets 1849 to 1972 and 4781 of the Blueprint `FPSCharacter`,
/// docs/porting-followup.md, C-102). In its first life, it is there at once.
pub(crate) fn hidden(profile: &Settings) -> f64 {
    let numbers = &KOVAAKS.movement_read;
    let animation = profile
        .number("RespawnAnimationDuration")
        .unwrap_or_default();
    numbers.settling + animation.max(numbers.shortest_animation)
}

/// Returns the times that count for a timer.
pub(crate) fn counted(times: Range) -> Range {
    Range::new(times.min.max(0.0), times.max.max(0.0))
}

/// Tells whether only some of the times that a pair of settings allows are more than 0.
pub(crate) fn is_mixed(profile: &Settings, [min, max]: [&str; 2]) -> bool {
    let times = profile.range(min, max);
    times.min < 0.0 && times.max > 0.0
}

/// Returns which share of the times is more than 0, if any is.
pub(crate) fn share(times: Range) -> f64 {
    if times.min < 0.0 {
        times.max / (times.max - times.min)
    } else {
        1.0
    }
}
