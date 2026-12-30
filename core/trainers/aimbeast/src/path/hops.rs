//! Lets a bot follow a path by hopping along spawn points (docs/porting-followup.md, C-051).
//!
//! Aimbeast has no paths, but it can use its spawn points in their order, and brings the next bot as soon as
//! one is gone. A bot that stands still and dies by itself appears again at once at the next point. So points
//! along the path at the distance that the bot covers in that time let it hop along the path with its speed,
//! 24 times a second. A path that would need more than 5000 points gets longer hops.

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::file::format::Value;
use crate::file::parts::{NamedValue, number};
use contracts::report::Report;
use contracts::scenario::Scenario;
use contracts::scenario::map::{Area, Path, Trip};
use geometry::space::Point;

/// Reason for the hops.
const HOPS: &str = "the bot hops along its path from one spawn point to the next, at most 24 times a second, and a little more slowly below 120 frames a second";

/// Reason for corners, which the bot takes at full speed.
const CORNERS: &str = "it keeps its speed in corners";

/// Reason for a bot that can die from hits.
const KILLS: &str = "a kill only moves it on to the next point";

/// Reason for a path of a bot that is not alone.
const ALONE: &str = "Aimbeast can only let a bot hop along a path if it is the only bot";

/// Returns the scenario in which the bot hops along the points of its path instead, if the scenario
/// has a path that it can follow like that, and reports the path.
pub(crate) fn hop(scenario: &Scenario, report: &mut Report) -> Option<Scenario> {
    let map = &scenario.geometry.as_ref()?.value;
    let groups = map.spawn_groups.iter().enumerate();
    let mut paths = groups.filter_map(|(index, group)| Some((index, group.path.as_ref()?)));
    let (index, path) = paths.next()?;
    let bots = &scenario.bots.value;
    let is_alone = bots.count == 1 && bots.kinds.len() == 1 && paths.next().is_none();
    if !is_alone || path.value.speed <= 0.0 {
        report_all(scenario, report);
        return None;
    }
    let trip = path.value.trip.as_ref();
    let hop = trip.map_or_else(|| hop_time(&path.value), |trip| checked(trip.time()));
    let points = match trip {
        Some(trip) => places(trip, hop),
        None => points(&path.value, hop),
    };
    let mut new = scenario.clone();
    let group = &mut new.geometry.as_mut()?.value.spawn_groups[index];
    let first = group.areas.first().copied().unwrap_or_default();
    group.areas = points.iter().map(|&position| at(first, position)).collect();
    group.path = None;
    let bot = new.bots.value.kinds.first_mut()?.profile.as_mut()?;
    let character = &mut bot.value.character;
    character.health = character.health.max(1.0);
    character.regeneration = -character.health / (hop - AIMBEAST.path_hops.early);
    (bot.value.respawn_delay, bot.value.hidden) = Default::default();
    bot.value.patterns.clear();
    let target = format!("{} spawn points used in order", points.len());
    let kills = !character.invincible;
    let reasons = [
        Some(HOPS),
        trip.is_none().then_some(CORNERS),
        kills.then_some(KILLS),
    ];
    let mut path = path.clone();
    if path.value.trip.is_some() {
        path.caveats.clear();
    }
    report.add_value(
        &path,
        Some(target),
        &Vec::from_iter(reasons.into_iter().flatten()),
    );
    Some(new)
}

/// Reports every path as lost.
fn report_all(scenario: &Scenario, report: &mut Report) {
    let maps = scenario.geometry.iter().map(|map| &map.value);
    let groups = maps.flat_map(|map| &map.spawn_groups);
    for path in groups.filter_map(|group| group.path.as_ref()) {
        report.add_value(path, None, &[ALONE]);
    }
}

/// Returns the records of a scenario in which a bot hops along its spawn points: they are used in
/// their order, and no point is ever blocked.
pub(crate) fn records() -> Vec<NamedValue> {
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

/// Returns the length of a closed way along points.
pub(crate) fn length(points: &[Point]) -> f64 {
    let ends = points.iter().zip(points.iter().cycle().skip(1));
    ends.map(|(one, other)| (*other - *one).length()).sum()
}

/// Returns the time from one hop to the next along a path.
fn hop_time(path: &Path) -> f64 {
    checked(length(&path.points) / path.speed)
}

/// Returns the time from one hop to the next on a way that takes some seconds: the shortest one, or several of it if that would need too many points.
fn checked(time: f64) -> f64 {
    let numbers = &AIMBEAST.path_hops;
    let times = time / (numbers.hop * numbers.most as f64);
    times.ceil().max(1.0) * numbers.hop
}

/// Returns where a bot is at each hop of a trip. The points are used once, because the run is over then.
fn places(trip: &Trip, hop: f64) -> Vec<Point> {
    let count = (trip.time() / hop).ceil() as usize;
    let places =
        (0..count.clamp(1, AIMBEAST.path_hops.most)).map(|number| trip.at(number as f64 * hop));
    places.flatten().collect()
}

/// Returns points along a closed path, as far apart as the bot moves in a hop of this time, from its
/// first point on.
fn points(path: &Path, hop: f64) -> Vec<Point> {
    let mut corners = path.points.clone();
    corners.extend(path.points.first().copied());
    let lengths = Vec::from_iter(corners.windows(2).map(|pair| (pair[1] - pair[0]).length()));
    let total: f64 = lengths.iter().sum();
    let count = ((total / (path.speed * hop)).round() as usize).clamp(1, AIMBEAST.path_hops.most);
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
