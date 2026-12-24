//! Lets a bot follow a path by hopping along spawn points (docs/porting-followup.md, C-051).
//!
//! Aimbeast has no paths, but it can use its spawn points in their order, and checks 50 times a second
//! whether a bot has to appear. A bot that stands still and dies by itself just before every second
//! check appears again at once at the next point. So points along the path at the distance that the bot
//! covers in that time let it hop along the path with its speed, 25 times a second. A path that would
//! need more than 5000 points gets longer hops, each a whole number of checks. Back from Aimbeast, a
//! single bot that hops like that follows a path along its spawn points.

use super::format::Value;
use super::parts::{NamedValue, number};
use crate::model::Scenario as Model;
use crate::model::map::{Area, Path};
use crate::model::space::Point;
use crate::report::Report;
use crate::settings::Settings;

/// Time in seconds between two checks for a spawn.
const CHECK: f64 = 0.02;

/// Fewest checks from one hop to the next. After one check, the bot would appear again before the
/// next one.
const FEWEST_CHECKS: f64 = 2.0;

/// Time in seconds by which a life ends before its check.
const EARLY: f64 = 0.001;

/// Most points along a path.
const MOST: usize = 5000;

/// Longest life time in seconds that stands for hops along a path.
const LONGEST_HOP: f64 = 0.1;

/// Fewest spawn points of a path.
const FEWEST_POINTS: usize = 3;

/// Caveat for a path along spawn points, which the bot starts at the first one.
const FROM_FIRST: &str =
    "the bot starts at the first spawn point and then moves along a path through all of them";

/// Reason for spawn points that are used in their order without a path.
const IN_ORDER: &str = "no other known game uses the spawn points in their order";

/// Reason for the hops.
const HOPS: &str =
    "the bot hops along its path from one spawn point to the next, at most 25 times a second";

/// Reason for corners, which the bot takes at full speed.
const CORNERS: &str = "it keeps its speed in corners";

/// Reason for a bot that can die from hits.
const KILLS: &str = "a kill only moves it on to the next point";

/// Reason for a path of a bot that is not alone.
const ALONE: &str = "Aimbeast can only let a bot hop along a path if it is the only bot";

/// Returns the scenario in which the bot hops along the points of its path instead, if the scenario
/// has a path that it can follow like that, and reports the path.
pub(super) fn hop(model: &Model, report: &mut Report) -> Option<Model> {
    let map = &model.geometry.as_ref()?.value;
    let groups = map.spawn_groups.iter().enumerate();
    let mut paths = groups.filter_map(|(index, group)| Some((index, group.path.as_ref()?)));
    let (index, path) = paths.next()?;
    let bots = &model.bots.value;
    let is_alone = bots.count == 1 && bots.kinds.len() == 1 && paths.next().is_none();
    if !is_alone || path.value.speed <= 0.0 {
        report_all(model, report);
        return None;
    }
    let hop = hop_time(&path.value);
    let points = points(&path.value, hop);
    let mut new = model.clone();
    let group = &mut new.geometry.as_mut()?.value.spawn_groups[index];
    let first = group.areas.first().copied().unwrap_or_default();
    group.areas = points.iter().map(|&position| at(first, position)).collect();
    group.path = None;
    let bot = new.bots.value.kinds.first_mut()?.profile.as_mut()?;
    let character = &mut bot.value.character;
    character.health = character.health.max(1.0);
    character.regeneration = -character.health / (hop - EARLY);
    bot.value.respawn_delay = Default::default();
    bot.value.patterns.clear();
    let target = format!("{} spawn points used in order", points.len());
    let kills = !character.invincible;
    let reasons = [Some(HOPS), Some(CORNERS), kills.then_some(KILLS)];
    report.add_value(
        path,
        Some(target),
        &Vec::from_iter(reasons.into_iter().flatten()),
    );
    Some(new)
}

/// Reports every path as lost.
fn report_all(model: &Model, report: &mut Report) {
    let maps = model.geometry.iter().map(|map| &map.value);
    let groups = maps.flat_map(|map| &map.spawn_groups);
    for path in groups.filter_map(|group| group.path.as_ref()) {
        report.add_value(path, None, &[ALONE]);
    }
}

/// Returns the records of a scenario in which a bot hops along its spawn points: they are used in
/// their order, and no point is ever blocked.
pub(super) fn records() -> Vec<NamedValue> {
    vec![
        ("SpawnInOrderID?", Value::Bool(true)),
        ("DisableSpawnOverlapProtection?", Value::Bool(true)),
        ("SpawnOverlapProtectionTime", number(0.0)),
    ]
}

