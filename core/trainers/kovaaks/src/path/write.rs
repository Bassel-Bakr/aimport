//! Writes the paths that bots follow as waypoints, and a spawn point whose bots follow them again and
//! again (docs/porting-followup.md, C-051).
//!
//! A point that lies within 2 cm of the straight line between the points that are kept is left out.
//! So only bends get waypoints.

#[cfg(test)]
mod tests;

use crate::file::objects;
use crate::path::aiming::Aim;
use contracts::scenario::map::Path;
use contracts::scenario::profiles::{Bot, Flight, Pattern};
use contracts::scenario::{Scenario, Sourced};
use geometry::space::{Point, Rotation, thin};
use serde_json::{Value, json};

/// Distance in centimetres from the line between two kept points within which a point is left out.
const TOLERANCE: f64 = 2.0;

/// Acceleration of a bot that follows a path, in cm/s², so high that it reaches its speed at once.
pub(crate) const PATH_ACCELERATION: f64 = 1_000_000.0;

/// Caveat for a bot that is too high to fly along a path that goes up or down.
const STAYS_LEVEL: &str =
    "the bot is too high to reach a waypoint in flight, so it stays at the height of the first one";

/// Team of the bots in a new map.
const BOTS: u32 = 2;

/// Returns the waypoints of a path and the spawn point of its bots, which starts at its first point. If the body of the
/// bots is known, they turn at the points of the path, although they arrive at a waypoint before they are there.
pub(crate) fn objects(path: &Path, aim: Option<Aim>, group: usize, characters: &str) -> Vec<Value> {
    let points = waypoints(&path.points);
    let mut goals = aim.map_or_else(|| points.clone(), |aim| aim.waypoints(&points));
    goals.rotate_left(1);
    course(&goals, points[0], group, characters, BOTS)
}

/// Returns what a path loses with bots of this body.
pub(crate) fn loss(path: &Path, aim: Option<Aim>) -> Option<&'static str> {
    let heights = || path.points.iter().map(|point| point.z);
    let rise = heights().fold(f64::MIN, f64::max) - heights().fold(f64::MAX, f64::min);
    let walks = aim.is_some_and(|aim| !aim.can_fly());
    (walks && rise > TOLERANCE).then_some(STAYS_LEVEL)
}

/// Returns waypoints, and the spawn point of characters of some teams that follow them from a start on again and again.
pub(crate) fn course(
    points: &[Point],
    start: Point,
    group: usize,
    characters: &str,
    teams: u32,
) -> Vec<Value> {
    let names = Vec::from_iter((1..=points.len()).map(|number| format!("Path{group}_{number}")));
    let waypoints = names.iter().zip(points);
    let waypoints =
        waypoints.map(|(name, point)| objects::waypoint(name, *point, Rotation::default()));
    let mut objects = Vec::from_iter(waypoints);
    objects.push(spawn(start, &names.join(","), characters, teams));
    objects
}

/// Returns the points of a closed path that its waypoints need: the first one, and those where it bends.
pub(crate) fn waypoints(points: &[Point]) -> Vec<Point> {
    thin(points, TOLERANCE)
}

/// Builds the spawn point of bots of some teams that follow a path along waypoints with these names again and again.
fn spawn(position: Point, path: &str, characters: &str, teams: u32) -> Value {
    let properties = json!([
        {"name": "Name", "value": ""},
        {"name": "TeamMask", "value": teams},
        {"name": "Path", "value": path},
        {"name": "LoopingPath", "value": true},
        {"name": "PermittedCharacterProfiles", "value": characters},
        {"name": "Weight", "value": 1.0},
    ]);
    let scale = Point::new(1.0, 1.0, 1.0);
    objects::game_object(
        "SpawnPoint",
        position,
        Rotation::default(),
        scale,
        &properties,
    )
}

/// Returns the path that a bot with this name follows, if it does.
pub(crate) fn of_bot<'a>(scenario: &'a Scenario, name: &str) -> Option<&'a Path> {
    let map = &scenario.geometry.as_ref()?.value;
    let mut groups = map.spawn_groups.iter();
    let group = groups.find(|group| group.bots.iter().any(|bot| bot == name))?;
    group.path.as_ref().map(|path| &path.value)
}

/// Lets a bot with this name follow a path with its speed instead of its own movement. Its
/// acceleration is so high that its speed stays the same. It flies if it can reach a waypoint in flight.
pub(crate) fn follow(bot: &mut Bot, path: &Path, name: &str) {
    let movement = &mut bot.character.movement;
    movement.speed = path.speed;
    movement.acceleration = PATH_ACCELERATION;
    if Aim::of(&bot.character.hitbox).can_fly() {
        movement.gravity = 0.0;
        movement.friction = 0.0;
        movement.braking_friction = 0.0;
        movement.flight = Some(Flight {
            up_speed: path.speed,
            down_speed: path.speed,
            up_acceleration: PATH_ACCELERATION,
            down_acceleration: PATH_ACCELERATION,
            ..Flight::default()
        });
    }
    let pattern = Pattern {
        name: format!("{name} Path"),
        weight: 1.0,
        ..Pattern::default()
    };
    bot.patterns = vec![Sourced::unsourced(pattern)];
}
