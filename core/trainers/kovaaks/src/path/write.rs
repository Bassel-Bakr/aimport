//! Writes the paths that bots follow as waypoints, and a spawn point whose bots follow them again and
//! again (docs/porting-followup.md, C-051).
//!
//! A point that lies within 2 cm of the straight line between the points that are kept is left out.
//! So only bends get waypoints.

#[cfg(test)]
mod tests;

use crate::zone::write as zones;
use contracts::model::map::Path;
use geometry::space::Point;
use geometry::space::Rotation;
use geometry::space::thin;
use serde_json::Value;
use serde_json::json;

/// Distance in centimetres from the line between two kept points within which a point is left out.
const TOLERANCE: f64 = 2.0;

/// Team of the bots in a new map.
const BOTS: u32 = 2;

/// Returns the waypoints of a path and the spawn point of its bots, which starts at its first point.
pub(crate) fn objects(path: &Path, group: usize, characters: &str) -> Vec<Value> {
    let points = waypoints(&path.points);
    let names = Vec::from_iter((1..=points.len()).map(|number| format!("Path{group}_{number}")));
    let waypoints = names.iter().zip(&points);
    let waypoints =
        waypoints.map(|(name, point)| zones::waypoint(name, *point, Rotation::default()));
    let mut objects = Vec::from_iter(waypoints);
    objects.push(spawn(points[0], &names.join(","), characters));
    objects
}

/// Returns the points of a closed path that its waypoints need: the first one, and those where it bends.
pub(crate) fn waypoints(points: &[Point]) -> Vec<Point> {
    thin(points, TOLERANCE)
}

/// Builds the spawn point of bots that follow a path along waypoints with these names again and again.
fn spawn(position: Point, path: &str, characters: &str) -> Value {
    let properties = json!([
        {"name": "Name", "value": ""},
        {"name": "TeamMask", "value": BOTS},
        {"name": "Path", "value": path},
        {"name": "LoopingPath", "value": true},
        {"name": "PermittedCharacterProfiles", "value": characters},
        {"name": "Weight", "value": 1.0},
    ]);
    let scale = Point::new(1.0, 1.0, 1.0);
    zones::game_object(
        "SpawnPoint",
        position,
        Rotation::default(),
        scale,
        &properties,
    )
}

