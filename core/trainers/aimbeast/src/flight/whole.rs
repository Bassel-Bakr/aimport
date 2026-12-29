//! Gives characters that fly by one speed for all their directions together a speed of their own for each of them
//! (docs/porting-followup.md, C-100).

use crate::common::steering::{DRIFTS, pauses};
use contracts::scenario::profiles::{Bot, Directions, Movement, Pattern, Swing};
use geometry::maths::Maths;
use physics::walking::weighed;

/// Reason for a bot that uses several directions at once.
const SHARED: &str = "its speed is a fixed share in each direction that it uses at once, not one for all of them together";

/// Counts the directions that a pattern uses at once: ahead, sideways and up.
fn used(pattern: &Pattern) -> usize {
    let swings = [pattern.sideways, pattern.forward, pattern.upward];
    swings.iter().flatten().count()
}

/// Divides the speed and the acceleration of a bot among the directions that its patterns use at once. Returns what is only
/// approximated by that.
pub(crate) fn settle(bot: &mut Bot) -> Vec<&'static str> {
    let Some(whole) = bot.character.movement.divide() else {
        return Vec::new();
    };
    let is_braked = whole.braking > 0.0 && bot.character.movement.speed > 0.0;
    let drifts = (is_braked && pauses(bot)).then_some(DRIFTS);
    let patterns = bot.patterns.iter().map(|pattern| &pattern.value);
    let fullest = patterns
        .filter(|pattern| pattern.upward.is_some() && used(pattern) > 1)
        .max_by_key(|pattern| used(pattern));
    let Some(pattern) = fullest else {
        return drifts.into_iter().collect();
    };
    let [level, up] = shares(&bot.character.movement.directions, pattern);
    let resting = pattern.upward.map_or(0.0, |swing| rest(&swing));
    let fades = whole.friction + fading(&bot.character.movement, pattern, level);
    let mean = level + (1.0 - level) * resting;
    share(&mut bot.character.movement, [mean, up]);
    if resting > 0.0 {
        if let Some(flight) = &mut bot.character.movement.flight {
            flight.resting = Some(1.0 / mean);
            flight.stopping = Some(flight.stopping.unwrap_or_default().max(fades));
        }
        return drifts.into_iter().collect();
    }
    drifts.into_iter().chain([SHARED]).collect()
}

/// Returns which share of its speed up or down a bot loses in a second once it only holds its keys for the level. These go on to speed it up, and the game cuts the whole speed to its highest one, which takes the same share of each direction: `acceleration · level / speed`. That only happens
/// at the highest speed, so not while the bot brakes and speeds up again after a turn to the other side, or from ahead to back.
fn fading(movement: &Movement, pattern: &Pattern, level: f64) -> f64 {
    if movement.speed <= 0.0 || movement.acceleration <= 0.0 {
        return 0.0;
    }
    let key = |swing: Option<Swing>| f64::from(u8::from(swing.is_some()));
    let [ahead, right, _] = weighed(
        &movement.directions,
        [key(pattern.forward), key(pattern.sideways), 0.0],
    );
    let whole = ahead.hypotenuse(right);
    let turning = 2.0 * movement.speed / movement.acceleration;
    let ways = [(pattern.forward, ahead), (pattern.sideways, right)];
    let ways = ways.into_iter().filter_map(|(swing, part)| {
        let swing = swing?;
        let time = f64::midpoint(swing.there.mean(), swing.back.mean()) + swing.pause.mean();
        Some(turning * part / whole / time.max(turning))
    });
    let busy = ways.sum::<f64>().min(1.0);
    movement.acceleration * level / movement.speed * (1.0 - busy)
}

/// Returns for which share of its time a bot flies neither up nor down.
fn rest(swing: &Swing) -> f64 {
    let rests = 2.0 * swing.pause.mean();
    let whole = swing.there.mean() + swing.back.mean() + rests;
    if whole > 0.0 { rests / whole } else { 0.0 }
}

/// Returns which shares of its speed a character has on the level and up while it uses all directions of a pattern, as its game
/// weighs their keys.
fn shares(factors: &Directions, pattern: &Pattern) -> [f64; 2] {
    let key = |swing: Option<Swing>| f64::from(u8::from(swing.is_some()));
    let keys = [pattern.forward, pattern.sideways, pattern.upward].map(key);
    let [ahead, right, up] = weighed(factors, keys);
    let level = ahead.hypotenuse(right);
    [level, up].map(|part| part / level.hypotenuse(up))
}

/// Leaves only shares of the speeds and the accelerations of a character that flies, on the level and up.
fn share(movement: &mut Movement, [level, up]: [f64; 2]) {
    movement.speed *= level;
    movement.acceleration *= level;
    if let Some(flight) = &mut movement.flight {
        flight.up_speed *= up;
        flight.down_speed *= up;
        flight.up_acceleration *= up;
        flight.down_acceleration *= up;
    }
}

#[cfg(test)]
mod tests;
