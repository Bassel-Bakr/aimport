//! Tests for the columns of bodies.

use super::super::Obstacles;
use super::*;
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::Rotation;

/// Returns some solids of all sizes that lie about, always the same ones.
fn solids() -> Vec<Solid> {
    let part = |index: usize, step: usize| ((index * step) % 97) as f64 / 97.0;
    let solid = |index: usize| Solid {
        shape: if index.is_multiple_of(3) {
            Shape::Tube(0.5)
        } else {
            Shape::Box
        },
        position: Point::new(part(index, 31), part(index, 57), part(index, 73)) * 6000.0,
        rotation: Rotation::from_degrees(part(index, 11) * 90.0, 0.0, part(index, 23) * 360.0),
        size: Point::new(
            1.0 + part(index, 5),
            1.0 + part(index, 7),
            1.0 + part(index, 13),
        ) * if index.is_multiple_of(10) {
            2000.0
        } else {
            150.0
        },
        surface: Surface::Wall,
    };
    (0..200).map(solid).collect()
}

/// Whoever is near an upright line is in its column, and the others there come in the order of all of them. That also goes for places beside the grid.
#[test]
fn columns_have_all_that_is_near() {
    let solids = solids();
    let still = Still::from(solids.iter().flat_map(Body::all).collect::<Vec<_>>());
    for (x, y) in
        (-10..80).flat_map(|x| (-10..80).map(move |y| (f64::from(x) * 97.0, f64::from(y) * 89.0)))
    {
        for reach in [0.0, 150.0, 1000.0] {
            let is_near = |body: &&Body| {
                x + reach > body.low.x
                    && x - reach < body.high.x
                    && y + reach > body.low.y
                    && y - reach < body.high.y
            };
            let wanted: Vec<_> = still
                .iter()
                .filter(is_near)
                .map(std::ptr::from_ref)
                .collect();
            let found = still.over(Point::new(x, y, 0.0), reach).filter(is_near);
            assert_eq!(
                found.map(std::ptr::from_ref).collect::<Vec<_>>(),
                wanted,
                "{x} {y} {reach}"
            );
        }
    }
}

/// A look down finds the same as one that goes through all bodies.
#[test]
fn columns_change_no_look() {
    let solids = solids();
    let walls = Obstacles::new(&solids);
    let down = Point::new(0.0, 0.0, -1.0);
    let mut found = 0;
    for (x, y) in (0..60).flat_map(|x| {
        (0..60).map(move |y| (f64::from(x) * 131.0 - 500.0, f64::from(y) * 127.0 - 500.0))
    }) {
        let place = Point::new(x, y, 5000.0);
        let inverse = Point::from(down.axes().map(f64::recip));
        let slow = walls
            .bodies
            .still
            .iter()
            .fold(None, |nearest: Option<(f64, Point)>, body| {
                let most = nearest.map_or(f64::INFINITY, |(way, _)| way);
                let hit = (body.way_to_box(place, inverse) <= most)
                    .then(|| body.meet(place, down))
                    .flatten();
                hit.filter(|(way, _)| *way < most).or(nearest)
            });
        assert_eq!(walls.meet(place, down), slow, "{x} {y}");
        found += usize::from(slow.is_some());
    }
    assert!(found > 500, "{found}");
}
