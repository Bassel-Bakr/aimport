//! Reads what slows a character down for a time after a jump (docs/porting-followup.md, C-008).

use contracts::scenario::profiles::Stumble;
use support::settings::Settings;

/// Reads what makes a character slower for a time after it has landed. Both settings have to be above 0.
pub(crate) fn read(profile: &Settings) -> Option<Stumble> {
    let [time, share] =
        ["JumpSpeedPenaltyDuration", "JumpSpeedPenaltyPercent"].map(|key| profile.signed(key));
    (time > 0.0 && share > 0.0).then(|| Stumble {
        share: 1.0 - share.min(1.0),
        time,
    })
}
