//! Says how far a character moves ahead and back while it moves sideways, and when it takes new directions.

use contracts::scenario::profiles::{Bot, Directions, weighted_mean};
use geometry::maths::Maths;

/// Reason for a character that moves another way ahead than back while it moves sideways.
const ONE_PART: &str = "KovaaKs has one number for ahead and back, so how far it moves that way \
                        while it moves sideways is a mean";

/// Reason for a bot that keeps its last direction while it is in the air.
pub(crate) const TURNS: &str =
    "it also takes new directions in the air, where it keeps its last one in the source";

/// Returns how far a character moves ahead and back for each part sideways, with the same
/// weight for both.
pub(crate) fn both_parts(directions: Directions) -> Vec<(f64, f64)> {
    vec![(directions.ahead_part, 1.0), (directions.back_part, 1.0)]
}

/// Returns how far a bot moves ahead and back for each part sideways, with how often it
/// does. It is empty for a bot that never moves sideways and another way at once.
pub(crate) fn parts_in_use(bot: &Bot) -> Vec<(f64, f64)> {
    let movement = &bot.character.movement;
    let Directions {
        ahead_part,
        back_part,
        ..
    } = movement.directions;
    let patterns = bot.patterns.iter().map(|pattern| &pattern.value);
    let diagonal = patterns.filter(|it| it.sideways.is_some() && movement.speed > 0.0);
    let parts = diagonal.flat_map(|pattern| {
        let [_, ahead, back] = pattern.shares();
        let parts = [(ahead_part, ahead), (back_part, back)].into_iter();
        parts.filter_map(|(part, share)| Some((part, bot.share(pattern) * share?)))
    });
    parts.collect()
}

/// Tells whether a bot that keeps its last direction in the air gets new ones there, because it
/// moves to a side, ahead or back with any of its patterns while it floats, jumps or uses its
/// jetpack.
pub(crate) fn turns_in_air(bot: &Bot) -> bool {
    let movement = &bot.character.movement;
    let with_jetpack = movement.jetpack.map_or(0.0, |jetpack| jetpack.air_control);
    let can_move = movement.air_control.max(with_jetpack) > 0.0;
    let mut patterns = bot.patterns.iter().map(|pattern| &pattern.value);
    let turns = patterns.any(|pattern| {
        let is_in_air = movement.floats() || pattern.jumps.is_some();
        is_in_air && (pattern.sideways.is_some() || pattern.forward.is_some())
    });
    movement.keeps_direction && can_move && turns
}

/// Returns the number that gives a character the mean of its speeds ahead or back, and
/// sideways, from how far it moves for each part sideways and how often it does.
pub(crate) fn forward_part(parts: &[(f64, f64)]) -> f64 {
    let mean = |speed: fn(f64) -> f64| {
        let speeds = parts.iter();
        let speeds = speeds.map(|(part, weight)| (speed(*part) / part.hypotenuse(1.0), *weight));
        weighted_mean(&speeds.collect::<Vec<_>>()).unwrap_or(1.0)
    };
    mean(|part| part) / mean(|_| 1.0)
}

/// Returns the reason if not all of these numbers are the same.
pub(crate) fn part_reason(parts: &[(f64, f64)]) -> Option<&'static str> {
    let mut others = parts.iter().skip(1);
    others
        .any(|(part, _)| *part != parts[0].0)
        .then_some(ONE_PART)
}
