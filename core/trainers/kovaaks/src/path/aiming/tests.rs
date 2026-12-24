//! Tests for the places of waypoints.

use super::*;
use crate::path::steering::{Facing, Steering};
use geometry::space::off_line;

/// Returns how far a bot with this body goes beside a closed path at most, once it has come round.
fn farthest(aim: Aim, points: &[Point]) -> f64 {
    let steering = Steering {
        speed: 500.0,
        acceleration: 1_000_000.0,
        friction: 8.0,
        below: aim.below,
        reach: aim.reach,
        flies: aim.can_fly(),
        faces: Facing::Waypoint(100_000.0),
    };
    let round = steering.play(&aim.waypoints(points), points[0], None);
    let round = round.expect("the bot comes round").points;
    let there = round.iter().map(|place| beside(*place, points));
    let back = points.iter().map(|point| beside(*point, &round));
    there.chain(back).fold(0.0, f64::max)
}

/// Returns how far a place is from a closed path.
fn beside(place: Point, path: &[Point]) -> f64 {
    let ends = path.iter().zip(path.iter().cycle().skip(1));
    let distances = ends.map(|(one, other)| off_line(place, *one, *other));
    distances.fold(f64::INFINITY, f64::min)
}

/// Returns an upright circle in front of the player.
fn circle(count: usize, radius: f64) -> Vec<Point> {
    let angles = (0..count).map(|index| index as f64 / count as f64 * std::f64::consts::TAU);
    let points =
        angles.map(|angle| Point::new(900.0, angle.cos() * radius, 500.0 + angle.sin() * radius));
    points.collect()
}

/// A ball turns at the corners of its path, up and down too, although it arrives early.
#[test]
fn balls_follow_their_path() {
    let aim = Aim {
        below: 30.0,
        reach: 60.0,
    };
    let corners = [[0.0, 0.0], [300.0, 0.0], [300.0, 200.0], [40.0, 180.0]];
    let corners = corners.map(|[y, z]| Point::new(900.0, y, 300.0 + z));
    assert!(farthest(aim, &corners) < 3.0);
    for count in [12, 60] {
        let off = farthest(aim, &circle(count, 200.0));
        assert!(off < 3.0, "{count}: {off}");
    }
}

/// A way just below or above the limit for climbing moves away from it.
#[test]
fn ways_avoid_the_limit() {
    for (rise, is_steeper) in [(29.8, false), (30.2, true)] {
        let end = Point::new(0.0, 100.0, 100.0 * f64::to_radians(rise).tan());
        let angle = pitch(away(Point::default(), end));
        let wanted = if is_steeper { 31.0 } else { 29.0 };
        assert!((angle - wanted).abs() < 1e-9, "{rise}: {angle}");
    }
    let level = Point::new(0.0, 100.0, 0.0);
    assert_eq!(away(Point::default(), level), level);
}

/// A body that is too high to fly to a waypoint walks to it, at one height.
#[test]
fn high_bodies_walk() {
    let aim = Aim {
        below: 90.0,
        reach: 60.0,
    };
    assert!(!aim.can_fly());
    let square = [[0.0, 0.0], [0.0, 300.0], [250.0, 300.0], [250.0, 0.0]];
    let square = square.map(|[x, y]| Point::new(900.0 + x, y, 90.0));
    assert!(farthest(aim, &square) < 3.0);
    let jumps = [0.0, 40.0, 0.0].map(|z| Point::new(900.0, z * 5.0, 90.0 + z));
    let heights = aim.waypoints(&jumps);
    assert!(heights.iter().all(|point| point.z == 0.0), "{heights:?}");
}
