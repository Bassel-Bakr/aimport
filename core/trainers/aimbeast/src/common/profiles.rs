//! The movement profiles of a bot: the records that lead to them, and what several features need of them.

use crate::file::files::Profile;
use contracts::model::Sourced;
use contracts::model::profiles::Bot;
use contracts::model::profiles::Half;
use contracts::model::profiles::Pattern;
use contracts::model::profiles::Start;
use contracts::model::profiles::Swing;

/// Records of a movement profile for the stops between left and right, and between ahead and back:
/// their chance, and the ends of their time. The bot of the installed game takes them from its
/// movement profile, but no known file has them (docs/porting-followup.md, C-028).
pub(crate) const PAUSES: [[&str; 3]; 2] = [
    [
        "LR Swap Pause Chance",
        "LR Swap Pause Time",
        "LR Swap Pause Time Max",
    ],
    [
        "FB Swap Pause Chance",
        "FB Swap Pause Time",
        "FB Swap Pause Time Max",
    ],
];

/// Returns the records of a bot for the movement profile with a number: its name, its weight,
/// whether it has its own time until the next one, and the ends of that.
macro_rules! slot {
    ($number:literal) => {
        [
            concat!("MovementProfile", $number),
            concat!("MovementProfileWeight", $number),
            concat!("MovementProfile", $number, "OverrideSwapTime"),
            concat!("MovementProfile", $number, "SwapTimeMin"),
            concat!("MovementProfile", $number, "SwapTimeMax"),
        ]
    };
}

/// Records of a bot for each movement profile.
pub(crate) const PROFILES: [[&str; 5]; 10] = [
    slot!("01"),
    slot!("02"),
    slot!("03"),
    slot!("04"),
    slot!("05"),
    slot!("06"),
    slot!("07"),
    slot!("08"),
    slot!("09"),
    slot!("10"),
];

/// Returns the movement profile that a bot uses for most of its time, or the first such one.
pub(crate) fn longest_used<'a>(
    bot: &Bot,
    patterns: impl IntoIterator<Item = &'a Sourced<Pattern>>,
) -> Option<&'a Sourced<Pattern>> {
    let longer = |one: &'a Sourced<Pattern>, other: &'a Sourced<Pattern>| {
        let is_longer = bot.share(&other.value) > bot.share(&one.value);
        if is_longer { other } else { one }
    };
    patterns.into_iter().reduce(longer)
}

/// Tells whether a bot never takes the same direction twice in a row. The game has the switch for
/// that off if a file from before lacks it.
pub(crate) fn avoids_repeating(profile: &Profile) -> bool {
    let key = "AvoidRepeatingDodgeDirections";
    (profile.is_plain() || profile.value(key).is_some()) && profile.flag(key)
}

/// Returns the weights of the two directions of a movement, if there is one. They only count for the
/// first direction, because the bot then takes both in turns (docs/porting-followup.md, C-040).
pub(crate) fn weights(movement: Option<Swing>, first: Option<Start>) -> [f64; 2] {
    match first.map(|start| start.half) {
        _ if movement.is_none() => [0.0, 0.0],
        Some(Half::There) => [1.0, 0.0],
        Some(Half::Back) => [0.0, 1.0],
        None => [1.0, 1.0],
    }
}
