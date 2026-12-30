//! Tracks for tests.

use crate::path::gates::spacing;
use crate::path::track::Track;
use crate::path::ways::even_points;
use contracts::scenario::map::Path;
use geometry::space::Point;

/// Returns a track along points around a path for a body of a radius and a speed.
pub(crate) fn along(corners: Vec<Point>, radius: f64, speed: f64) -> Track {
    let points = even_points(&corners, spacing(radius, speed));
    let path = Path {
        points: corners,
        speed,
        trip: None,
    };
    Track::new(points, radius, &path)
}
