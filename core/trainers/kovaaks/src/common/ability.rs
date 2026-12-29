//! Reads when and how often a bot uses an ability of its character.
//!
//! A bot tries all its abilities in even steps, but only while it wants to. It draws that anew after a
//! random time. Each try blocks the ability for a time of its own, even if it was not ready. All these
//! times start in the moment of a try, so another try at their end comes too early.

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use crate::common::times::share;
use contracts::SCENARIO;
use contracts::scenario::profiles::{Heading, Range};
use support::settings::Settings;

/// Reason for the limits of an ability.
const NO_LIMITS: &str = "its limits for the distance, the angle and the health do not count";

/// Reason for an ability that needs a free line to the player.
pub(crate) const UNSEEN: &str =
    "it also uses its abilities while something hides the player from it";

/// Reason for a bot that decides once in its life whether it uses its abilities.
const UNDECIDED: &str =
    "it decides anew at each try whether it uses its abilities, not once for its whole life";

/// How a player shoots who holds the button.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Stream {
    /// Damage of each shot.
    pub(crate) damage: f64,
    /// Time from one shot to the next.
    pub(crate) interval: f64,
}

/// Tells whether an ability follows the keys of the bot and not its view.
pub(crate) fn is_along(ability: &Settings) -> bool {
    ability.flag("MainVelocitySetToMovementKeys")
}

/// Tells whether a bot ever wants to use an ability without being hurt. The timer for its tries ignores a time of 0 or less.
pub(crate) fn is_used(ability: &Settings, bot: &Settings) -> bool {
    let places = ["AIUseInCombat", "AIUseOutOfCombat"];
    let mut needed = ["UseAbilityFrequency", "AbilityUseTimer"].into_iter();
    needed.all(|key| bot.signed(key) > 0.0) && places.iter().any(|key| ability.flag(key))
}

/// Tells whether an ability only works at some distances, at some angles or with some health.
pub(crate) fn is_limited(ability: &Settings) -> bool {
    let number = |key| ability.number(key).unwrap_or_default();
    let lowest = ["AIMinTargDist", "AIMinSelfHealth", "AIMinTargHealth"];
    let health = ["AIMaxSelfHealth", "AIMaxTargHealth"];
    number("AIMaxTargDist") < SCENARIO.profiles.farthest
        || number("AIMaxTargFOV") < KOVAAKS.common_ability.behind
        || lowest.iter().any(|key| number(key) > 0.0)
        || health
            .iter()
            .any(|key| number(key) < KOVAAKS.common_ability.unhurt)
}

/// Tells whether a bot only tries an ability while nothing is between it and the living player. That counts for each one that it
/// has in combat (docs/porting-followup.md, C-031). A bot that does not aim has no target by itself, so it is out of combat.
pub(crate) fn needs_sight(ability: &Settings, bot: &Settings) -> bool {
    ability.flag("AIUseInCombat") && !bot.flag("NoAiming")
}

/// Tells whether a bot tries an ability only once in its life, because the timer that lets it try again ignores a time of 0
/// (docs/porting-followup.md, C-031).
pub(crate) fn is_tried_once(ability: &Settings) -> bool {
    ability
        .number("AIReuseTimer")
        .is_some_and(|time| time <= 0.0)
}

/// Tells whether a bot can use an ability only at the start of its life, because it tries it once, or because its charges go away with the time
/// instead of coming back (docs/porting-followup.md, C-107).
pub(crate) fn is_used_once(ability: &Settings) -> bool {
    is_tried_once(ability) || ability.signed("ChargeTimer") < 0.0
}

/// Tells whether a bot decides only once whether it wants to use its abilities, because the timer for the next time ignores a
/// time of 0.
fn decides_once(bot: &Settings) -> bool {
    let draw = ["UseAbilityFreqMinTime", "UseAbilityFreqMaxTime"].map(|key| bot.signed(key));
    bot.signed("UseAbilityFrequency") < 1.0 && draw.iter().all(|time| *time <= 0.0)
}

/// Returns what is lost of the time at which a bot tries an ability.
pub(crate) fn lost_tries(ability: &Settings, bot: &Settings) -> impl Iterator<Item = &'static str> {
    let losses = [
        (is_limited(ability), NO_LIMITS),
        (needs_sight(ability, bot), UNSEEN),
        (decides_once(bot), UNDECIDED),
    ];
    let losses = losses.into_iter().filter(|(is_lost, _)| *is_lost);
    losses.map(|(_, caveat)| caveat)
}

/// Tells whether hits make a bot use an ability. Without any delay they do not, because the timer of the game ignores a
/// time of 0 (docs/porting-followup.md, C-046).
pub(crate) fn hurts(ability: &Settings) -> bool {
    let ignored = ability.number("AIDamageReactionIgnoreChance");
    let happens = ability.flag("AIDamageReaction") && ignored.unwrap_or_default() < 1.0;
    happens && reaction_delay(ability).max > 0.0
}

/// Returns the chance that a hit makes a bot use an ability. A delay of 0 or less never ends (0x141054270).
pub(crate) fn reacts(ability: &Settings) -> f64 {
    let each = 1.0 - ability.signed("AIDamageReactionIgnoreChance");
    each.clamp(0.0, 1.0) * share(reaction_delay(ability))
}

/// Returns the time from a hit to the use of an ability.
pub(crate) fn reaction_delay(ability: &Settings) -> Range {
    let delay = |key, usual| ability.number(key).unwrap_or(usual);
    let [least, most] = KOVAAKS.common_ability.usual_delay;
    Range::new(
        delay("AIDamageReactionMinDelay", least),
        delay("AIDamageReactionMaxDelay", most),
    )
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
/// how many dashes there are, whatever the tries are. If the only charge is back exactly at a try, the lengths of the
/// frames decide whether that is in time. If not, it takes one more block, so on average half of one.
pub(crate) fn pause(ability: &Settings, bot: &Settings) -> Range {
    let number = |key| ability.number(key).unwrap_or_default();
    let step = step(bot);
    let block = step * tries_after(number("AIReuseTimer"), step);
    let ready = block * tries_after(number("DelayAfterUse"), block);
    let charge = number("ChargeTimer");
    let charge = if number("MaxCharges") > 1.0 {
        charge
    } else {
        block * (charge / block - KOVAAKS.common_ability.rounding).ceil()
    };
    let shortest = ready.max(charge);
    let is_tied = number("MaxCharges") <= 1.0 && is_multiple(number("ChargeTimer"), block);
    let shortest = if is_tied && charge >= ready {
        shortest + block / 2.0
    } else {
        shortest
    };
    Range::new(shortest, shortest + 2.0 * wait(bot, step))
}

/// Tells whether a time is a multiple of a block, and not 0.
fn is_multiple(time: f64, block: f64) -> bool {
    let blocks = time / block;
    blocks > 0.5 && (blocks - blocks.round()).abs() < KOVAAKS.common_ability.rounding
}

/// Returns the time between two tries of a bot to use its abilities.
pub(crate) fn step(bot: &Settings) -> f64 {
    let step = bot.number("AbilityUseTimer").unwrap_or_default();
    step.max(KOVAAKS.common_ability.shortest_try)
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
/// tries. One at the end of the time comes too early. A time below 0 is over at once.
pub(crate) fn tries_after(time: f64, step: f64) -> f64 {
    (time.max(0.0) / step + KOVAAKS.common_ability.rounding).floor() + 1.0
}
