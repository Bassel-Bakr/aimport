//! Limits how often a bot uses its jetpack to what its fuel allows (docs/porting-followup.md, C-096).

use contracts::scenario::Sourced;
use contracts::scenario::profiles::{Held, Jumps, Pattern};
use support::settings::Settings;

/// Part of a run in which the first fuel has to last so that it hardly ever runs out.
const MOST: f64 = 0.5;

/// Reason for a bot whose jetpack would run out of fuel.
const LESS_OFTEN: &str = "its jetpack is on less often instead of running out of fuel";

/// Lets a bot that nothing kills hold its jump key only as often as the fuel of its jetpack lasts in a run with this
/// time, and says so if that changes something. Each second with the jetpack takes a second of fuel, and each one
/// without gives some back. Without an endless life, a bot would mostly die before its first fuel ends.
pub(crate) fn limit(
    patterns: &mut [Sourced<Pattern>],
    body: &Settings,
    run: f64,
) -> Option<&'static str> {
    let number = |key| body.number(key).unwrap_or_default();
    let [fuel, refill] = ["JetpackFullFuelTime", "JetpackFuelIncPerSec"].map(number);
    let refills = refill > 0.0 && body.flag("JetpackFuelRegensInAir");
    if !(body.flag("HasJetpack") && refills) {
        return None;
    }
    let share = refill / (1.0 + refill);
    let runs_dry = |chance: f64| fuel < MOST * run * (chance - (1.0 - chance) * refill);
    let jumps = patterns.iter_mut().filter_map(|it| it.value.jumps.as_mut());
    let chances = jumps.filter_map(|Jumps { held, .. }| match held {
        Held::ByChance(chance) => Some(chance),
        Held::InTurns { .. } => None,
    });
    let mut is_limited = false;
    for chance in chances.filter(|chance| runs_dry(**chance)) {
        *chance = share;
        is_limited = true;
    }
    is_limited.then_some(LESS_OFTEN)
}
