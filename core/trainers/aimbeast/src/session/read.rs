//! Reads what limits and ends a run, and what the player sees and may do in it.

use crate::session::write::{HOUR, NO_HOURS, WHOLE_SECONDS};
use contracts::scenario::Sourced;
use contracts::scenario::profiles::Range;
use support::settings::{Settings, parse_number};

/// Reads whether a run never ends by itself.
pub(crate) fn infinite_time(settings: &Settings) -> Sourced<bool> {
    let infinite = settings.flag("InfiniteTime?");
    let keys = ["InfiniteTime?", "TimeLimit"];
    settings.sourced(infinite, &keys[..1 + usize::from(infinite)])
}

/// Reads the time limit, of which only whole minutes and seconds count.
pub(crate) fn time_limit(settings: &Settings) -> Sourced<f64> {
    let mut limit = settings.sourced_number("TimeLimit");
    if limit.value.fract() != 0.0 {
        limit.value = limit.value.floor();
        limit = limit.caveat(WHOLE_SECONDS);
    }
    if limit.value >= HOUR {
        limit = limit.caveat(NO_HOURS);
    }
    limit
}

/// Returns the seconds of a time limit that count in a run. The game leaves out whole hours (`T_HUD` 4753).
pub(crate) fn clock(limit: f64) -> f64 {
    limit.trunc() % HOUR
}

/// Reads the kill limit, which only works if it is a whole number.
pub(crate) fn kill_limit(settings: &Settings) -> Sourced<Option<f64>> {
    if !settings.flag("KillLimit?") {
        return Sourced::default();
    }
    let kills = settings.get("KillLimit").and_then(parse_number);
    let kills = kills.unwrap_or_default();
    let works = kills > 0.0 && kills.fract() == 0.0;
    let keys = ["KillLimit?", "KillLimit"];
    let limit = settings.sourced(works.then_some(kills), &keys);
    if works {
        limit
    } else {
        limit.caveat("Aimbeast only ends a run at exactly this number, which no run reaches")
    }
}

/// Reads the number of misses that ends a run, which is cut to a whole
/// number. The first miss always counts.
pub(crate) fn miss_limit(settings: &Settings) -> Sourced<Option<f64>> {
    if !settings.flag("EndGameOnMiss?") {
        return Sourced::default();
    }
    let count = settings.number("EndGameOnMissCount");
    let count = count.unwrap_or_default().trunc().max(1.0);
    let keys = ["EndGameOnMiss?", "EndGameOnMissCount"];
    settings.sourced(Some(count), &keys)
}

/// Reads the limits of the horizontal field of view.
pub(crate) fn field_of_view(settings: &Settings) -> Sourced<Option<Range>> {
    let [switch, min, max] = ["FixedHFOVRange?", "HFOVRangeMin", "HFOVRangeMax"];
    if !settings.flag(switch) {
        return Sourced::default();
    }
    let limits = Some(settings.range(min, max));
    settings.sourced(limits, &[switch, min, max])
}

/// Reads whether the player has only one life.
pub(crate) fn player_lives(settings: &Settings) -> Sourced<Option<f64>> {
    let key = "OnPlayerDeath";
    let ends = settings.text(key).eq_ignore_ascii_case("END SESSION");
    settings.sourced(ends.then_some(1.0), &[key])
}
