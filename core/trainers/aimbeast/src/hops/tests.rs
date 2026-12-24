//! Tests for the hops.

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
