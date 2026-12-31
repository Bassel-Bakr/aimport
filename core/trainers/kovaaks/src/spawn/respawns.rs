//! Reads and writes how long a dead bot stays away (docs/porting-followup.md, C-102).

#[cfg(test)]
mod tests;

use crate::common::times::times;
use crate::file::sections::Pair;
use contracts::scenario::profiles::Range;
use support::settings::Settings;

/// Setting of a bot for whether it always comes back after the shortest time.
const SHORTEST: &str = "UseMinimumRespawnTime";

/// Reads how long a bot with this character stays away. With the switch, that is the shortest time itself, also if the longest one is shorter (0x1410655e1 to 0x141065633).
pub(crate) fn read(bot: &Settings, body: &Settings) -> Range {
    let longest = if bot.flag(SHORTEST) {
        "MinRespawnDelay"
    } else {
        "MaxRespawnDelay"
    };
    times(body, "MinRespawnDelay", longest)
}

/// Returns the setting of a bot that stays away for this long.
pub(crate) fn write(delay: Range) -> Pair {
    (SHORTEST, (delay.min == delay.max).to_string())
}
