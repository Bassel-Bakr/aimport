//! What a run comes to, by the formula of the scores (docs/kovaaks-decompiled.md, section 8.3).

use contracts::scenario::Scenario;
use geometry::maths::Maths;

/// What somebody did in a run, as far as it counts for the score.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Run {
    /// The kills.
    pub kills: f64,
    /// For each kill, one divided by the real seconds that the bot was alive, all added up.
    pub haste: f64,
    /// The hits.
    pub hits: f64,
    /// Those of the hits that were on the head.
    pub heads: f64,
    /// The shots.
    pub shots: f64,
    /// The damage.
    pub damage: f64,
    /// The damage that the shots could have done.
    pub possible: f64,
    /// How often the magazine was loaded.
    pub reloads: f64,
    /// Real seconds that were left at the end.
    pub left: f64,
}

/// Returns the points of a run.
pub(super) fn points(scenario: &Scenario, run: &Run) -> f64 {
    let (points, losses) = (&scenario.points, &scenario.losses);
    let is_hasty = points.by_lifetime.value;
    let kills = if is_hasty { run.haste } else { run.kills };
    let gains = kills * points.per_kill.value
        + (run.hits - run.heads) * points.per_body_hit.value
        + run.heads * points.per_headshot.value
        + run.damage * points.per_damage.value
        + run.left * points.per_second_left.value;
    let costs =
        (run.shots - run.hits) * losses.per_miss.value + run.reloads * losses.per_reload.value;
    let least = if losses.stops_at_zero {
        0.0
    } else {
        f64::NEG_INFINITY
    };
    (gains - costs).max(least) * factor(scenario, run)
}

/// Returns what the points of a run are multiplied by. Nobody dies in it, which counts like one death.
fn factor(scenario: &Scenario, run: &Run) -> f64 {
    let all = &scenario.multipliers;
    let powers = [
        (&all.accuracy, share(run.hits, run.shots)),
        (&all.damage_efficiency, share(run.damage, run.possible)),
        (&all.critical_rate, share(run.heads, run.hits)),
        (&all.damage_done, run.damage),
        (&all.kills_per_death, run.kills),
        (&all.time_left, run.left),
    ];
    let powers = powers.iter().filter(|(power, _)| power.value != 0.0);
    powers
        .map(|(power, value)| value.power(power.value))
        .product()
}

/// Returns a part of a whole, or 0 without one.
fn share(part: f64, whole: f64) -> f64 {
    if whole > 0.0 { part / whole } else { 0.0 }
}
