//! Tests for the points where gates stand.

use super::*;
use crate::AIMBEAST;
use crate::path::samples::along;

/// Points are equally far apart, and the last one is the first again.
#[test]
fn points_are_even() {
    let points = even_points(
        &[Point::new(0.0, 0.0, 0.0), Point::new(0.0, 100.0, 0.0)],
        40.0,
    );
    assert_eq!(points.len(), 6);
    assert_eq!(points[5], points[0]);
    assert!((points[1].y - 200.0 / 5.0).abs() < 1e-9);
}

/// A path with narrow corners, whose legs come close to each other there, needs gates only at its corners, and the bot
/// goes round it with three late turns or more a second. Evenly spread gates are too close to each other there.
#[test]
fn narrow_corners_need_few_gates() {
    let mut corners = Vec::from_iter((0..8).map(|index: u32| {
        let height = if index.is_multiple_of(2) { 0.0 } else { 350.0 };
        Point::new(500.0, 60.0 * f64::from(index), height)
    }));
    corners.push(Point::new(500.0, 480.0, 500.0));
    corners.push(Point::new(500.0, -60.0, 500.0));
    let rounded = corners.iter().flat_map(|corner| {
        let side = Point::new(0.0, if corner.z < 500.0 { 6.0 } else { 0.0 }, 0.0);
        [*corner - side, *corner + side]
    });
    let path = Path {
        points: rounded.collect(),
        speed: 272.0,
        trip: None,
    };
    let mut track = bent(&path, 8.0).expect("the gates have room");
    assert_eq!(track.pads.len(), corners.len());
    assert!(
        (AIMBEAST.path_ways.straight..AIMBEAST.path_ways.beside).contains(&track.beside),
        "{}",
        track.beside
    );
    assert!(track.tune(Some(45.0)));
    assert!(!along(corners, 8.0, 272.0).keeps_apart());
}
