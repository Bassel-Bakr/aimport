//! Chooses the factor that makes the points of a scenario whole numbers, as the game stores them.

use crate::AIMBEAST;
use crate::common::weapons::{first_weapon, merged_bullets};
use crate::score::notes;
use crate::score::penalties::blasts;
use crate::score::systems::System;
use crate::score::write::{GAINS, for_all_bullets, hit_points};
use contracts::report::{NO_POINTS, Report, SCORE};
use contracts::scenario::{Multipliers, Scenario, Sourced};

/// Reason for points with a fraction.
pub(crate) const WHOLE_POINTS: &str =
    "Aimbeast rounds the points for each hit, kill and miss to whole numbers";

/// Returns the factor of all points for this scoring system, and whether it makes all points whole. A system for the distance decides the factor. Otherwise
/// it is the one closest to 1 that makes the points of events and of each check of the system whole. If the game multiplies the score at the end, it cuts
/// off what is not whole then, so the points stay as large as a power of ten makes them (docs/porting-followup.md, C-116).
pub(crate) fn chosen_factor(
    all: &[Sourced<f64>],
    system: System,
    multipliers: &Multipliers,
) -> (f64, bool) {
    let mut values = Vec::from_iter(all.iter().map(|points| points.value));
    if let Some(factor) = system.factor() {
        let is_whole = values.iter().all(|value| is_whole(value * factor));
        return (factor, is_whole);
    }
    values.extend(system.checks());
    let found = whole_power(&values).map(|power| {
        if is_multiplied(multipliers) {
            power
        } else {
            closest_factor(&values, power)
        }
    });
    let most = AIMBEAST.score_factor.most;
    found
        .filter(|factor| *factor <= most)
        .map_or((most, false), |factor| (factor, true))
}

/// Tells whether the score is multiplied by anything at the end of a run.
fn is_multiplied(multipliers: &Multipliers) -> bool {
    let Multipliers {
        accuracy,
        damage_efficiency,
        kill_efficiency,
        critical_rate,
        damage_done,
        kills_per_death,
        time_left,
    } = multipliers;
    [
        accuracy,
        damage_efficiency,
        kill_efficiency,
        critical_rate,
        damage_done,
        kills_per_death,
        time_left,
    ]
    .iter()
    .any(|power| power.value != 0.0)
}

/// Chooses the factor of all points for a scoring system and reports it. Without anything that gives
/// points, it reports that instead.
pub(crate) fn convert_factor(
    all: &[Sourced<f64>],
    system: System,
    multipliers: &Multipliers,
    report: &mut Report,
) -> f64 {
    let no_events = all[..GAINS].iter().all(|points| points.value == 0.0);
    if no_events && !system.gives_points() {
        report.add(&[SCORE.to_owned()], None, &[NO_POINTS]);
    }
    let (factor, exact) = chosen_factor(all, system, multipliers);
    if factor != 1.0 {
        let sources: Vec<_> = all
            .iter()
            .flat_map(|points| points.sources.clone())
            .collect();
        let target = format!(
            "all points multiplied by {} to make them whole",
            notes::about(factor)
        );
        let reasons: &[_] = if exact { &[] } else { &[WHOLE_POINTS] };
        report.add(&sources, Some(target), reasons);
        report.factor = Some(factor);
        report.note(notes::multiplied(all, system, (factor, exact)));
    }
    factor
}

/// Finds the smallest power of ten that makes all values whole.
fn whole_power(values: &[f64]) -> Option<f64> {
    let most = f64::from(1_u32 << f32::MANTISSA_DIGITS);
    let mut powers = AIMBEAST.score_factor.powers.into_iter();
    powers.find(|power| {
        let mut values = values.iter().map(|value| value * power);
        values.all(|value| value.fract() == 0.0 || value.abs() < most && is_whole(value))
    })
}

/// Returns the factor closest to 1 that keeps all values whole, which a power of ten makes whole. Only how they compare with each other has to stay, so
/// that is a multiple of the power divided by their greatest common divisor: points of 0.77 for each hit and for nothing else become 1.
fn closest_factor(values: &[f64], power: f64) -> f64 {
    let parts = values
        .iter()
        .map(|value| (value * power).abs().round() as u64);
    let shared = parts.fold(0, divisor) as f64;
    if shared == 0.0 || power == 1.0 {
        return power;
    }
    (shared / power).round().max(1.0) * power / shared
}

/// Returns the greatest common divisor of two numbers.
fn divisor(one: u64, other: u64) -> u64 {
    if other == 0 {
        one
    } else {
        divisor(other, one % other)
    }
}

/// Reason for the points of a miss that several bullets had.
const ALL_MISS: &str = "a miss costs the points of all bullets of a shot, which are one here";

/// Tells whether a number of points is whole as the file stores it.
fn is_whole(value: f64) -> bool {
    (value as f32).fract() == 0.0
}

/// Returns the points that each kind of event gives or takes away: a kill, a hit on the body, one on
/// the head, a miss, a reload, and then for each bot that it dies by itself.
pub(crate) fn event_points(scenario: &Scenario) -> Vec<Sourced<f64>> {
    let points = &scenario.points;
    let per_kill = points.per_kill.clone().with(&points.by_lifetime);
    let [per_body_hit, per_headshot] = hit_points(scenario);
    let bullets = first_weapon(scenario).map_or(1.0, merged_bullets);
    let mut all = vec![
        per_kill,
        per_body_hit,
        per_headshot,
        for_all_bullets(&scenario.losses.per_miss, bullets, ALL_MISS),
        scenario.losses.per_reload.clone(),
    ];
    all.extend(blasts(scenario));
    all
}
