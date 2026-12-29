//! Tells somebody who goes on with a new scenario why its points are higher or lower than in the original (docs/app.md, "The report").

use crate::AIMBEAST;
use crate::score::systems::System;
use contracts::report::{Chapter, Note};
use contracts::scenario::Sourced;

/// What gives or takes points, with where the new scenario has it, in the order of `event_points`.
const EVENTS: [[&str; 3]; 5] = [
    ["a kill", "gives", "`ScorePerKill`"],
    ["a hit on the body", "gives", "`ScorePerBodyHit`"],
    ["a hit on the head", "gives", "`ScorePerHeadshot`"],
    ["a miss", "takes", "the event `POINTS PENALTY` for misses"],
    ["a reload", "takes", "`ScorePenaltyPerWeaponReload`"],
];

/// Says by how much all points are multiplied and why, how to compare scores, and what has to be changed together. The factor may not make all points whole.
pub(crate) fn multiplied(
    all: &[Sourced<f64>],
    system: System,
    (factor, is_exact): (f64, bool),
) -> Note {
    let used: Vec<_> = EVENTS
        .iter()
        .zip(all.iter().map(|points| points.value))
        .filter(|(_, points)| *points != 0.0)
        .collect();
    let list = |share: f64| {
        let texts: Vec<_> = used
            .iter()
            .map(|([what, does, _], points)| format!("{what} {does} {}", shown(points * share)))
            .collect();
        texts.join(", ")
    };
    let [times, one] = [factor, 1.0 / factor].map(about);
    let reason = if let System::Distance(_) = system {
        format!(
            "The scoring system `{}` always gives {} points for each second at full speed. So all other points are multiplied by {times}, which keeps their share.",
            system.name(),
            shown(AIMBEAST.score_systems.per_second)
        )
    } else {
        format!(
            "Aimbeast rounds the points of each kill, hit and miss to a whole number before it adds them. So all points are multiplied by {times} to make them whole."
        )
    };
    let rounded = (!is_exact).then(|| "Some points are not whole even so. Aimbeast rounds them, so runs that are close to each other can change their order.".to_owned());
    let names: Vec<_> = used.iter().map(|([_, _, name], _)| *name).collect();
    let lost = used.iter().filter(|(_, points)| points.fract() != 0.0);
    let lost: Vec<_> = lost
        .map(|([what, does, _], points)| {
            format!(
                "{what} {does} {} instead of {}",
                shown((points + 0.5).floor()),
                shown(*points)
            )
        })
        .collect();
    let lost = (!lost.is_empty()).then(|| {
        format!(
            "Keep them whole. With the points of the original, Aimbeast would round: {}.",
            lost.join(", ")
        )
    });
    Note {
        key: "whole-points",
        chapter: Chapter::Score,
        title: format!("Scores are {times} times those of the original"),
        summary: format!("Divide a score by {times} to compare it with one of the original."),
        before: vec![format!("The points of the original: {}.", list(1.0))],
        after: vec![reason, format!("The points now: {}.", list(factor))],
        differences: [
            format!("A point here is worth {one} of the original. That also counts for high scores and leaderboards."),
            "Everything has the same factor, so a better run also has the higher score here.".to_owned(),
        ]
        .into_iter()
        .chain(rounded)
        .collect(),
        changes: [format!("These belong together: {}. If you change only one of them, it becomes worth more or less than the others.", names.join(", "))]
            .into_iter()
            .chain(lost)
            .collect(),
    }
}

/// Shows a factor with as many digits as somebody needs to compare scores.
pub(crate) fn about(factor: f64) -> String {
    let digits = AIMBEAST.score_factor.shown;
    ((factor * digits).round() / digits).to_string()
}

/// Shows a number as the file stores it.
fn shown(number: f64) -> String {
    (number as f32).to_string()
}
