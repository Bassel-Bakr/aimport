//! Tests for the tracks.

use super::*;
use crate::path::samples::along;
use crate::path::ways::{bent, even_points};
use geometry::maths::Maths;

/// Returns a track around a square with sides of this length.
fn square(side: f64, speed: f64) -> Track {
    let path = Path {
        points: vec![
            Point::new(0.0, 0.0, 0.0),
            Point::new(0.0, side, 0.0),
            Point::new(0.0, side, side),
            Point::new(0.0, 0.0, side),
        ],
        speed,
        trip: None,
    };
    Track::new(even_points(&path.points, spacing(20.0, speed)), 20.0, &path)
}

/// A gate sends the bot on along the next way, and a body touches it when its middle reaches its point
/// on the way there.
#[test]
fn gates_send_bots_on() {
    let track = square(400.0, 800.0);
    let first = track.pads[0];
    let pace = track.paces[0];
    assert!((first.speed - Point::new(0.0, pace, 0.0)).length() < 1e-9);
    assert!((pace - 800.0 * length(&track.points) / 1600.0).abs() < 1e-6 && pace < 800.0);
    assert!(track.touches(0, Point::new(0.0, 0.0, -0.5)));
    assert!(!track.touches(0, Point::new(0.0, 0.0, 0.5)));
}

/// A bot goes round a square at the usual frame rates and stays on its track if it is slow enough to
/// turn at each corner in time. At 1600 cm/s, it turns up to 29 cm late at 60 frames a second, and
/// then misses the next gate.
#[test]
fn only_slow_bots_stay_on_sharp_tracks() {
    assert!(square(400.0, 800.0).holds(None));
    assert!(!square(400.0, 1600.0).holds(None));
}

/// A bot goes to and fro between two gates, although it has fewer of them than the check looks at.
#[test]
fn two_gates_send_bots_back() {
    let path = Path {
        points: vec![Point::default(), Point::new(0.0, 300.0, 0.0)],
        speed: 400.0,
        trip: None,
    };
    let track = bent(&path, 20.0).expect("the gates have room");
    assert_eq!(track.pads.len(), 2);
    assert!(track.holds(None));
}

/// A bot on a ring drifts out at each late turn. Untuned gates lose it at 60 frames a second, and
/// tuned ones keep it on the track.
#[test]
fn tuned_gates_keep_bots_on_curves() {
    let corners = Vec::from_iter((0..24).map(|index| {
        let angle = (f64::from(index) * 15.0).to_radians();
        Point::new(0.0, 400.0 * angle.cosine(), 400.0 * angle.sine())
    }));
    let mut track = along(corners, 55.0, 700.0);
    assert!(!track.holds(None));
    assert!(track.tune(None));
}

/// A gate at a sharp bend sends a bot close to the end of the long way behind it, even if it is tuned.
#[test]
fn tuned_gates_aim_at_the_next_one() {
    let corners = [
        [307.0, 1185.0],
        [611.0, 850.0],
        [851.0, 402.0],
        [967.0, -64.0],
        [952.0, -657.0],
    ];
    let mut corners = Vec::from(corners.map(|[x, y]| Point::new(x, y, 150.0)));
    corners.push(Point::new(813.0, -1117.0, 150.0));
    let path = Path {
        points: corners,
        speed: 850.0,
        trip: None,
    };
    let mut track = bent(&path, 20.0).expect("it bends");
    assert!(track.tune(None));
    let last = track.pads.len() - 1;
    let ends = &track.points[last..];
    let aimed = ends[0] + direction(track.pads[last].speed) * length(ends);
    let beside = (aimed - ends[1]).length();
    assert!(beside < 25.0, "{beside}");
}
