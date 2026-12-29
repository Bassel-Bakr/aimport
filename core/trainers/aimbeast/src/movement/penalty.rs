//! Leaves out what slows a character down for a time after a jump (docs/porting-followup.md, C-008).

#[cfg(test)]
mod tests;

use contracts::scenario::profiles::Bot;

/// Reason for a bot that keeps its speed after jumps.
const STEADY: &str = "it is not slower for a time after a jump";

/// Lets jumps leave the speed of a bot as it is, and says so if they slow it down.
pub(crate) fn settle(bot: &mut Bot) -> Option<&'static str> {
    let is_slowed = bot.character.movement.stumble.take().is_some();
    let falls = !bot.character.movement.floats();
    (is_slowed && falls && bot.moves_level()).then_some(STEADY)
}
