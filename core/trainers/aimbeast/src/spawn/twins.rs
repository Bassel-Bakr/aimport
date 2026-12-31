//! Tells which bots would always be in the same place as another one of their kind that has appeared at the same point (docs/porting-followup.md, C-125).

#[cfg(test)]
mod tests;

use contracts::scenario::Sourced;
use contracts::scenario::profiles::{Bot, First, Pattern, Range, Swing};

/// Tells whether nothing about the movement of a bot is left to chance or to what somebody does to it alone, so that two of them that appear at the same point always stay in the same place. It has to pass through others, to have a single pattern with fixed times, and to give no points.
///
/// The bot is as it was read. A caveat says that something of it is not in the neutral scenario, which might be chance, so there must be none. Only that its bites are lost is no matter.
pub(crate) fn is_certain(bot: &Sourced<Bot>) -> bool {
    let losses = bot.caveats.len();
    let bot = &bot.value;
    let acts = [
        bot.boost.is_some(),
        bot.dash.is_some(),
        bot.freeze.is_some(),
        bot.approach.is_some(),
        bot.gun.is_some(),
        bot.shove.is_some(),
        !bot.pushes.is_empty(),
    ];
    losses == usize::from(bot.bite > 0.0)
        && !acts.contains(&true)
        && !bot.blocks
        && !bot.waits
        && !bot.scores
        && bot.character.knockback == 0.0
        && bot.patterns.len() <= 1
        && (bot.patterns.is_empty() || is_fixed(bot.pattern_time))
        && bot.patterns.iter().all(repeats)
}

/// Tells whether a time is always the same.
fn is_fixed(time: Range) -> bool {
    time.min == time.max
}

/// Tells whether a bot always does the same with a pattern, wherever the player is.
fn repeats(pattern: &Sourced<Pattern>) -> bool {
    let is_whole = pattern.caveats.is_empty();
    let pattern = &pattern.value;
    let First {
        sideways,
        forward,
        upward,
    } = pattern.first;
    let ways = [
        (pattern.sideways, sideways),
        (pattern.forward, forward),
        (pattern.upward, upward),
    ];
    let is_same = |swing: Swing| {
        let times = [swing.there, swing.back, swing.pause];
        times.into_iter().chain(swing.first).all(is_fixed)
    };
    let mut ways = ways.into_iter();
    let depends = [
        pattern.jumps.is_some(),
        pattern.crouching.is_some(),
        pattern.distance.is_some(),
        pattern.mate_distance.is_some(),
        pattern.crossing.is_some(),
        pattern.reaction.is_some(),
        pattern.recording.is_some(),
        pattern.detour.is_some(),
    ];
    is_whole
        && !depends.contains(&true)
        && pattern.draws.iter().all(Option::is_none)
        && pattern.lifts.iter().all(Option::is_none)
        && pattern.time.is_none_or(is_fixed)
        && pattern.walls.is_none_or(|walls| is_fixed(walls.delay))
        && ways.all(|(swing, first)| swing.is_none_or(|swing| first.is_some() && is_same(swing)))
}
