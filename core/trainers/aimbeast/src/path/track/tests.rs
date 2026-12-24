//! Tests for the tracks.

use super::*;
use crate::path::samples::along;
use crate::path::track::Track;
use crate::path::ways::bent;
use crate::path::ways::even_points;
use crate::path::ways::length;
use contracts::model::map::Path;
use geometry::space::Point;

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
        Point::new(0.0, 400.0 * angle.cos(), 400.0 * angle.sin())
    }));
    let mut track = along(corners, 55.0, 700.0);
    assert!(!track.holds(None));
    assert!(track.tune(None));
}
