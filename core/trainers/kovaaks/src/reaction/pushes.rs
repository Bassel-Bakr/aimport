//! Reads the melee abilities of helpers, which push others again and again (docs/porting-followup.md, C-010).

use crate::KOVAAKS;
use crate::common::ability::{is_used_once, tries_after};
use crate::file::kinds::MELEE;
use crate::file::names::{split_extension, split_names};
use crate::file::profiles::Profiles;
use contracts::scenario::profiles::{Push, Range, Shove};
use support::settings::Settings;

/// Returns the melee abilities that a bot with this character uses again and again.
fn melee<'a>(
    profiles: &'a Profiles,
    bot: &'a Settings,
    body: &'a Settings,
) -> impl Iterator<Item = Settings<'a>> {
    let melee = abilities(profiles, body);
    melee.filter(|ability| bot.signed("AbilityUseTimer") > 0.0 && !is_used_once(ability))
}

/// Returns the melee abilities of a character.
fn abilities<'a>(profiles: &'a Profiles, body: &'a Settings) -> impl Iterator<Item = Settings<'a>> {
    let names = split_names(body.text("AbilityProfileNames")).into_iter();
    let names = names.map(|name| split_extension(name, &["abilmelee"]));
    let names = names.filter(|(_, extension)| !extension.is_empty());
    names.map(|(name, _)| MELEE.read(profiles.section(&MELEE, name)))
}

/// Reads the melee abilities of a bot with this character that push others.
pub(crate) fn pushes(profiles: &Profiles, bot: &Settings, body: &Settings) -> Vec<Push> {
    let melee = melee(profiles, bot, body);
    melee
        .filter_map(|ability| push(&ability, bot, body))
        .collect()
}

/// Reads the pushes of a melee ability, if it has any. They reach all that touches a ball
/// right in front of the eyes of the bot (docs/porting-followup.md, C-010).
pub(crate) fn push(ability: &Settings, bot: &Settings, body: &Settings) -> Option<Push> {
    let number = |settings: &Settings, key| settings.number(key).unwrap_or_default();
    let upward = ability.range("FlatKnockbackVerticalMin", "FlatKnockbackVertical");
    let sideways = ability.range("FlatKnockbackHorizontalMin", "FlatKnockbackHorizontal");
    let interval = push_interval(ability, bot);
    let ball = number(ability, "HurtboxRadius");
    let push = Push {
        up: upward.mean() / interval,
        aside: Range::new(sideways.min / interval, sideways.max / interval),
        reach: number(body, "MainBBRadius") + 2.0 * ball,
        ball,
    };
    (push.up != 0.0 || push.aside != Range::default()).then_some(push)
}

/// Reads how a bot with this character pushes the player with its first melee ability that does.
pub(crate) fn shove(profiles: &Profiles, bot: &Settings, body: &Settings) -> Option<Shove> {
    melee(profiles, bot, body).find_map(|ability| {
        let push = push(&ability, bot, body)?;
        Some(Shove {
            up: ability.range("FlatKnockbackVerticalMin", "FlatKnockbackVertical"),
            aside: ability.range("FlatKnockbackHorizontalMin", "FlatKnockbackHorizontal"),
            pause: push_interval(&ability, bot),
            reach: push.reach,
        })
    })
}

/// Reads how much damage a bot with this character does to a player who touches it, with all melee abilities that it uses, and the radius of the largest ball in which one of these does that.
pub(crate) fn bite(profiles: &Profiles, bot: &Settings, body: &Settings) -> [f64; 2] {
    if bot.signed("AbilityUseTimer") <= 0.0 {
        return [0.0; 2];
    }
    jaws(profiles, body)
}

/// Reads how much damage all melee abilities of a character do together, and the radius of the largest ball in which one of these does that.
pub(crate) fn jaws(profiles: &Profiles, body: &Settings) -> [f64; 2] {
    let bites = abilities(profiles, body).map(|ability| {
        let radius = ability.number("HurtboxRadius").unwrap_or_default();
        [ability.signed("HurtboxDamage"), radius]
    });
    let [damage, radius] = bites
        .filter(|[damage, _]| *damage != 0.0)
        .fold([0.0_f64; 2], |sum, bite| {
            [sum[0] + bite[0], sum[1].max(bite[1])]
        });
    [damage.max(0.0), radius]
}

/// Returns the time between two uses of an ability. A bot uses it at its first try after
/// the other timers have ended.
fn push_interval(ability: &Settings, bot: &Settings) -> f64 {
    let number = |key| ability.number(key).unwrap_or_default();
    let step = bot.number("AbilityUseTimer").unwrap_or_default();
    let step = step.max(KOVAAKS.common_ability.shortest_try);
    let timers = ["AIReuseTimer", "DelayAfterUse", "AbilityDuration"].map(number);
    let blocked = timers.into_iter().fold(0.0, f64::max);
    let charge = (number("ChargeTimer") / step - KOVAAKS.common_ability.rounding).ceil();
    step * tries_after(blocked, step).max(charge)
}
