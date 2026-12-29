//! Tests for the places of waypoints.

use super::*;
use crate::KOVAAKS;
use crate::path::steering::{Facing, Steering};
use contracts::scenario::profiles::Head;
use geometry::maths::Maths;
use geometry::space::off_line;

/// Returns how far a bot with this body goes beside a closed path at most, once it has come round.
fn farthest(aim: Aim, points: &[Point], speed: f64) -> f64 {
    let steering = Steering {
        speed,
        acceleration: 1_000_000.0,
        friction: 8.0,
        below: aim.below,
        reach: aim.reach,
        flies: true,
        climbs: false,
        faces: Facing::Waypoint(100_000.0),
    };
    let round = steering.play(&aim.waypoints(points, speed), points[0], None);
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
    let points = angles.map(|angle| {
        Point::new(
            900.0,
            angle.cosine() * radius,
            500.0 + angle.sine() * radius,
        )
    });
    points.collect()
}

/// A ball turns at the corners of its path, up and down too, although it arrives early. The game looks ten times a second
/// whether it has arrived, so it is off by about half of the way that it goes until then.
#[test]
fn balls_follow_their_path() {
    let aim = Aim {
        below: 30.0,
        reach: 60.0,
    };
    for speed in [200.0, 300.0, 500.0, 800.0] {
        let step = speed * KOVAAKS.path_steering.check;
        for (count, radius) in [(12, 200.0), (60, 200.0), (24, 500.0)] {
            let off = farthest(aim, &circle(count, radius), speed);
            assert!(off < 5.0 + 0.6 * step, "{count}, {radius}, {speed}: {off}");
        }
    }
}

/// The point below the middle is where `FUN_141066280` of 3.9.16 puts it, seen from the middle of the body without its head:
/// half the radius of a ball lower, half the height of another body, and half of what a head adds.
#[test]
fn points_below_match_the_game() {
    let head = |radius, gap: f64| Head {
        radius,
        offset: gap + radius,
    };
    for (shape, radius, height, head, below) in [
        (Shape::Sphere, 64.9, 129.8, None, 32.45),
        (Shape::Cylinder, 30.0, 180.0, None, 90.0),
        (Shape::Box, 30.0, 180.0, None, 90.0),
        (Shape::Cylinder, 30.0, 180.0, Some(head(20.0, 5.0)), 112.5),
    ] {
        let aim = Aim::of(&Hitbox {
            shape,
            radius,
            height,
            head,
            only_headshots: false,
        });
        let expected = Aim {
            below,
            reach: 2.0 * radius,
        };
        assert_eq!(aim, expected, "{shape:?}");
    }
}

/// High bodies fly along a level path, and stay at its height.
#[test]
fn high_bodies_fly() {
    let aim = Aim {
        below: 90.0,
        reach: 60.0,
    };
    let square = [[0.0, 0.0], [0.0, 600.0], [600.0, 600.0], [600.0, 0.0]];
    let square = square.map(|[x, y]| Point::new(900.0 + x, y, 90.0));
    assert!(farthest(aim, &square, 500.0) < 5.0);
}

/// A way straight up leans to where the path goes on.
#[test]
fn ways_are_not_too_steep() {
    let [low, high] = [0.0, 300.0].map(|z| Point::new(0.0, 0.0, z));
    let next = Point::new(0.0, 200.0, 300.0);
    let moved = aside(low, high, next);
    assert!(
        (pitch(moved) - KOVAAKS.path_aiming.steepest).abs() < 1e-9,
        "{moved:?}"
    );
    assert!(moved.y > 0.0 && moved.x.abs() < 1e-9, "{moved:?}");
    assert_eq!(aside(low, next, high), next);
}

/// Points that a bot passes between two looks of the game are left out, also at the end of the loop.
#[test]
fn close_points_are_left_out() {
    let points = [0.0, 10.0, 60.0, 100.0, 170.0].map(|y| Point::new(0.0, y, 0.0));
    let kept = apart(&points, 50.0);
    assert_eq!(kept, [points[0], points[2], points[4]]);
    let round = [points[0], points[2], points[1]];
    assert_eq!(apart(&round, 50.0), [points[0], points[2]]);
}
