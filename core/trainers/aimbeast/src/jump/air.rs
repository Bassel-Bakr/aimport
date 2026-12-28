//! How much of its time a bot is in the air.

use crate::AIMBEAST;
use crate::jump::boosts;
use crate::jump::tries::tries;

use contracts::scenario::profiles::{Bot, Movement, Pattern, weighted_mean};
use physics::falls::Fall;

/// Returns how much of its time a bot is in the air, with all its movement profiles.
pub(crate) fn time_in_air(bot: &Bot) -> f64 {
    let movement = &bot.character.movement;
    if movement.floats() {
        return 1.0;
    }
    let shares = bot.patterns.iter().map(|pattern| {
        let share = in_jumps(&pattern.value, bot);
        (share, bot.share(&pattern.value))
    });
    let jumps = weighted_mean(&shares.collect::<Vec<_>>()).unwrap_or_default();
    jumps.max(boosts::time_in_air(bot))
}

/// Returns how much of its time a bot that falls is in the air with a movement profile. Without
/// a jetpack, a try to jump only counts after it has landed. Jumps in the air would make that
/// time a bit longer.
fn in_jumps(pattern: &Pattern, bot: &Bot) -> f64 {
    let movement = &bot.character.movement;
    let Some([timer, chance]) = tries(pattern, bot) else {
        return 0.0;
    };
    if movement.jetpack.is_some() {
        return AIMBEAST.jump_air.with_jetpack;
    }
    let time = flight_time(movement);
    let missed = (time / timer).ceil().max(1.0) - 1.0;
    time / (timer * (missed + chance.recip()))
}

/// Returns the mean time from a jump off the ground to the landing.
pub(crate) fn flight_time(movement: &Movement) -> f64 {
    let fall = Fall::new(movement, 0.0, movement.jump_speed.mean());
    fall.map_or(f64::INFINITY, |fall| fall.time())
}
