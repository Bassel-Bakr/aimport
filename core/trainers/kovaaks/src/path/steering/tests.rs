//! Tests for steering.

use super::*;

/// Builds a bot that flies, a ball of a radius, with a speed and an acceleration, that faces each
/// waypoint at once.
fn ball(radius: f64, speed: f64, acceleration: f64) -> Steering {
    Steering {
        speed,
        acceleration,
        friction: 0.0,
        below: radius,
        reach: 2.0 * radius,
        flies: true,
        climbs: false,
        faces: Facing::Waypoint(100_000.0),
    }
}

/// Returns waypoints about a distance apart along the sides of a loop through corners.
fn along(corners: &[Point], apart: f64) -> Vec<Point> {
    let sides = corners.iter().zip(corners.iter().cycle().skip(1));
    let side = |(one, other): (&Point, &Point)| {
        let (one, other) = (*one, *other);
        let steps = ((other - one).length() / apart).round().max(1.0) as usize;
        (0..steps).map(move |step| one + (other - one) * (step as f64 / steps as f64))
    };
    sides.flat_map(side).collect()
}

/// Returns the corners of a level square with sides of a length.
fn square(side: f64) -> [Point; 4] {
    [
        Point::new(0.0, 0.0, 0.0),
        Point::new(side, 0.0, 0.0),
        Point::new(side, side, 0.0),
        Point::new(0.0, side, 0.0),
    ]
}

/// Returns the distance from a point to the nearest point of a round.
fn nearest(round: &Round, point: Point) -> f64 {
    let distances = round.points.iter().map(|it| (*it - point).length());
    distances.fold(f64::INFINITY, f64::min)
}

/// Plays a loop of waypoints from the first one, without an end of the run.
fn play(steering: Steering, waypoints: &[Point]) -> Round {
    steering.play(waypoints, waypoints[0], None).unwrap()
}

/// A bot that flies heads for each waypoint with the point below its middle, so that the middle stays above a level
/// way.
#[test]
fn flyers_keep_their_middle_above_the_way() {
    let waypoints = along(&square(1000.0), 50.0);
    let round = play(ball(30.0, 500.0, 1e6), &waypoints);
    assert!(nearest(&round, Point::new(500.0, 0.0, 30.0)) < 5.0);
    assert!(
        round
            .points
            .iter()
            .all(|point| (point.z - 30.0).abs() < 1.0)
    );
}

/// A bot heads for the first waypoint beyond its reach, so that a larger one cuts corners more.
#[test]
fn bigger_bots_cut_corners_more() {
    let waypoints = along(&square(1000.0), 20.0);
    let corner = Point::new(1000.0, 0.0, 0.0);
    let cut = |radius| nearest(&play(ball(radius, 500.0, 1e6), &waypoints), corner);
    assert!(cut(2.0) < 10.0, "{}", cut(2.0));
    assert!(cut(50.0) > 20.0, "{}", cut(50.0));
}

/// A bot that climbs with its jump key reaches three times as far, so that it cuts the corner at the top
/// of a climb more than one after a descent.
#[test]
fn climbs_cut_corners_more() {
    let corners = [
        Point::new(0.0, 0.0, 0.0),
        Point::new(1000.0, 0.0, 1000.0),
        Point::new(2000.0, 0.0, 0.0),
        Point::new(1000.0, 0.0, -1000.0),
    ];
    let climber = Steering {
        climbs: true,
        ..ball(20.0, 200.0, 1e6)
    };
    let round = play(climber, &corners);
    let middle = |corner: Point| corner + Point::new(0.0, 0.0, 20.0);
    let [top, side] = [1, 2].map(|index| nearest(&round, middle(corners[index])));
    assert!(top > 1.5 * side, "{top} {side}");
}

/// A bot that walks stays at its height, and reaches a waypoint far below once it is within half
/// its reach on the level.
#[test]
fn walkers_reach_waypoints_on_the_level() {
    let lower = |point: Point| point + Point::new(0.0, 0.0, -500.0);
    let waypoints = Vec::from_iter(along(&square(1000.0), 50.0).into_iter().map(lower));
    let walker = Steering {
        friction: 8.0,
        flies: false,
        ..ball(30.0, 500.0, 1e6)
    };
    let round = walker.play(&waypoints, Point::default(), None).unwrap();
    assert!(round.points.iter().all(|point| point.z == 0.0));
    assert!(nearest(&round, Point::new(500.0, 0.0, 0.0)) < 5.0);
}

/// Half of its reach on the level is enough for a bot that flies, so a high one also comes round.
#[test]
fn high_flyers_come_round() {
    let waypoints = along(&square(1000.0), 50.0);
    let high = Steering {
        below: 100.0,
        ..ball(30.0, 500.0, 1e6)
    };
    let round = high.play(&waypoints, waypoints[0], None).unwrap();
    assert!(nearest(&round, Point::new(500.0, 0.0, 100.0)) < 5.0);
}

/// A bot keeps its speed through gentle turns, and loses it in a turn back.
#[test]
fn turns_back_slow_bots_down() {
    let gentle = play(ball(15.0, 500.0, 1e6), &along(&square(1000.0), 20.0));
    let corners = [
        Point::new(0.0, 0.0, 0.0),
        Point::new(1000.0, 0.0, 0.0),
        Point::new(1000.0, 20.0, 0.0),
        Point::new(0.0, 20.0, 0.0),
    ];
    let back = play(ball(15.0, 500.0, 20_000.0), &corners);
    assert!(gentle.slowest > 0.99 * 500.0, "{}", gentle.slowest);
    assert!(back.slowest < 0.9 * 500.0, "{}", back.slowest);
}

/// A run that ends before the first round is over keeps that round, from the spawn point.
#[test]
fn short_runs_keep_the_first_round() {
    let waypoints = along(&square(1000.0), 50.0);
    let spawn = Point::new(500.0, -300.0, 0.0);
    let steering = ball(30.0, 500.0, 1e6);
    let short = steering.play(&waypoints, spawn, Some(1.0)).unwrap();
    let long = steering.play(&waypoints, spawn, None).unwrap();
    assert_eq!(short.points[0], spawn);
    assert!((long.points[0] - spawn).length() > 100.0);
}
