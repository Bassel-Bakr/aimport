//! Decides how the hits of a new weapon slow down the bots.
//!
//! In the game, a hit leaves a bot a part of its whole speed for a time, whatever its speed was,
//! and then all of it comes back at once. In the neutral scenario, each hit may also multiply the speed by a
//! factor `H`, down to a least part `M`, and what is lost comes back evenly in the time `D`. With
//! the time `T` between two shots, the part `x = min(1, T / D)` of it is back at the next hit. If
//! all shots hit, the part of the speed after each one becomes:
//!
//! `max(M, H x / (1 - H (1 - x)))`
//!
//! The new weapon has this part for half of the time, because that loses as much of the way as a
//! speed that comes back evenly in all of it.

use crate::AIMBEAST;
use crate::common::weapons::first_weapon;
use crate::file::format::Value;
use crate::file::parts::{NamedValue, number};
use crate::reaction::hits::Hits;
use contracts::scenario::Scenario;
use contracts::scenario::profiles::{Bot, Slowdown, Weapon};

/// Reason for a bot that waits for a hit and that hits should slow down.
pub(crate) const NOT_SLOWED: &str =
    "hits do not slow it down in Aimbeast, because each one gives it its whole speed again";

/// Reason for a weapon whose targets get their speed back in another way.
const AT_ONCE: &str =
    "once a hit has slowed down a bot, its whole speed comes back at once and not evenly";

/// Reason for a weapon whose hits stop what they hit.
const STILL_JUMPS: &str =
    "a hit that stops a bot does not keep it from jumping or flying up and down";

/// Returns the records of a weapon for how it slows down the bots, and adds the reasons for what
/// is not the same. There are none if it slows down no bot that survives a hit.
pub(crate) fn records(
    weapon: &Weapon,
    scenario: &Scenario,
    reasons: &mut Vec<&'static str>,
) -> Vec<NamedValue> {
    let Some([part, time]) = part_and_time(weapon) else {
        return Vec::new();
    };
    let is_shown = is_shown(weapon, scenario);
    let is_gradual = matches!(weapon.slowdown, Some(Slowdown::Gradual { .. }));
    let jumps = survivors(weapon, scenario).any(Bot::moves_up);
    reasons.extend((is_shown && is_gradual).then_some(AT_ONCE));
    reasons.extend((jumps && weapon.stun.is_some()).then_some(STILL_JUMPS));
    if !is_shown {
        return Vec::new();
    }
    vec![
        ("SlowEnemyOnHit?", Value::Bool(true)),
        ("SlowEnemyOnHitAmount", number(part)),
        ("SlowEnemyOnHitDuration", number(time)),
    ]
}

/// Tells whether hits of the new weapon slow down the bots. It does that to all of them or to
/// none, also to those that a single hit kills.
pub(crate) fn is_used(scenario: &Scenario) -> bool {
    first_weapon(scenario).is_some_and(|it| part_and_time(it).is_some() && is_shown(it, scenario))
}

/// Tells whether a bot that survives a hit moves in a way that a slow-down changes.
fn is_shown(weapon: &Weapon, scenario: &Scenario) -> bool {
    survivors(weapon, scenario).any(Bot::moves_level)
}

/// Returns the targets that a single hit does not kill.
fn survivors<'a>(weapon: &'a Weapon, scenario: &'a Scenario) -> impl Iterator<Item = &'a Bot> {
    let hits = Hits::new(weapon, scenario);
    let bots = scenario.bots.value.kinds.iter();
    let bots = bots.filter_map(|kind| Some(&kind.profile.as_ref()?.value));
    bots.filter(move |bot| hits.is_survivor(bot))
}

/// Returns the reason for a bot that waits for a hit, if hits of the new weapon should also slow
/// it down.
pub(crate) fn loss(bot: &Bot, scenario: &Scenario) -> Option<&'static str> {
    let weapon = first_weapon(scenario)?;
    part_and_time(weapon)?;
    let is_lost = bot.waits && bot.moves_level() && Hits::new(weapon, scenario).is_survivor(bot);
    is_lost.then_some(NOT_SLOWED)
}

/// Returns the part of its speed that a hit leaves a bot, and for how long. A weapon that also
/// stops its targets only does that.
fn part_and_time(weapon: &Weapon) -> Option<[f64; 2]> {
    if let Some(time) = weapon.stun {
        return Some([0.0, time]);
    }
    Some(match weapon.slowdown? {
        Slowdown::Steady { part, time } => [part, time],
        Slowdown::Gradual {
            factor,
            least,
            time,
        } => {
            let returned = (weapon
                .shot_interval
                .max(AIMBEAST.common_weapons.shortest_interval)
                / time)
                .min(1.0);
            let part = factor * returned / (1.0 - factor * (1.0 - returned));
            [part.max(least), time / 2.0]
        }
    })
}