/// Returns a place like another one at a point, without a size.
fn at(area: Area, position: Point) -> Area {
    Area {
        position,
        size: Point::default(),
        spread: Point::default(),
        ..area
    }
}

/// Reads a scenario in which a single bot hops along its spawn points in their order as one that
/// follows a path along them, or reports that the order is lost.
pub(super) fn read(settings: &Settings, scenario: &mut Model, report: &mut Report) {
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

/// Returns the spawn group of a single bot that hops along its points, and the path that it follows.
/// Its speed is the mean distance between two points over its life time, which ends at a check.
fn hopped(scenario: &Model) -> Option<(usize, Path)> {
    let bots = &scenario.bots.value;
    let ([kind], 1) = (&bots.kinds[..], bots.count) else {
        return None;
    };
    let bot = &kind.profile.as_ref()?.value;
    let life = bot.character.life().filter(|life| *life < LONGEST_HOP)?;
    let map = &scenario.geometry.as_ref()?.value;
    let groups = map.spawn_groups.iter();
    let index = groups
        .clone()
        .position(|group| group.bots.contains(&kind.name))?;
    let areas = map.spawn_groups[index].areas.iter();
    let points = Vec::from_iter(areas.map(|area| area.position));
    if points.len() < FEWEST_POINTS {
        return None;
    }
    let hop = (life / CHECK).ceil().max(1.0) * CHECK;
    let speed = length(&points) / points.len() as f64 / hop;
    Some((index, Path { points, speed }))
}

/// Returns the length of a closed way along points.
fn length(points: &[Point]) -> f64 {
    let ends = points.iter().zip(points.iter().cycle().skip(1));
    ends.map(|(one, other)| (*other - *one).length()).sum()
}

/// Returns the time from one hop to the next along a path: two checks for a spawn, or more if the path
/// would need too many points.
fn hop_time(path: &Path) -> f64 {
    let checks = length(&path.points) / (path.speed * CHECK * MOST as f64);
    checks.ceil().max(FEWEST_CHECKS) * CHECK
}

/// Returns points along a closed path, as far apart as the bot moves in a hop of this time, from its
/// first point on.
fn points(path: &Path, hop: f64) -> Vec<Point> {
    let mut corners = path.points.clone();
    corners.extend(path.points.first().copied());
    let lengths = Vec::from_iter(corners.windows(2).map(|pair| (pair[1] - pair[0]).length()));
    let total: f64 = lengths.iter().sum();
    let count = ((total / (path.speed * hop)).round() as usize).clamp(1, MOST);
    let step = total / count as f64;
    let mut found = Vec::with_capacity(count);
    let (mut leg, mut start) = (0, 0.0);
    for number in 0..count {
        let distance = number as f64 * step;
        while leg + 1 < lengths.len() && start + lengths[leg] < distance {
            start += lengths[leg];
            leg += 1;
        }
        let share = if lengths[leg] > 0.0 {
            (distance - start) / lengths[leg]
        } else {
            0.0
        };
        found.push(corners[leg] + (corners[leg + 1] - corners[leg]) * share);
    }
    found
}

/// Tests for the hops.
#[cfg(test)]
mod tests {
    use super::*;

    /// Points lie along the way at the distance of a hop, also around corners and back to the start.
    #[test]
    fn points_follow_the_path() {
        let path = Path {
            points: vec![
                Point::new(0.0, 0.0, 0.0),
                Point::new(0.0, 100.0, 0.0),
                Point::new(0.0, 100.0, 100.0),
                Point::new(0.0, 0.0, 100.0),
            ],
            speed: 1000.0,
        };
        let found = points(&path, hop_time(&path));
        assert_eq!(found.len(), 10);
        assert_eq!(found[0], Point::new(0.0, 0.0, 0.0));
        assert_eq!(found[3], Point::new(0.0, 100.0, 20.0));
        assert_eq!(found[9], Point::new(0.0, 0.0, 40.0));
    }

    /// A path that would need more than 5000 points gets hops of more checks.
    #[test]
    fn long_paths_hop_farther() {
        let path = Path {
            points: vec![Point::new(0.0, 0.0, 0.0), Point::new(0.0, 150_000.0, 0.0)],
            speed: 1000.0,
        };
        assert_eq!(hop_time(&path), 0.06);
        assert!(points(&path, hop_time(&path)).len() <= MOST);
    }
}
