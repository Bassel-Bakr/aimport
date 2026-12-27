//! Tests for the bodies.

use super::*;
use crate::KOVAAKS;

/// Returns the corners of a box from 0 that is turned around the upright axis, and its triangles
/// after this many other corners.
fn turned_box(size: Point, turn: f64, before: usize) -> (Vec<Point>, Triangles) {
    let turn = Rotation::from_degrees(0.0, 0.0, turn);
    let corners = (0..8).map(|index| {
        let share = |bit: usize| (index >> bit & 1) as f64;
        turn.apply(size.scaled(Point::new(share(0), share(1), share(2))))
    });
    let quads = [
        [0, 1, 3, 2],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 3, 7, 6],
        [0, 2, 6, 4],
        [1, 3, 7, 5],
    ];
    let triangles = quads.into_iter().flat_map(|quad| {
        let [a, b, c, d] = quad.map(|it| it + before);
        [[a, b, c], [a, c, d]]
    });
    (corners.collect(), triangles.collect())
}

/// Each part gets a box of its own, which is turned like it and just as large.
#[test]
fn parts_become_boxes() {
    let sizes = [Point::new(10.0, 4.0, 1.0), Point::new(3.0, 20.0, 2.0)];
    let (mut corners, mut triangles) = turned_box(sizes[0], 30.0, 0);
    let (other, more) = turned_box(sizes[1], -10.0, corners.len());
    corners.extend(other.iter().map(|it| *it + Point::new(100.0, 0.0, 0.0)));
    triangles.extend(more);
    let solids = build(&corners, &triangles, 1.0, Surface::Scenery);
    assert_eq!(solids.len(), 2);
    for (solid, own) in solids.iter().zip(corners.chunks(8)) {
        assert_eq!(solid.shape, Shape::Box);
        assert_eq!(solid.surface, Surface::Scenery);
        let built = solid.bodies().concat();
        let is_there = |it: &Point| built.iter().any(|other| (*other - *it).length() < 1e-6);
        assert!(own.iter().all(is_there), "{solid:?}");
    }
}

/// A part with many corners is cut into slices, so its boxes follow its shape.
#[test]
fn large_parts_are_cut() {
    let ring = |step: usize| {
        let height = if step < 10 { 1.0 } else { 9.0 };
        [0.0, height].map(|z| Point::new(step as f64 * 10.0, 0.0, z))
    };
    let corners: Vec<_> = (0..=20).flat_map(ring).collect();
    let quads = (0..20).flat_map(|it| {
        let a = 2 * it;
        [[a, a + 1, a + 3], [a, a + 3, a + 2]]
    });
    let solids = build(&corners, &quads.collect::<Vec<_>>(), 1.0, Surface::Scenery);
    assert_eq!(solids.len(), KOVAAKS.map_bodies.slices);
    let height = |solid: &Solid| {
        let (low, high) = bounds(&solid.bodies().concat());
        (high - low).z.round()
    };
    assert_eq!(height(&solids[0]), 1.0);
    assert_eq!(height(&solids[7]), 9.0);
}
