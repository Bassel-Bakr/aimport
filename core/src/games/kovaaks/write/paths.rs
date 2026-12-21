//! Writes the paths that bots follow as waypoints, and a spawn point whose bots follow them again and
//! again (docs/porting-followup.md, C-051).
//!
//! A point that lies within 2 cm of the straight line between the points that are kept is left out
//! (Douglas–Peucker): the first point and the last one of a stretch stay, and of the points between,
//! the one farthest from their line stays if it is farther than that, and splits the stretch in two.
//! So only bends get waypoints.

use serde_json::{Value, json};

use super::zones;
use crate::model::map::Path;
use crate::model::space::{Point, Rotation};

/// Distance in centimetres from the line between two kept points within which a point is left out.
const TOLERANCE: f64 = 2.0;

/// Team of the bots in a new map.
const BOTS: u32 = 2;

/// Returns the waypoints of a path and the spawn point of its bots, which starts at its first point.
pub(super) fn objects(path: &Path, group: usize, characters: &str) -> Vec<Value> {
    let points = thin(&path.points);
    let names = Vec::from_iter((1..=points.len()).map(|number| format!("Path{group}_{number}")));
    let waypoints = names.iter().zip(&points);
    let waypoints =
        waypoints.map(|(name, point)| zones::waypoint(name, *point, Rotation::default()));
    let mut objects = Vec::from_iter(waypoints);
    objects.push(spawn(points[0], &names.join(","), characters));
    objects
}

/// Returns the points of a closed path that its waypoints need: the first one, and those where it
/// bends.
pub(super) fn thin(points: &[Point]) -> Vec<Point> {
    let Some(&first) = points.first() else {
        return Vec::new();
    };
    let mut closed = points.to_vec();
    closed.push(first);
    let last = closed.len() - 1;
    let mut kept = vec![false; closed.len()];
    kept[0] = true;
    kept[last] = true;
    keep_bends(&closed, 0, last, &mut kept);
    let found = closed.into_iter().zip(kept).take(last);
    found
        .filter(|(_, is_kept)| *is_kept)
        .map(|(point, _)| point)
        .collect()
}

/// Marks the points between two kept ones that stay.
fn keep_bends(points: &[Point], first: usize, last: usize, kept: &mut [bool]) {
    let between = (first + 1..last)
        .map(|index| (index, off_line(points[index], points[first], points[last])));
    let Some((farthest, distance)) = between.max_by(|one, other| one.1.total_cmp(&other.1)) else {
        return;
    };
    if distance > TOLERANCE {
        kept[farthest] = true;
        keep_bends(points, first, farthest, kept);
        keep_bends(points, farthest, last, kept);
    }
}

/// Returns the distance of a point from the stretch between two others.
fn off_line(point: Point, start: Point, end: Point) -> f64 {
    let way = end - start;
    let length = way.dot(way);
    let share = if length > 0.0 {
        ((point - start).dot(way) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (point - (start + way * share)).length()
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

/// Tests for the paths of a new map.
#[cfg(test)]
mod tests {
    use super::*;

    /// Points on straight stretches are left out, and corners stay.
    #[test]
    fn only_bends_get_waypoints() {
        let side = |index: f64| {
            [
                Point::new(0.0, index * 10.0, 0.0),
                Point::new(0.0, 100.0, index * 10.0),
            ]
        };
        let mut points = Vec::new();
        for index in 0..10 {
            points.push(side(f64::from(index))[0]);
        }
        for index in 0..10 {
            points.push(side(f64::from(index))[1]);
        }
        points.push(Point::new(0.0, 50.0, 51.0));
        let found = thin(&points);
        let expected = [
            Point::new(0.0, 0.0, 0.0),
            Point::new(0.0, 100.0, 0.0),
            Point::new(0.0, 100.0, 90.0),
        ];
        assert_eq!(found[..3], expected);
        assert_eq!(found.len(), 4);
    }

    /// A point just off a straight stretch is left out.
    #[test]
    fn small_bends_are_left_out() {
        let points = [
            Point::new(0.0, 0.0, 0.0),
            Point::new(0.0, 50.0, 1.0),
            Point::new(0.0, 100.0, 0.0),
            Point::new(0.0, 100.0, 100.0),
        ];
        assert_eq!(thin(&points).len(), 3);
    }
}
