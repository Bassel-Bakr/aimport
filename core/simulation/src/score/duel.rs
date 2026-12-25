//! Whom the points favour: somebody fast or somebody careful.

use super::Course;
use super::run::{Run, points};
use super::table::{clicks, highest, steady};
use contracts::scenario::Scenario;
use contracts::score::{Duel, Rival};

/// Most kills in a second of the fast player.
const FAST: f64 = 2.5;

/// Accuracy of the fast player.
const HASTY: f64 = 0.75;

/// Kills of the careful player for each one of the fast player.
const PACE: f64 = 0.6;

/// Accuracy of the careful player.
const CAREFUL: f64 = 0.98;

/// Lets both players play, if somebody clicks in the scenario.
pub(super) fn duel(course: &Course) -> Option<Duel> {
    let rate = FAST.min(highest(course) * HASTY);
    let players = [(rate, HASTY), (rate * PACE, CAREFUL)];
    let [fast, careful] = players.map(|(rate, accuracy)| steady(course, rate, accuracy));
    let runs = [fast?, careful?];
    let rival = |index: usize| Rival {
        rate: players[index].0,
        accuracy: players[index].1 * 100.0,
        points: points(course.scenario, &runs[index]),
    };
    let mut plain = course.scenario.clone();
    plain.multipliers.accuracy.value = 0.0;
    clicks(course).then(|| Duel {
        fast: rival(0),
        careful: rival(1),
        level: level(course.scenario, &runs),
        balanced: level(&plain, &runs),
    })
}

/// Returns what a miss has to cost so that both runs give the same, with two digits. The points fall evenly with that
/// cost, as long as nothing stops them at zero.
fn level(scenario: &Scenario, runs: &[Run; 2]) -> Option<f64> {
    let lead = |cost: f64| {
        let mut scenario = scenario.clone();
        scenario.losses.stops_at_zero = false;
        scenario.losses.per_miss.value = cost;
        points(&scenario, &runs[0]) - points(&scenario, &runs[1])
    };
    let cost = lead(0.0) / (lead(0.0) - lead(1.0));
    (cost.is_finite() && cost > 0.0).then(|| short(cost))
}

/// Rounds a number to two digits.
fn short(value: f64) -> f64 {
    format!("{value:.1e}").parse().unwrap_or(value)
}
