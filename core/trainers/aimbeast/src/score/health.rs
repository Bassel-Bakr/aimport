//! Reads the points that a bot gives when it appears and takes away while it lives, as points for the
//! health that it has left (docs/porting-followup.md, C-069).

use crate::common::events::read::Event;
use crate::file::files::Profile;
use contracts::model::Points;
use contracts::model::Sourced;
use contracts::report::Report;

/// Names of the event that gives points when a bot appears.
const BONUS: [&str; 2] = ["ON SPAWN", "POINTS BONUS"];

/// Names of the event that takes points away while a bot lives.
const PENALTY: [&str; 2] = ["TIMER", "POINTS PENALTY"];

/// Largest part of the bonus by which the penalties of a whole life may differ from it.
const NEARLY: f64 = 0.05;

/// Reason for points that depend on the health of a bot.
const BY_HEALTH: &str = "a kill gives points for the health that the bot has left, which it loses evenly, and \
                         not some points at the start that get fewer";

/// Reason for points that depend on the time in a way that no health can show.
const NOT_BY_HEALTH: &str = "points that get fewer while a bot lives need the same bot each time, and a weapon \
                             that kills it at once";

/// Takes both events out of a list if they give a bot points that are used up at the end of its life,
/// and returns the points for each point of its health.
pub(crate) fn read(events: &mut Vec<Event>, bot: &Profile) -> Option<Sourced<f64>> {
    let life = bot.flag("LifeTime?").then(|| bot.number("LifeTime"))?;
    let health = bot.number("Health");
    let mut bonuses = events.iter().filter(|event| event.chance == 1.0);
    let bonus = bonuses.find_map(|event| event.power_of(BONUS))?;
    let mut penalties = events.iter();
    let rate = penalties.find_map(|event| {
        let (pause, _) = event.timed(PENALTY)?;
        Some(event.power_of(PENALTY)? / pause.mean())
    })?;
    let is_used_up = (rate * life - bonus).abs() <= NEARLY * bonus;
    if !is_used_up || health <= 0.0 {
        return None;
    }
    let mut sources = Vec::new();
    events.retain(|event| {
        let is_used = event.is(BONUS) || event.is(PENALTY);
        sources.extend(is_used.then(|| event.sourced(bot, ()).sources));
        !is_used
    });
    Some(Sourced {
        value: bonus / health,
        sources: sources.concat(),
        caveats: vec![BY_HEALTH],
    })
}

/// Gives a scenario the points for the health of its bots, if all bots with points have the same and a
/// hit kills each of them. If not, the report has them.
pub(crate) fn apply(
    all: Vec<Option<Sourced<f64>>>,
    kills_at_once: bool,
    points: &mut Points,
    report: &mut Report,
) {
    let mut values = all.iter().map(|it| it.as_ref().map(|it| it.value));
    let first = values.next().flatten();
    let is_same = first.is_some() && values.all(|value| value == first);
    let mut found = all.into_iter().flatten();
    if is_same && kills_at_once {
        points.per_damage = found.next().unwrap_or_default();
        points.capped_damage = Sourced::unsourced(true);
        return;
    }
    for lost in found {
        report.add(&lost.sources, None, &[NOT_BY_HEALTH]);
    }
}
