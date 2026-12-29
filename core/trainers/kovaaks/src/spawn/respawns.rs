//! Reads and writes how long a dead bot stays away (docs/porting-followup.md, C-102).

#[cfg(test)]
mod tests;

use crate::common::times::times;
use crate::file::sections::Pair;
use contracts::scenario::profiles::Range;
use support::settings::Settings;

/// Setting of a bot for whether it always comes back after the shortest time.
const SHORTEST: &str = "UseMinimumRespawnTime";

/// Reads how long a bot with this character stays away.
pub(crate) fn read(bot: &Settings, body: &Settings) -> Range {
    let delay = times(body, "MinRespawnDelay", "MaxRespawnDelay");
    if bot.flag(SHORTEST) {
        Range::new(delay.min, delay.min)
    } else {
        delay
    }
}

/// Returns the setting of a bot that stays away for this long.
pub(crate) fn write(delay: Range) -> Pair {
    (SHORTEST, (delay.min == delay.max).to_string())
}
