//! Lets a bot begin in its first direction after each restart, too.
//!
//! A bot that ends its life close to a wall keeps the factors with which that wall changed the weights of
//! its directions, and it chooses the first direction of its next life with them. A short movement profile without a
//! direction before the real one gives the bot time to look for walls again, which sets the factors back
//! (docs/porting-followup.md, C-078). That costs nothing for a bot that waits for a hit anyway.
//!
//! A bot that soon turns around in the source gets a short movement profile, too. It goes in its first direction with
//! that, and the change of the profile turns it around (C-079).

use crate::AIMBEAST;
use crate::common::profiles::PROFILES;
use crate::file::files::Profile;
use crate::file::format::Value;
use crate::file::parts::{NamedValue, number, scenario_text};
use crate::movement::read::{finishes, turns_around};
use contracts::scenario::Sourced;
use contracts::scenario::profiles::{First, Half, Pattern, Range};

/// How long the short movement profile lasts. The bot looks for walls in each frame.
pub(crate) const SHORT: Range = Range { min: 0.1, max: 0.1 };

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

/// Returns the records of a bot for the short movement profile with this name and time.
pub(crate) fn records(name: &str, time: Range) -> Vec<NamedValue> {
    let [profile, weight, has_time, min, max] = PROFILES[0];
    vec![
        (profile, scenario_text(name)),
        (weight, number(1.0)),
        (has_time, Value::Bool(true)),
        (min, number(time.min)),
        (max, number(time.max)),
    ]
}

/// Returns the time of the movement profile after the short one.
pub(crate) fn endless() -> Range {
    Range::new(
        AIMBEAST.movement_restarts.endless,
        AIMBEAST.movement_restarts.endless,
    )
}

/// What a bot does with a short movement profile before its real one.
#[derive(Debug)]
pub(crate) struct Beginning {
    /// How long it goes to the other side. Without it, the bot has no direction yet.
    pub detour: Option<Range>,
    /// The file of the short movement profile, as the report shows it.
    pub sources: Vec<String>,
}

/// Returns what a bot does with its first movement profile, if that is only a short one before another one that never
/// ends. Both are read by their number.
pub(crate) fn beginning(
    bot: &Profile,
    mut read: impl FnMut(usize) -> Sourced<Pattern>,
) -> Option<Beginning> {
    let time = first_time(bot)?;
    let [first, main] = [0, 1].map(&mut read);
    if !first.value.has_direction() {
        let is_short = time.max <= SHORT.max * (1.0 + AIMBEAST.movement_restarts.inexact);
        return is_short.then_some(Beginning {
            detour: None,
            sources: first.sources,
        });
    }
    let [side, main_side] = [&first, &main].map(|it| it.value.first.sideways.map(|it| it.half));
    let turns = !finishes(bot) && turns_around(&first) && turns_around(&main);
    let is_same = first.value.sideways.is_some() && first.value.sideways == main.value.sideways;
    let is_opposite = side.map(Half::opposite) == main_side;
    (turns && is_same && is_opposite).then_some(Beginning {
        detour: Some(time),
        sources: first.sources,
    })
}

/// Returns how long a bot takes its first movement profile, if it does so once in each life and then takes another one
/// that never ends.
fn first_time(bot: &Profile) -> Option<Range> {
    let [short, endless] = [PROFILES[0], PROFILES[1]].map(|[_, _, has_time, min, max]| {
        let time = bot.range(min, max);
        bot.flag(has_time).then_some(time)
    });
    let is_once = bot.number("MovementProfilesCount").round() == 2.0
        && bot.flag("SwapMovementProfiles?")
        && bot.flag("CycleMovementProfiles?")
        && !bot.flag("RandomizeProfileOnSpawn?")
        && endless.is_some_and(|time| {
            time.min
                >= AIMBEAST.movement_restarts.endless * (1.0 - AIMBEAST.movement_restarts.inexact)
        });
    short.filter(|_| is_once)
}
