//! Gives characters that fly by one speed for all their directions together a speed of their own for each of them
//! (docs/porting-followup.md, C-100).

use crate::common::steering::{DRIFTS, pauses};
use contracts::scenario::profiles::{Bot, Movement, Pattern};

/// Reason for a bot that uses several directions at once.
const SHARED: &str = "its speed is the same share in each direction that it uses at once, not one for all of them together";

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
    let patterns = || bot.patterns.iter().map(|pattern| &pattern.value);
    let most = patterns().map(used).max().unwrap_or_default();
    if most < 2 || !patterns().any(|pattern| pattern.upward.is_some()) {
        return drifts.into_iter().collect();
    }
    share(&mut bot.character.movement, 1.0 / (most as f64).sqrt());
    drifts.into_iter().chain([SHARED]).collect()
}

/// Leaves only a share of the speeds and the accelerations of a character that flies.
fn share(movement: &mut Movement, share: f64) {
    movement.speed *= share;
    movement.acceleration *= share;
    if let Some(flight) = &mut movement.flight {
        flight.up_speed *= share;
        flight.down_speed *= share;
        flight.up_acceleration *= share;
        flight.down_acceleration *= share;
    }
}
