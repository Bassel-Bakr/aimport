//! Reads the push up that a bot gives itself again and again from the movement abilities of its
//! character. An ability without a duration sets the speed up once, and the bot falls as after a
//! jump. It may also add to the level speed. The bot tries it like a dash (see [`super::dashes`]).

use crate::dash::read::NO_LIMITS;
use crate::dash::read::heading;
use crate::dash::read::hurts;
use crate::dash::read::is_along;
use crate::dash::read::is_limited;
use crate::dash::read::is_used;
use crate::dash::read::pause;
use crate::dash::read::step;
use crate::dash::read::wait;
use contracts::model::Sourced;
use contracts::model::profiles::Along;
use contracts::model::profiles::Boost;
use contracts::model::profiles::Bot;
use contracts::model::profiles::Heading;
use contracts::model::profiles::Range;
use support::settings::Settings;

/// Reason for the one push that is kept of several.
const ONLY_ONE: &str = "only the strongest of its pushes up is converted";

/// Reason for a bot with charges that it only has at the start.
const EXTRA: &str = "it has no extra pushes up at the start";

/// Reason for a bot that hits push up.
const REACTS: &str = "hits do not push it up";

/// Reason for a bot that keeps its speed up or down when it pushes itself up.
const REPLACES: &str = "a push in the air does not add to the speed up that it has";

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
        ..boost(ability, settings)
    };
    let adds = boost.in_air && !ability.flag("NegateGravityForDuration");
    let losses = [
        (found.count() > 1, ONLY_ONE),
        (adds, REPLACES),
        (has_extra_charges(ability, boost), EXTRA),
        (is_limited(ability), NO_LIMITS),
        (hurts(ability) && !bot.character.invincible, REACTS),
    ];
    let losses = losses.into_iter().filter(|(is_lost, _)| *is_lost);
    let sourced = Sourced::unsourced(boost).with(best);
    Some(losses.fold(sourced, |boost, (_, caveat)| boost.caveat(caveat)))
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

/// Reads the push of an ability straight up.
fn boost(ability: &Settings, bot: &Settings) -> Boost {
    let step = step(bot);
    Boost {
        speed: ability.signed("UpVelocity"),
        along: None,
        in_air: ability.flag("AIUseInAir"),
        health: 0.0,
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
