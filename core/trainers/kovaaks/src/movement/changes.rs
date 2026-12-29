//! Keeps the ways of a bot as long as they are in the source if they go on while its movement profile changes. KovaaKs begins the
//! time of a way anew then (docs/porting-followup.md, C-013).

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use contracts::scenario::profiles::{Bot, First, Pattern, Range, Renewal, Start, Swing};
use geometry::maths::Maths;
use simulation::renewals::mean_ways;
use std::mem;

/// Reason for a bot whose movement profiles become one.
const MERGED: &str = "its movement profiles change before a way is over, so they are one here. Its ways last as long on \
                      average and are spread as much, but the rhythm of the changes is lost";

/// Reason for a bot whose ways would last longer with their own times.
const SHORTER: &str = "KovaaKs begins the time of a way anew when the movement profile changes, so the times are shorter \
                       here. The ways last as long on average, but are spread differently";

/// A movement of a pattern on the level: to the sides, or ahead and back.
type Way = fn(&mut Pattern) -> &mut Option<Swing>;

/// Both of them.
const WAYS: [Way; 2] = [
    |pattern| &mut pattern.sideways,
    |pattern| &mut pattern.forward,
];

/// Changes the patterns of a bot whose ways go on from one to the next, so that they last as long in KovaaKs, and returns what is
/// different then.
pub(crate) fn fit(bot: &mut Bot) -> Option<&'static str> {
    if !goes_on(bot) {
        return None;
    }
    if is_quick(bot) && is_alike(bot) {
        merge(bot);
        return Some(MERGED);
    }
    shorten(bot);
    Some(SHORTER)
}

/// Tells whether the ways of a bot go on when it takes another pattern.
pub(crate) fn goes_on(bot: &Bot) -> bool {
    let mut patterns = bot.patterns.iter().map(|it| &it.value);
    let is_plain = |it: &Pattern| !it.turns && it.renewal.is_none();
    bot.patterns.len() > 1 && bot.has_direction() && patterns.all(is_plain)
}

/// Tells whether each way of a bot lasts at least as long as it keeps any pattern, so that the end of each way draws a pattern anew.
fn is_quick(bot: &Bot) -> bool {
    let patterns = || bot.patterns.iter().map(|it| &it.value);
    let stays = patterns().map(|it| it.time.unwrap_or(bot.pattern_time).max);
    let swings = patterns().flat_map(|it| [it.sideways, it.forward]);
    let ways = swings.flatten().flat_map(|swing| [swing.there, swing.back]);
    let shortest = ways.map(|way| way.min).fold(f64::INFINITY, f64::min);
    stays.fold(0.0, f64::max) <= shortest
}

/// Tells whether the patterns of a bot only differ in their ways, and all move in the same directions. Keys for jumps and for
/// crouching follow the changes, so none may have some. The one of a bot that flies or has a jetpack goes on like its ways.
fn is_alike(bot: &Bot) -> bool {
    let movement = &bot.character.movement;
    let flies = movement.jetpack.is_some() || movement.flight.is_some();
    let others = |pattern: &Pattern| {
        let moves = [pattern.sideways, pattern.forward].map(|swing| swing.is_some());
        let others = Pattern {
            name: String::new(),
            weight: 0.0,
            time: None,
            sideways: None,
            forward: None,
            draws: [None; 2],
            first: First::default(),
            crossing: None,
            trail: None,
            ..pattern.clone()
        };
        (moves, others)
    };
    let mut patterns = bot.patterns.iter().map(|it| others(&it.value));
    let has_keys = |it: &Pattern| it.jumps.is_some() && !flies || it.crouching.is_some();
    let Some(first) = patterns.next() else {
        return false;
    };
    let is_free = !has_keys(&first.1) && first.1.recording.is_none();
    is_free && patterns.all(|other| other == first)
}

