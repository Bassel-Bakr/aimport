//! Lets a bot begin in its first direction after each restart, too.
//!
//! A bot that ends its life close to a wall keeps the factors with which that wall changed the weights of
//! its directions, and it chooses the first direction of its next life with them. A short movement profile without a
//! direction before the real one gives the bot time to look for walls again, which sets the factors back
//! (docs/porting-followup.md, C-078). That costs nothing for a bot that waits for a hit anyway.

use crate::common::profiles::PROFILES;
use crate::file::files::Profile;
use crate::file::format::Value;
use crate::file::parts::NamedValue;
use crate::file::parts::number;
use crate::file::parts::scenario_text;
use contracts::model::profiles::First;
use contracts::model::profiles::Range;

/// How long the short movement profile lasts. The bot looks for walls in each frame.
const SHORT: f64 = 0.1;

/// How long the real one lasts, which is longer than any run.
const ENDLESS: f64 = 99_999.0;

/// Largest share by which a time of a file may be off, because its numbers are less exact.
const INEXACT: f64 = 1e-3;

/// Reason for a bot that has no time for a short movement profile.
pub(crate) const OTHER_WAY: &str =
    "it may begin in the other direction after a life that ended close to a wall";

/// Tells whether a bot always begins in the same direction to a side, ahead or back.
pub(crate) fn is_known(first: First) -> bool {
    first.sideways.is_some() || first.forward.is_some()
}

/// Returns the name of the short movement profile before another one.
pub(crate) fn name(profile: &str) -> String {
    format!("{profile} Start")
}

/// Returns the records of a bot for the short movement profile with this name.
pub(crate) fn records(name: &str) -> Vec<NamedValue> {
    let [profile, weight, has_time, min, max] = PROFILES[0];
    vec![
        (profile, scenario_text(name)),
        (weight, number(1.0)),
        (has_time, Value::Bool(true)),
        (min, number(SHORT)),
        (max, number(SHORT)),
    ]
}

/// Returns the time of the movement profile after the short one.
pub(crate) fn endless() -> Range {
    Range::new(ENDLESS, ENDLESS)
}

/// Tells whether the first movement profile of a bot is only a short one before another one that never
/// ends.
pub(crate) fn is_short_first(bot: &Profile) -> bool {
    let [short, endless] = [PROFILES[0], PROFILES[1]].map(|[_, _, has_time, min, max]| {
        let time = bot.range(min, max);
        bot.flag(has_time).then_some(time)
    });
    bot.number("MovementProfilesCount").round() == 2.0
        && bot.flag("SwapMovementProfiles?")
        && bot.flag("CycleMovementProfiles?")
        && !bot.flag("RandomizeProfileOnSpawn?")
        && short.is_some_and(|time| time.max <= SHORT * (1.0 + INEXACT))
        && endless.is_some_and(|time| time.min >= ENDLESS * (1.0 - INEXACT))
}
