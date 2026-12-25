//! Reckons how many points runs of a scenario can give (docs/app.md, "Score").

mod duel;
mod gallery;
mod perfect;
mod run;
mod table;
mod words;

use contracts::scenario::Scenario;
use contracts::scenario::profiles::Weapon;
use contracts::score::{Best, Score};
use perfect::{Aim, End, Feat};
use run::points;

/// Slowest speed of a game that is reckoned with.
const SLOWEST: f64 = 0.01;

/// What a scenario has for somebody who wants to know its points.
struct Course<'a> {
    /// The scenario.
    scenario: &'a Scenario,
    /// Seconds of the game in a real second.
    speed: f64,
    /// The weapon that gives most.
    weapon: &'a Weapon,
    /// The best run.
    feat: Feat,
}

/// Reckons with a scenario. Without its weapons, its bots or anything that gives points, there is nothing to say.
pub fn score(scenario: &Scenario) -> Option<Score> {
    let course = course(scenario)?;
    let best = (course.feat.end != End::Never).then(|| Best {
        points: points(scenario, &course.feat.run),
        time: course.feat.time / course.speed,
    });
    Some(Score {
        best,
        facts: words::facts(&course),
        table: table::table(&course),
        duel: duel::duel(&course),
        style: table::style(&course),
    })
}

/// Plays with each weapon at the body and at the head, and returns the best of it.
fn course(scenario: &Scenario) -> Option<Course<'_>> {
    let player = &scenario.player.as_ref()?.value;
    let kinds = &scenario.bots.value.kinds;
    let is_known = !kinds.is_empty() && kinds.iter().all(|kind| kind.profile.is_some());
    let weapons = player.weapons.iter().filter(|_| is_known);
    let speed = scenario.time_scale.value.max(SLOWEST);
    let courses = weapons.flat_map(|weapon| {
        let weapon = &weapon.value;
        [Aim::Body, Aim::Head].map(|aim| Course {
            scenario,
            speed,
            weapon,
            feat: perfect::play(scenario, weapon, aim, 1.0, perfect::length(scenario)),
        })
    });
    let worth = |course: &Course| points(scenario, &course.feat.run);
    let best = courses.reduce(|best, next| {
        if worth(&next) > worth(&best) {
            next
        } else {
            best
        }
    });
    best.filter(|best| best.feat.run.hits > 0.0 && worth(best) > 0.0)
}

#[cfg(test)]
mod tests;
