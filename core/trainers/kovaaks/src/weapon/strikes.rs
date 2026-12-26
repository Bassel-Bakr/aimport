//! Reads how much a bot hurts the player up close when it dies by itself.
//!
//! Some targets lose their health evenly, and get the charge of a melee ability just before they die. So each one
//! that nobody kills in time hits the player once, which takes points away (docs/porting-followup.md, C-098).

use crate::common::ability::{ROUNDING, hurts, step};
use crate::common::charges::Charges;
use support::settings::Settings;

/// Longest time in seconds from such a hit to the death, in which nobody shoots the bot any more.
const LAST: f64 = 0.1;

/// Returns the damage that a bot does with a melee ability at the end of a life of this length, if it does
/// none before that, whatever the player does.
pub(crate) fn at_the_end(ability: &Settings, bot: &Settings, life: f64) -> Option<f64> {
    let mut charges = Charges::new(ability);
    let step = step(bot);
    let tries = (1..=(life / step + ROUNDING) as u32).map(|number| f64::from(number) * step);
    let hits: Vec<_> = tries.filter(|time| charges.take(*time)).collect();
    let is_late = hits.first()? + LAST + ROUNDING >= life;
    let damage = ability.signed("HurtboxDamage") * hits.len() as f64;
    (is_steady(ability, bot) && is_late && damage > 0.0).then_some(damage)
}

/// Tells whether a bot always uses an ability as soon as it can. One that does not aim never looks for a target
/// by itself, and without one, only its own health and the ground can keep it from that. One that aims has limits
/// that depend on the player.
fn is_steady(ability: &Settings, bot: &Settings) -> bool {
    let health = ability.range("AIMinSelfHealth", "AIMaxSelfHealth");
    let places = ["AIUseOutOfCombat", "AIUseOnGround", "AIUseInAir"];
    bot.flag("NoAiming")
        && bot.signed("UseAbilityFrequency") >= 1.0
        && health.min <= 0.0
        && health.max >= 100.0
        && places.iter().all(|key| ability.flag(key))
        && !hurts(ability)
}
