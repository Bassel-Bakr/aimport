//! Finds bots that jumps slow down for a time (docs/porting-followup.md, C-008).

#[cfg(test)]
mod tests;

use contracts::scenario::profiles::Bot;
use support::settings::Settings;

/// Reason for a bot that keeps its speed after jumps.
const STEADY: &str = "it is not slower for a time after a jump";

/// Says what is lost if jumps slow a bot down for a time. Both settings have to be above 0.
pub(crate) fn caveat(bot: &Bot, body: &Settings) -> Option<&'static str> {
    let keys = ["JumpSpeedPenaltyDuration", "JumpSpeedPenaltyPercent"];
    let is_slowed = keys.iter().all(|key| body.signed(key) > 0.0);
    let falls = !bot.character.movement.floats();
    (is_slowed && falls && bot.moves_level()).then_some(STEADY)
}
