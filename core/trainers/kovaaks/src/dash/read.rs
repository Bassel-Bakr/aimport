//! Reads the dash that a bot makes again and again from the movement abilities of its character.
//!
//! A bot tries all its abilities in even steps, but only while it wants to. It draws that anew after
//! a random time. Each try blocks the ability for a time of its own, even if it was not ready. To be
//! ready, it needs a charge, and some time must be over since its last use. Each use takes a charge,
//! which comes back later. All these times start in the moment of a try, so another try at their end
//! comes too early. A bot that never tries a dash may still make it when a hit hurts it.

use crate::flight::drifts::is_drift;
use crate::read::profiles::ROUNDING;
use crate::read::profiles::SHORTEST_TRY;
use crate::read::profiles::tries_after;
use contracts::model::Sourced;
use contracts::model::profiles::Bot;
use contracts::model::profiles::Dash;
use contracts::model::profiles::FARTHEST;
use contracts::model::profiles::Heading;
use contracts::model::profiles::Range;
use support::settings::Settings;

/// Reason for the one dash that is kept of several.
const ONLY_ONE: &str = "only this one of its dashes is converted, which moves it the farthest";

/// Largest angle in degrees between the view of a bot and its target.
const BEHIND: f64 = 180.0;

/// Health of a character that nothing has hurt, in percent.
const UNHURT: f64 = 100.0;

/// Reason for the limits of an ability.
pub(crate) const NO_LIMITS: &str =
    "its limits for the distance, the angle and the health do not count";

/// Reason for a bot that dashes some time after a hit.
const DELAYED: &str = "it dashes right at a hit, not after a short delay";

/// Reason for a bot that can only dash again after some time.
const AGAIN: &str = "it can dash again at each hit, not only after a pause";

/// Reason for a bot that needs some damage before it dashes.
const THRESHOLD: &str = "every hit makes it dash, whatever its damage";

/// Delay in seconds that nobody notices.
const FRAME: f64 = 0.02;

/// Returns the length of the dash of an ability.
fn way(ability: &Settings) -> f64 {
    ability.signed("MainVelocity").abs() * ability.number("AbilityDuration").unwrap_or_default()
}

/// Tells whether an ability follows the keys of the bot and not its view.
pub(crate) fn is_along(ability: &Settings) -> bool {
    ability.flag("MainVelocitySetToMovementKeys")
}

/// Tells whether a bot uses an ability without being hurt, and whether that moves it for some time.
/// One against its keys is left out, because no known file has it.
fn is_dash(ability: &Settings, bot: &Settings) -> bool {
    let moves = way(ability) > 0.0 && (!is_along(ability) || ability.signed("MainVelocity") > 0.0);
    let works = ["AIUseOnGround", "AIUseInAir"]
        .iter()
        .any(|key| ability.flag(key));
    moves && works && is_used(ability, bot)
}

/// Tells whether a bot only uses an ability when a hit hurts it, and whether that moves it for some
/// time. Hits use it whatever its limits are, and also where it has no use on the ground or in the air
/// (docs/porting-followup.md, C-046).
fn is_hit_dash(ability: &Settings, bot: &Settings) -> bool {
    let moves = way(ability) > 0.0 && (!is_along(ability) || ability.signed("MainVelocity") > 0.0);
    moves && hurts(ability) && !is_used(ability, bot)
}

/// Tells whether an ability is a dash that a bot with these settings makes, by itself or at hits.
pub(crate) fn is_any_dash(ability: &Settings, bot: &Settings) -> bool {
    is_dash(ability, bot) || is_hit_dash(ability, bot)
}

