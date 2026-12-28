//! Reads the push up that a bot gives itself again and again from the movement abilities of its
//! character. An ability without a duration sets the speed up once, and the bot falls as after a
//! jump. It may also add to the level speed. The bot tries it like a dash (see [`crate::common::ability`]).

#[cfg(test)]
mod tests;

use crate::common::ability::{
    heading, hurts, is_along, is_tried_once, is_used, lost_tries, pause, step, tries_after, wait,
};
use contracts::scenario::Sourced;
use contracts::scenario::profiles::{Along, Boost, Bot, Heading, Movement, Range};
use physics::falls::Fall;
use support::settings::Settings;

/// Reason for the one push that is kept of several.
const ONLY_ONE: &str = "only the strongest of its pushes up is converted";

/// Reason for a bot with charges that it only has at the start.
const EXTRA: &str = "it has no extra pushes up at the start";

/// Reason for a bot that hits push up.
const REACTS: &str = "hits do not push it up";

/// Tells whether an ability pushes a bot with these settings up off the ground. One that also leads
/// along has to follow its keys and work in the air, because no known file has another one.
fn is_boost(ability: &Settings, bot: &Settings) -> bool {
    let number = |key| ability.signed(key);
    let leads = leads_along(ability) && is_along(ability) && ability.flag("AIUseInAir");
    number("AbilityDuration") == 0.0
        && (number("MainVelocity") == 0.0 || leads)
        && number("UpVelocity") > 0.0
        && ability.flag("AIUseOnGround")
        && is_used(ability, bot)
        && !is_tried_once(ability)
}

/// Tells whether an ability adds to the level speed.
fn leads_along(ability: &Settings) -> bool {
    ability.signed("MainVelocity") > 0.0
}

/// Tells whether a bot needs the directions of its movement profiles for one of these abilities, even
/// if it has no speed of its own.
pub(crate) fn needs_keys(abilities: &[Sourced<Settings>], bot: &Settings) -> bool {
    let mut abilities = abilities.iter().map(|ability| &ability.value);
    abilities.any(|ability| leads_along(ability) && is_boost(ability, bot))
}

/// Reads the push up of a bot with these settings, if it is ever on the ground. The bot may always
/// move to the same side.
pub(crate) fn read(
    abilities: &[Sourced<Settings>],
    settings: &Settings,
    bot: &Bot,
    side: Option<Heading>,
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
    let boost = Boost {
        along: leads_along(ability).then(|| along(ability, bot, side)),
        health: if bot.character.invincible {
            0.0
        } else {
            ability.signed("HealthRestore")
        },
        ..boost(ability, settings, &bot.character.movement)
    };
    let losses = [
        (found.count() > 1, ONLY_ONE),
        (has_extra_charges(ability, boost), EXTRA),
        (hurts(ability) && !bot.character.invincible, REACTS),
    ];
    let losses = losses.into_iter().filter(|(is_lost, _)| *is_lost);
    let sourced = Sourced::unsourced(boost).with(best);
    let losses = losses.map(|(_, caveat)| caveat);
    let losses = losses.chain(lost_tries(ability, settings));
    Some(losses.fold(sourced, Sourced::caveat))
}

/// Reads where a push leads besides up.
fn along(ability: &Settings, bot: &Bot, side: Option<Heading>) -> Along {
    let heading = heading(ability, bot.has_direction());
    Along {
        heading: side
            .filter(|_| heading == Heading::Moving)
            .unwrap_or(heading),
        speed: ability.signed("MainVelocity"),
    }
}

/// Reads the push of an ability straight up for a bot with these settings that moves like this.
fn boost(ability: &Settings, bot: &Settings, movement: &Movement) -> Boost {
    let step = step(bot);
    let beat = beat(ability, bot, movement).filter(|_| !leads_along(ability));
    let delay = Range::new(0.0, step + 2.0 * wait(bot, step));
    Boost {
        speed: ability.signed("UpVelocity"),
        adds: ability.flag("AIUseInAir") && !ability.flag("NegateGravityForDuration"),
        along: None,
        in_air: ability.flag("AIUseInAir"),
        health: 0.0,
        pause: beat.map_or_else(|| pause(ability, bot), |_| Range::new(step, step)),
        delay: beat.map_or(delay, |_| Range::default()),
        waits: beat.is_some() || ability.signed("ChargesOnSpawn") < 1.0,
        beat,
    }
}

/// Returns the chance of each try, if the ability is ready again at each one that finds the bot where it may use it, and the bot draws anew
/// before each whether it wants to. Then it is a push at a beat (docs/game-logic.md). A push that needs the ground has the whole flight
/// to get ready.
fn beat(ability: &Settings, bot: &Settings, movement: &Movement) -> Option<f64> {
    let step = step(bot);
    let time = |key| ability.number(key).unwrap_or_default();
    let reuse = time("AIReuseTimer");
    let fall = Fall::new(movement, 0.0, ability.signed("UpVelocity"));
    let flight = fall.filter(|_| !ability.flag("AIUseInAir") && movement.jetpack.is_none());
    let flight = flight.map_or(1.0, |fall| tries_after(fall.time(), step).max(1.0));
    let blocks = ["DelayAfterUse", "ChargeTimer"].into_iter();
    let is_ready = blocks
        .map(time)
        .all(|time| tries_after(time, step) <= flight)
        && reuse > 0.0
        && tries_after(reuse, step) <= 1.0;
    let chance = bot.signed("UseAbilityFrequency").min(1.0);
    let draw = bot.range("UseAbilityFreqMinTime", "UseAbilityFreqMaxTime");
    let is_drawn = chance == 1.0 || draw.max <= step;
    (is_ready && is_drawn).then_some(chance)
}

/// Tells whether a bot starts with charges that let it push itself up earlier than later on.
fn has_extra_charges(ability: &Settings, boost: Boost) -> bool {
    let number = |key| ability.number(key).unwrap_or_default();
    let charges = number("ChargesOnSpawn").min(number("MaxCharges"));
    charges > 1.0 && number("ChargeTimer") >= boost.pause.min
}