/// Makes one pattern of all, whose ways have the mean and the spread of all ways that the bot draws.
fn merge(bot: &mut Bot) {
    let shares = Vec::from_iter(bot.patterns.iter().map(|it| bot.share(&it.value)));
    let ways = WAYS.map(|way| {
        let patterns = bot.patterns.iter_mut();
        let swings = patterns.filter_map(|it| *way(&mut it.value));
        mixed(&Vec::from_iter(shares.iter().copied().zip(swings)))
    });
    let mut patterns = mem::take(&mut bot.patterns).into_iter();
    let Some(mut only) = patterns.next() else {
        return;
    };
    for other in patterns {
        only.sources.extend(other.sources);
        only.caveats.extend(other.caveats);
    }
    only.caveats.sort_unstable();
    only.caveats.dedup();
    only.value.weight = 1.0;
    only.value.time = None;
    only.value.draws = [None; 2];
    [only.value.sideways, only.value.forward] = ways;
    bot.patterns.push(only);
}

/// Returns a movement with the mean and the spread of some others by how often each comes, if there are any.
fn mixed(swings: &[(f64, Swing)]) -> Option<Swing> {
    let part = |part: fn(&Swing) -> Range| {
        let parts = swings.iter().map(|(share, swing)| (*share, part(swing)));
        spread(&Vec::from_iter(parts))
    };
    (!swings.is_empty()).then(|| Swing {
        there: part(|swing| swing.there),
        back: part(|swing| swing.back),
        pause: part(|swing| swing.pause),
        ..Swing::default()
    })
}

/// Returns the range with the mean of some others by how often each comes, and with their spread as far as it has no time below all
/// of them. The spread of a range is a twelfth of the square of its length.
fn spread(ranges: &[(f64, Range)]) -> Range {
    let all: f64 = ranges.iter().map(|(share, _)| share).sum();
    let mean = |value: fn(&Range) -> f64| {
        let values = ranges.iter().map(|(share, range)| share * value(range));
        values.sum::<f64>() / all
    };
    let middle = mean(|range| range.mean());
    let squares =
        mean(|range| range.mean().whole_power(2) + (range.max - range.min).whole_power(2) / 12.0);
    let least = ranges.iter().map(|(_, range)| range.min);
    let least = least.fold(f64::INFINITY, f64::min);
    let reach = (3.0 * (squares - middle * middle).max(0.0)).sqrt();
    let half = reach.min(middle - least);
    Range::new(middle - half, middle + half)
}

/// Makes the times of a bot shorter until its ways last as long on average as if they went on. Its first directions do not come back at
/// each change.
fn shorten(bot: &mut Bot) {
    let wanted = mean_ways(bot);
    let own = Vec::from_iter(bot.patterns.iter().map(|it| it.value.clone()));
    for pattern in &mut bot.patterns {
        let first = &mut pattern.value.first;
        for start in [&mut first.sideways, &mut first.forward] {
            *start = start.map(|start| Start {
                returns: false,
                ..start
            });
        }
    }
    for (axis, wanted) in wanted.into_iter().enumerate() {
        let Some(wanted) = wanted else { continue };
        let [mut low, mut high] = [0.0, 1.0];
        for _ in 0..KOVAAKS.movement_changes.rounds {
            let factor = f64::midpoint(low, high);
            scale(bot, &own, axis, factor);
            let found = mean_ways(&anew(bot))[axis];
            if found.is_some_and(|found| found > wanted) {
                high = factor;
            } else {
                low = factor;
            }
        }
        scale(bot, &own, axis, f64::midpoint(low, high));
    }
}

/// Gives the patterns of a bot a part of their own times in one of the two directions. The first way ahead or back lasts as long as the
/// longer one, because the game leaves out its factor (`FUN_1411d6cd0`).
fn scale(bot: &mut Bot, own: &[Pattern], axis: usize, factor: f64) {
    for (pattern, own) in bot.patterns.iter_mut().zip(own) {
        let swing = [own.sideways, own.forward][axis].map(|swing| {
            let [there, back] = [swing.there, swing.back].map(|time| time.times(factor));
            let longest = if there.mean() < back.mean() {
                back
            } else {
                there
            };
            Swing {
                there,
                back,
                first: (axis == 1).then_some(longest),
                ..swing
            }
        });
        *WAYS[axis](&mut pattern.value) = swing;
    }
}

/// Returns a bot whose times begin anew with each pattern, as they do in the game.
pub(crate) fn anew(bot: &Bot) -> Bot {
    let mut bot = bot.clone();
    for pattern in &mut bot.patterns {
        pattern.value.renewal = Some(Renewal {
            returns: [false; 2],
            at_spawn: true,
        });
    }
    bot
}