/// Tells whether a bot can ever use an ability: hits make it, or it is in a state where it can.
pub(crate) fn can_work(ability: &Settings, bot: &Bot) -> bool {
    let works = |(key, is_there): (&str, bool)| is_there && ability.flag(key);
    hurts(ability) || states(bot).into_iter().any(works)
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

/// Tells whether a bot needs the directions of its movement profiles for one of these abilities, even
/// if it has no speed of its own.
pub(crate) fn needs_keys(abilities: &[Sourced<Settings>], bot: &Settings) -> bool {
    let mut abilities = abilities.iter().map(|ability| &ability.value);
    abilities
        .any(|ability| is_along(ability) && (is_any_dash(ability, bot) || is_drift(ability, bot)))
}

/// Returns when an ability works, and whether the bot is ever in that state.
fn states(bot: &Bot) -> [(&'static str, bool); 2] {
    let floats = bot.character.movement.floats();
    [
        ("AIUseOnGround", !floats),
        ("AIUseInAir", floats || bot.moves_up()),
    ]
}

/// Reads the dash of a bot with these settings. Of several, it is the one that moves the bot the
/// farthest over time. If some lead ahead and others back, there is none, because only the distance
/// to the player decides between them. Without any, it may dash when it is hit.
pub(crate) fn read(
    abilities: Vec<Sourced<Settings>>,
    settings: &Settings,
    bot: &Bot,
) -> Option<Sourced<Dash>> {
    let states = states(bot);
    let (timed, others): (Vec<_>, Vec<_>) = abilities.into_iter().partition(|ability| {
        let works = |(key, is_there): &(&str, bool)| *is_there && ability.value.flag(key);
        is_dash(&ability.value, settings) && states.iter().any(works)
    });
    if timed.is_empty() {
        return read_hit(others, settings, bot);
    }
    let dashes = timed.into_iter().map(|ability| {
        let dash = dash(&ability.value, settings, bot.has_direction());
        (ability, dash)
    });
    let dashes: Vec<_> = dashes.collect();
    let leads = |heading| dashes.iter().any(|(_, dash)| dash.heading == heading);
    if leads(Heading::Ahead) && leads(Heading::Back) {
        return None;
    }
    let pace = |dash: &Dash| dash.way / dash.pause.mean();
    let best = choose(dashes, pace)?;
    Some(caveats(best, bot))
}

/// Reads the dash of a bot with these settings that only hits make. Of several, it is the longest
/// one. Hits count even if they do not hurt the bot.
fn read_hit(
    abilities: Vec<Sourced<Settings>>,
    settings: &Settings,
    bot: &Bot,
) -> Option<Sourced<Dash>> {
    let abilities = abilities.into_iter();
    let found = abilities.filter(|ability| is_hit_dash(&ability.value, settings));
    let dashes = found.map(|ability| {
        let ignored = ability.value.number("AIDamageReactionIgnoreChance");
        let dash = Dash {
            pause: Range::default(),
            waits: false,
            hits: Some(1.0 - ignored.unwrap_or_default()),
            ..dash(&ability.value, settings, bot.has_direction())
        };
        (ability, dash)
    });
    let best = choose(dashes.collect(), |dash: &Dash| dash.way)?;
    Some(caveats(best, bot))
}

/// Returns the dash that is the best by a measure, with its ability, and whether it was the only one.
fn choose(
    dashes: Vec<(Sourced<Settings>, Dash)>,
    measure: impl Fn(&Dash) -> f64,
) -> Option<(Sourced<Settings>, Dash, bool)> {
    let is_only = dashes.len() == 1;
    let (ability, dash) = dashes.into_iter().reduce(|one, other| {
        if measure(&other.1) > measure(&one.1) {
            other
        } else {
            one
        }
    })?;
    Some((ability, dash, is_only))
}

/// Returns a dash with the reasons for what the model cannot have of it.
fn caveats((ability, dash, is_only): (Sourced<Settings>, Dash, bool), bot: &Bot) -> Sourced<Dash> {
    let losses = losses(&ability.value, bot, dash);
    let losses = losses.into_iter().chain([(!is_only, ONLY_ONE)]);
    let losses = losses.filter_map(|(is_lost, caveat)| is_lost.then_some(caveat));
    losses.fold(ability.map(|_| dash), Sourced::caveat)
}

/// Reads a dash of a bot that moves along its keys or does not.
fn dash(ability: &Settings, bot: &Settings, has_keys: bool) -> Dash {
    Dash {
        heading: heading(ability, has_keys),
        way: way(ability),
        time: ability.number("AbilityDuration").unwrap_or_default(),
        pause: pause(ability, bot),
        waits: ability.signed("ChargesOnSpawn") < 1.0,
        hits: None,
    }
}

/// Says what the model cannot have of a dash, and whether that applies to the bot.
fn losses(ability: &Settings, bot: &Bot, dash: Dash) -> Vec<(bool, &'static str)> {
    let mut losses = Vec::from(motion_losses(ability, bot, dash));
    match dash.hits {
        Some(_) => losses.extend(reaction_losses(ability, dash)),
        None => losses.extend(try_losses(ability, bot)),
    }
    losses
}

/// Says what the model cannot have of the movement of a dash.
fn motion_losses(ability: &Settings, bot: &Bot, dash: Dash) -> [(bool, &'static str); 3] {
    let rest = ability.number("EndVelocityFactor").unwrap_or_default() * dash.way / dash.time;
    let climbs = ability.flag("MainVelocityCanGoVertical") || ability.signed("UpVelocity") != 0.0;
    let turns = dash.heading == Heading::Moving && !ability.flag("LockDirectionForDuration");
    [
        (
            rest > bot.character.movement.speed,
            "the speed that is left after a dash is lost",
        ),
        (climbs, "its dashes stay level"),
        (turns, "a new direction does not turn a dash"),
    ]
}

/// Says what the model cannot have of the tries of a bot to dash.
fn try_losses(ability: &Settings, bot: &Bot) -> [(bool, &'static str); 5] {
    let [ground, air] = states(bot).map(|(key, is_there)| is_there && !ability.flag(key));
    [
        (ground, "it also dashes on the ground"),
        (air, "it also dashes in the air"),
        (
            ability.number("ChargesOnSpawn").unwrap_or_default() > 1.0,
            "it has no extra dashes at the start",
        ),
        (is_limited(ability), NO_LIMITS),
        (
            hurts(ability) && !bot.character.invincible,
            "hits do not make it dash",
        ),
    ]
}

/// Says what the model cannot have of a dash that hits make: its delay, the time until it is ready
/// again, and the damage that it needs.
fn reaction_losses(ability: &Settings, dash: Dash) -> [(bool, &'static str); 3] {
    let number = |key| ability.number(key).unwrap_or_default();
    let keys = ["ChargeTimer", "DelayAfterUse", "AIDamageReactionCooldown"];
    let ready = keys.map(number).into_iter().fold(0.0, f64::max);
    [
        (number("AIDamageReactionMaxDelay") > FRAME, DELAYED),
        (ready > dash.time + FRAME, AGAIN),
        (number("AIDamageReactionThreshold") > 0.0, THRESHOLD),
    ]
}
