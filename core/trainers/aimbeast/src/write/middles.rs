//! Lets bots begin in the middle of a way that they go to and fro (docs/porting-followup.md, C-051).
//!
//! The first way of such a bot is shorter than all later ones, and here all ways to one side last equally long. So its first way to the side is a movement profile of its own, which the bot takes once. The one
//! after that goes to the other side first and lasts as long as the run, so the first one never comes back in a life. A change of the profile does nothing to a flight up and down, so an event leads that
//! over its first way (`flight/write.rs`). If nothing is in its way, its flight also turns it around to the sides, so it needs no second profile (`write/movement.rs`).

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::common::free::{is_free, is_slanted};
use contracts::scenario::Scenario;
use contracts::scenario::profiles::{Bot, Pattern, Range, Start};
use physics::obstacles::Obstacles;
use std::cell::OnceCell;

/// Returns a scenario without shorter first ways to the side, or nothing if there are none.
pub(crate) fn settle(scenario: &Scenario) -> Option<Scenario> {
    let run = scenario.time_limit.value * scenario.time_scale.value;
    let map = scenario.geometry.as_ref().map(|map| &map.value);
    let walls = OnceCell::new();
    let mut new = scenario.clone();
    let mut is_changed = false;
    for kind in &mut new.bots.value.kinds {
        let bot = kind.profile.as_mut().map(|bot| &mut bot.value);
        let Some((bot, first)) = bot.and_then(|bot| shorter(bot).map(|first| (bot, first))) else {
            continue;
        };
        let is_led = is_slanted(bot)
            && map.is_some_and(|map| {
                let walls = walls.get_or_init(|| Obstacles::of(map));
                is_free(bot, map.areas(&kind.name), walls)
            });
        is_changed |= if first <= AIMBEAST.play_gaits.first {
            skip(bot)
        } else {
            !is_led && begin(bot, first, run)
        };
    }
    is_changed.then_some(new)
}

/// Lets a bot begin with its second way, because its first one is over before a new bot moves at all.
fn skip(bot: &mut Bot) -> bool {
    for own in bot.patterns.iter_mut().map(|pattern| &mut pattern.value) {
        for swing in [&mut own.sideways, &mut own.upward].into_iter().flatten() {
            swing.first = None;
        }
        turn_around(&mut own.first.sideways);
        turn_around(&mut own.first.upward);
    }
    true
}

/// Gives a bot a movement profile for its first way of some seconds, and one for the rest of a run. The time of a profile begins when the bot appears, and its way a bit later. Tells whether it changes
/// anything.
fn begin(bot: &mut Bot, first: f64, run: f64) -> bool {
    let Some(pattern) = bot.patterns.first_mut() else {
        return false;
    };
    let own = &mut pattern.value;
    let Some(level) = &mut own.sideways else {
        return false;
    };
    level.first = None;
    own.turns = true;
    let time = first + AIMBEAST.play_gaits.first;
    own.time = Some(Range::new(time, time));
    let mut later = pattern.clone();
    let rest: &mut Pattern = &mut later.value;
    turn_around(&mut rest.first.sideways);
    rest.time = Some(Range::new(run, run));
    rest.name.push_str(" 2");
    bot.patterns.push(later);
    bot.patterns_in_order = true;
    true
}

/// Lets a movement begin in the other direction.
fn turn_around(start: &mut Option<Start>) {
    if let Some(start) = start {
        start.half = start.half.opposite();
    }
}

/// Returns the time of the first way of a bot, if it goes to and fro between two places in even ways and that one is shorter.
fn shorter(bot: &Bot) -> Option<f64> {
    let [pattern] = &bot.patterns[..] else {
        return None;
    };
    let swing = pattern.value.sideways.or(pattern.value.upward)?;
    let is_even = swing.there == swing.back && swing.there.min == swing.there.max;
    let first = swing.first?;
    let is_shorter = first.max < swing.there.min && first.min > 0.0;
    (bot.keeps_view && is_even && is_shorter).then(|| first.mean())
}
