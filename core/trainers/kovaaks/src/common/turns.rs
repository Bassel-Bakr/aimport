//! Reads how a bot takes turns with its keys for jumping and crouching.

#[cfg(test)]
mod tests;

use contracts::scenario::profiles::Swing;
use support::settings::Settings;

/// Reads the times of a bot that holds its keys for jumping and crouching in turns.
pub(crate) fn turns(profile: &Settings) -> Option<Swing> {
    let time = profile.range("ToggleUpDownMinTime", "ToggleUpDownMaxTime");
    profile.flag("AlterateJumpCrouchInput").then(|| Swing {
        there: time,
        back: time,
        pause: profile.range("UpDownSwapPauseMinTime", "UpDownSwapPauseMaxTime"),
        ..Swing::default()
    })
}
