//! Reads when and how often a bot uses an ability of its character.
//!
//! A bot tries all its abilities in even steps, but only while it wants to. It draws that anew after a
//! random time. Each try blocks the ability for a time of its own, even if it was not ready. All these
//! times start in the moment of a try, so another try at their end comes too early.

use contracts::scenario::profiles::{FARTHEST, Heading, Range};
use support::settings::Settings;

/// Shortest time in seconds between two tries of a bot to use an ability, because it only
/// tries once in a frame.
pub(crate) const SHORTEST_TRY: f64 = 0.01;

/// Share of the time between two tries that only comes from rounded numbers.
pub(crate) const ROUNDING: f64 = 1e-6;

/// Largest angle in degrees between the view of a bot and its target.
const BEHIND: f64 = 180.0;

/// Health of a character that nothing has hurt, in percent.
const UNHURT: f64 = 100.0;

/// Reason for the limits of an ability.
pub(crate) const NO_LIMITS: &str =
    "its limits for the distance, the angle and the health do not count";

/// Tells whether an ability follows the keys of the bot and not its view.
pub(crate) fn is_along(ability: &Settings) -> bool {
    ability.flag("MainVelocitySetToMovementKeys")
}

/// Tells whether a bot ever wants to use an ability without being hurt.
pub(crate) fn is_used(ability: &Settings, bot: &Settings) -> bool {
    let places = ["AIUseInCombat", "AIUseOutOfCombat"];
    bot.signed("UseAbilityFrequency") > 0.0 && places.iter().any(|key| ability.flag(key))
}

/// Tells whether an ability only works at some distances, at some angles or with some health.
pub(crate) fn is_limited(ability: &Settings) -> bool {
    let number = |key| ability.number(key).unwrap_or_default();
    let lowest = ["AIMinTargDist", "AIMinSelfHealth", "AIMinTargHealth"];
    let health = ["AIMaxSelfHealth", "AIMaxTargHealth"];
    number("AIMaxTargDist") < FARTHEST
        || number("AIMaxTargFOV") < BEHIND
        || lowest.iter().any(|key| number(key) > 0.0)
        || health.iter().any(|key| number(key) < UNHURT)
}

/// Tells whether hits make a bot use an ability.
pub(crate) fn hurts(ability: &Settings) -> bool {
    let ignored = ability.number("AIDamageReactionIgnoreChance");
    ability.flag("AIDamageReaction") && ignored.unwrap_or_default() < 1.0
}

/// Returns where an ability leads, if the bot moves along its keys or does not.
pub(crate) fn heading(ability: &Settings, has_keys: bool) -> Heading {
    if is_along(ability) && has_keys {
        Heading::Moving
    } else if ability.signed("MainVelocity") < 0.0 {
        Heading::Back
    } else {
        Heading::Ahead
    }
}

/// Returns the time from one dash to the next. With several charges, the time for a new one decides
/// how many dashes there are, whatever the tries are.
pub(crate) fn pause(ability: &Settings, bot: &Settings) -> Range {
    let number = |key| ability.number(key).unwrap_or_default();
    let step = step(bot);
    let block = step * tries_after(number("AIReuseTimer"), step);
    let ready = block * tries_after(number("DelayAfterUse"), block);
    let charge = number("ChargeTimer");
    let charge = if number("MaxCharges") > 1.0 {
        charge
    } else {
        block * (charge / block - ROUNDING).ceil()
    };
    let shortest = ready.max(charge);
    Range::new(shortest, shortest + 2.0 * wait(bot, step))
}

/// Returns the time between two tries of a bot to use its abilities.
pub(crate) fn step(bot: &Settings) -> f64 {
    let step = bot.number("AbilityUseTimer").unwrap_or_default();
    step.max(SHORTEST_TRY)
}

/// Returns the mean time that a bot with this time between two tries does not want to use an ability
/// that is ready. It waits for the rest of the time until it draws anew, and then for all draws
/// against it. A draw lasts at least until the next try.
pub(crate) fn wait(bot: &Settings, step: f64) -> f64 {
    let chance = bot.signed("UseAbilityFrequency").min(1.0);
    let draw = bot.range("UseAbilityFreqMinTime", "UseAbilityFreqMaxTime");
    let draw = draw.mean().max(step);
    let rest = (draw + step) / 2.0;
    (1.0 - chance) * (rest + draw * (1.0 - chance) / chance)
}

/// Returns which try is the first one after a time that started at a try, with this time between two
/// tries. One at the end of the time comes too early.
pub(crate) fn tries_after(time: f64, step: f64) -> f64 {
    (time / step + ROUNDING).floor() + 1.0
}
