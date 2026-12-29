//! Chooses the factor that makes the points of a scenario whole numbers, as the game stores them.

use crate::AIMBEAST;
use crate::common::weapons::{first_weapon, merged_bullets};
use crate::score::notes;
use crate::score::penalties::blasts;
use crate::score::systems::System;
use crate::score::write::{GAINS, for_all_bullets, hit_points};
use contracts::report::{NO_POINTS, Report, SCORE};
use contracts::scenario::{Scenario, Sourced};

/// Reason for points with a fraction.
pub(crate) const WHOLE_POINTS: &str =
    "Aimbeast rounds the points for each hit, kill and miss to whole numbers";

/// Returns the factor of all points for this scoring system, and whether it makes all points whole.
/// A system for the distance decides the factor. Otherwise it is the smallest one that makes the
/// points of events and of each check of the system whole.
pub(crate) fn chosen_factor(all: &[Sourced<f64>], system: System) -> (f64, bool) {
    let mut values = Vec::from_iter(all.iter().map(|points| points.value));
    if let Some(factor) = system.factor() {
        let is_whole = values.iter().all(|value| is_whole(value * factor));
        return (factor, is_whole);
    }
    values.extend(system.checks());
    match whole_factor(&values) {
        Some(factor) => (factor, true),
        None => (AIMBEAST.score_factor.most, false),
    }
}

/// Chooses the factor of all points for a scoring system and reports it. Without anything that gives
/// points, it reports that instead.
pub(crate) fn convert_factor(all: &[Sourced<f64>], system: System, report: &mut Report) -> f64 {
    let no_events = all[..GAINS].iter().all(|points| points.value == 0.0);
    if no_events && !system.gives_points() {
        report.add(&[SCORE.to_owned()], None, &[NO_POINTS]);
    }
    let (factor, exact) = chosen_factor(all, system);
    if factor != 1.0 {
        let sources: Vec<_> = all
            .iter()
            .flat_map(|points| points.sources.clone())
            .collect();
        let target = format!(
            "all points multiplied by {} to make them whole",
            factor as f32
        );
        let reasons: &[_] = if exact { &[] } else { &[WHOLE_POINTS] };
        report.add(&sources, Some(target), reasons);
        report.factor = Some(factor);
        report.note(notes::multiplied(all, system, (factor, exact)));
    }
    factor
}

/// Finds the smallest factor that makes all values whole.
fn whole_factor(values: &[f64]) -> Option<f64> {
    let mut factors = AIMBEAST.score_factor.factors.into_iter();
    factors.find(|factor| values.iter().all(|value| is_whole(value * factor)))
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
