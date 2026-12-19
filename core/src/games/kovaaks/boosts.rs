//! Reads the push up that a bot gives itself again and again from the movement abilities of its
//! character. An ability without a duration sets the speed up once, and the bot falls as after a
//! jump. The bot tries it like a dash (see [`super::dashes`]).

use super::dashes::{NO_LIMITS, hurts, is_limited, is_used, pause, step, wait};
use crate::model::Sourced;
use crate::model::profiles::{Boost, Bot, Range};
use crate::settings::Settings;

/// Reason for the one push that is kept of several.
const ONLY_ONE: &str = "only the strongest of its pushes up is converted";

/// Reason for a bot with charges that it only has at the start.
const EXTRA: &str = "it has no extra pushes up at the start";

/// Reason for a bot that hits push up.
const REACTS: &str = "hits do not push it up";

/// Tells whether an ability pushes a bot with these settings straight up, and only off the ground.
fn is_boost(ability: &Settings, bot: &Settings) -> bool {
    let number = |key| ability.signed(key);
    number("AbilityDuration") == 0.0
        && number("MainVelocity") == 0.0
        && number("UpVelocity") > 0.0
        && ability.flag("AIUseOnGround")
        && !ability.flag("AIUseInAir")
        && is_used(ability, bot)
}

/// Reads the push up of a bot with these settings, if it is ever on the ground.
pub(super) fn read(
    abilities: &[Sourced<Settings>],
    settings: &Settings,
    bot: &Bot,
) -> Option<Sourced<Boost>> {
    if bot.character.movement.floats() {
        return None;
    }
    let found = abilities.iter().filter(|it| is_boost(&it.value, settings));
    let speed = |it: &Sourced<Settings>| it.value.signed("UpVelocity");
    let best = found
        .clone()
        .max_by(|one, other| speed(one).total_cmp(&speed(other)))?;
    let ability = &best.value;
    let boost = boost(ability, settings);
    let losses = [
        (found.count() > 1, ONLY_ONE),
        (has_extra_charges(ability, boost), EXTRA),
        (is_limited(ability), NO_LIMITS),
        (hurts(ability) && !bot.character.invincible, REACTS),
    ];
    let losses = losses.into_iter().filter(|(is_lost, _)| *is_lost);
    let sourced = Sourced::unsourced(boost).with(best);
    Some(losses.fold(sourced, |boost, (_, caveat)| boost.caveat(caveat)))
}

/// Reads the push of an ability.
fn boost(ability: &Settings, bot: &Settings) -> Boost {
    let step = step(bot);
    Boost {
        speed: ability.signed("UpVelocity"),
        pause: pause(ability, bot),
        delay: Range::new(0.0, step + 2.0 * wait(bot, step)),
        waits: ability.signed("ChargesOnSpawn") < 1.0,
    }
}

/// Tells whether a bot starts with charges that let it push itself up earlier than later on.
fn has_extra_charges(ability: &Settings, boost: Boost) -> bool {
    let number = |key| ability.number(key).unwrap_or_default();
    let charges = number("ChargesOnSpawn").min(number("MaxCharges"));
    charges > 1.0 && number("ChargeTimer") >= boost.pause.min
}
