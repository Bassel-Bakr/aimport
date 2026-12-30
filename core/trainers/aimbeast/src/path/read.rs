//! Reads a single bot that hops along its spawn points as one that follows a path.

use crate::AIMBEAST;
use contracts::report::Report;
use contracts::scenario::Scenario;
use contracts::scenario::map::Path;
use geometry::space::Point;
use support::settings::Settings;

/// Caveat for a path along spawn points, which the bot starts at the first one.
const FROM_FIRST: &str =
    "the bot starts at the first spawn point and then moves along a path through all of them";

/// Reason for spawn points that are used in their order without a path.
const IN_ORDER: &str = "no other known game uses the spawn points in their order";

/// Reads a scenario in which a single bot hops along its spawn points in their order as one that
/// follows a path along them, or reports that the order is lost.
pub(crate) fn read(settings: &Settings, scenario: &mut Scenario, report: &mut Report) {
    let key = ["SpawnInOrderID?"];
    if !settings.flag(key[0]) {
        return;
    }
    let found = hopped(scenario).and_then(|(index, path)| {
        let map = &mut scenario.geometry.as_mut()?.value;
        map.spawn_groups[index].path = Some(settings.sourced(path, &key).caveat(FROM_FIRST));
        let bot = scenario.bots.value.kinds.first_mut()?.profile.as_mut()?;
        bot.value.character.regeneration = 0.0;
        Some(())
    });
    if found.is_none() {
        let sources = settings.sourced((), &key).sources;
        report.add(&sources, None, &[IN_ORDER]);
    }
}

/// Returns the length of a closed way along points.
fn length(points: &[Point]) -> f64 {
    let ends = points.iter().zip(points.iter().cycle().skip(1));
    ends.map(|(one, other)| (*other - *one).length()).sum()
}

/// Returns the spawn group of a single bot that hops along its points, and the path that it follows.
/// Its speed is the mean distance between two points over its life time.
fn hopped(scenario: &Scenario) -> Option<(usize, Path)> {
    let bots = &scenario.bots.value;
    let ([kind], 1) = (&bots.kinds[..], bots.count) else {
        return None;
    };
    let bot = &kind.profile.as_ref()?.value;
    let life = bot
        .character
        .life()
        .filter(|life| *life < AIMBEAST.path_read.longest_hop)?;
    let map = &scenario.geometry.as_ref()?.value;
    let groups = map.spawn_groups.iter();
    let index = groups
        .clone()
        .position(|group| group.bots.contains(&kind.name))?;
    let areas = map.spawn_groups[index].areas.iter();
    let points = Vec::from_iter(areas.map(|area| area.position));
    if points.len() < AIMBEAST.path_read.fewest_points {
        return None;
    }
    let speed = length(&points) / points.len() as f64 / life;
    let trip = None;
    Some((
        index,
        Path {
            points,
            speed,
            trip,
        },
    ))
}
