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
    assert!(points(&path, hop_time(&path)).len() <= AIMBEAST.path_hops.most);
}

/// Returns the mean time from one hop to the next at a frame rate. The game takes the time of each frame from a life and
/// ends it once nothing is left, before it looks whether its timer for the spawns is due.
fn played(hop: f64, rate: f64) -> f64 {
    let (frame, life) = (1.0 / rate, hop - AIMBEAST.path_hops.early);
    let (mut left, mut checks) = (0.0, 0.0);
    let mut spawns = Vec::new();
    for time in (1..(20.0 * rate) as usize).map(|count| count as f64 * frame) {
        left -= frame;
        let due = (time / AIMBEAST.path_hops.check).floor();
        if due > checks && left <= 0.0 {
            left = life;
            spawns.push(time);
        }
        checks = due;
    }
    (spawns[spawns.len() - 1] - spawns[0]) / (spawns.len() - 1) as f64
}

/// A bot hops along its path equally fast at every frame rate from 144 to 4,000, and nearly so at lower ones.
#[test]
fn hops_take_the_same_time_at_every_frame_rate() {
    for hop in [0.04, 0.06] {
        for rate in [
            144.0, 165.0, 240.0, 280.0, 360.0, 500.0, 1000.0, 2300.0, 4000.0,
        ] {
            let time = played(hop, rate);
            assert!((time - hop).abs() < 0.0005, "{hop} at {rate}: {time}");
        }
        for rate in [75.0, 90.0, 100.0, 120.0] {
            let time = played(hop, rate);
            assert!((time - hop).abs() < 0.1 * hop, "{hop} at {rate}: {time}");
        }
    }
}
