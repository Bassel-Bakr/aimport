//! Reads how a bot takes turns with its keys for jumping and crouching.

#[cfg(test)]
mod tests;

use crate::common::times::times;
use contracts::scenario::profiles::Swing;
use support::settings::Settings;

/// Reads the times of a bot that holds its keys for jumping and crouching in turns.
pub(crate) fn turns(profile: &Settings) -> Option<Swing> {
    let time = times(profile, "ToggleUpDownMinTime", "ToggleUpDownMaxTime");
    profile.flag("AlterateJumpCrouchInput").then(|| Swing {
        there: time,
        back: time,
        pause: times(profile, "UpDownSwapPauseMinTime", "UpDownSwapPauseMaxTime"),
        ..Swing::default()
    })
}
