//! Tests for the hops.

use super::*;
use crate::AIMBEAST;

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
        trip: None,
    };
    let found = points(&path, hop_time(&path));
    assert_eq!(found.len(), 10);
    assert_eq!(found[0], Point::new(0.0, 0.0, 0.0));
    assert_eq!(found[3], Point::new(0.0, 100.0, 20.0));
    assert_eq!(found[9], Point::new(0.0, 0.0, 40.0));
}

/// A bot that somebody has played hops along its own way, with its own speed and only once.
#[test]
fn trips_are_followed_once() {
    let trip = Trip {
        places: vec![
            Point::new(0.0, 0.0, 0.0),
            Point::new(10.0, 0.0, 0.0),
            Point::new(30.0, 0.0, 0.0),
        ],
        step: 0.08,
    };
    let found: Vec<_> = places(&trip, 0.04).iter().map(|place| place.x).collect();
    assert_eq!(found, [0.0, 5.0, 10.0, 20.0, 30.0, 30.0]);
}

/// A path that would need more than 5000 points gets hops of more checks.
#[test]
fn long_paths_hop_farther() {
    let path = Path {
        points: vec![Point::new(0.0, 0.0, 0.0), Point::new(0.0, 150_000.0, 0.0)],
        speed: 1000.0,
        trip: None,
    };
    assert_eq!(hop_time(&path), 2.0 * AIMBEAST.path_hops.hop);
    assert!(points(&path, hop_time(&path)).len() <= AIMBEAST.path_hops.most);
}

/// Returns the time from one hop to the next at a frame rate. The game takes the time of each frame from a life, and brings the next bot in the frame in which nothing is left
/// (`OnBotDisabled` in `AI_Spawner_Manager`, 10413).
fn played(hop: f64, rate: f64) -> f64 {
    ((hop - AIMBEAST.path_hops.early) * rate).ceil() / rate
}

/// A bot hops along its path in the right time at the usual frame rates, and nearly so at others.
#[test]
fn hops_take_the_same_time_at_every_frame_rate() {
    for hop in [1.0, 2.0].map(|times| times * AIMBEAST.path_hops.hop) {
        for rate in [120.0, 144.0, 240.0, 360.0, 480.0, 960.0] {
            let time = played(hop, rate);
            assert!((time - hop).abs() < 1e-9, "{hop} at {rate}: {time}");
        }
        for rate in [165.0, 280.0, 500.0, 1000.0, 2300.0, 4000.0] {
            let time = played(hop, rate);
            assert!((time - hop).abs() < 0.04 * hop, "{hop} at {rate}: {time}");
        }
    }
}
