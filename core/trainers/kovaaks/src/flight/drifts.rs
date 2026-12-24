//! Reads what a floating bot does that pushes itself once when it is hit (docs/porting-followup.md,
//! C-061). Nothing slows it down, so it drifts away evenly. The push takes some of its health, and so
//! does the next one, as soon as the ability is ready again. That one kills it.

use crate::dash::read::heading;
use crate::dash::read::hurts;
use crate::dash::read::is_along;
use crate::dash::read::is_used;
use contracts::model::Sourced;
use contracts::model::profiles::Bot;
use contracts::model::profiles::Dash;
use contracts::model::profiles::Range;
use support::settings::Settings;

/// Health of a character that nothing has hurt, in percent.
const UNHURT: f64 = 100.0;

/// Reason for a bot that also drifts up or down.
const LEVEL: &str = "it drifts away level when it is hit, not also up or down";

/// Reason for a bot that dies by itself at the end of its drift.
const STAYS: &str = "it stops after its drift instead of dying by itself, if nobody has killed it";

/// Reason for the health that a push takes.
const HEALTH: &str = "the health that its push takes is gone from the start";

/// Tells whether an ability is a push without a duration along the keys that hits make a bot with
/// these settings use, and that also takes health. Without a hit, the bot has too much health for it.
pub(crate) fn is_drift(ability: &Settings, bot: &Settings) -> bool {
    ability.signed("AbilityDuration") == 0.0
        && ability.signed("MainVelocity") > 0.0
        && ability.signed("HealthRestore") < 0.0
        && ability.signed("AIMaxSelfHealth") < UNHURT
        && ability.signed("ChargeTimer") > 0.0
        && is_along(ability)
        && hurts(ability)
        && is_used(ability, bot)
}

/// Reads the drift of a bot with these settings as a dash that hits make, if the bot floats and stands
/// still, and takes the health of one push from it.
pub(crate) fn read(
    abilities: &[Sourced<Settings>],
    settings: &Settings,
    bot: &mut Bot,
) -> Option<Sourced<Dash>> {
    let mut drifts = abilities.iter().filter(|it| is_drift(&it.value, settings));
    let ability = drifts.next().filter(|_| can_drift(bot))?;
    let left = bot.character.health + ability.value.signed("HealthRestore");
    if left <= 0.0 {
        return None;
    }
    bot.character.health = left;
    let time = ability.value.signed("ChargeTimer");
    let dash = Dash {
        heading: heading(&ability.value, bot.has_direction()),
        way: ability.value.signed("MainVelocity") * time,
        time,
        pause: Range::default(),
        waits: false,
        hits: Some(1.0 - ability.value.signed("AIDamageReactionIgnoreChance")),
    };
    let climbs = ability.value.signed("UpVelocity") != 0.0;
    let losses = [(climbs, LEVEL), (true, STAYS), (true, HEALTH)].into_iter();
    let losses = losses.filter_map(|(is_lost, caveat)| is_lost.then_some(caveat));
    Some(losses.fold(Sourced::unsourced(dash).with(ability), Sourced::caveat))
}

/// Tells whether a bot goes on for good after a push, and can die.
fn can_drift(bot: &Bot) -> bool {
    let movement = &bot.character.movement;
    let is_free = movement.gravity == 0.0 && movement.air_friction == 0.0;
    is_free && movement.speed == 0.0 && !bot.character.invincible
}
