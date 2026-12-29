//! Reads the melee abilities of helpers, which push others again and again (docs/porting-followup.md, C-010).

use crate::KOVAAKS;
use crate::common::ability::{is_used_once, tries_after};
use crate::file::kinds::MELEE;
use crate::file::names::{split_extension, split_names};
use crate::file::profiles::Profiles;
use contracts::scenario::profiles::{Lift, Push, Range};
use support::settings::Settings;

/// Reads the melee abilities of a bot with this character that push others.
pub(crate) fn pushes(profiles: &Profiles, bot: &Settings, body: &Settings) -> Vec<Push> {
    let abilities = split_names(body.text("AbilityProfileNames")).into_iter();
    let abilities = abilities.map(|name| split_extension(name, &["abilmelee"]));
    let melee = abilities.filter(|(_, extension)| !extension.is_empty());
    let melee = melee.map(|(name, _)| MELEE.read(profiles.section(&MELEE, name)));
    let lasting =
        melee.filter(|ability| bot.signed("AbilityUseTimer") > 0.0 && !is_used_once(ability));
    lasting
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

/// Returns how the first of some pushes that goes up throws the player. Again and again, these give at least the speed that they add in a second.
pub(crate) fn lift(pushes: &[Push]) -> Option<Lift> {
    let push = pushes.iter().find(|push| push.up > 0.0)?;
    Some(Lift {
        speed: push.up,
        reach: push.reach,
    })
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
