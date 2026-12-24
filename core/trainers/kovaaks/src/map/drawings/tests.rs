//! Tests for the drawings.

use super::*;

/// Returns a strip of quads in the plane at x 0, each 10 long and 2 high, with its triangles as
/// KovaaKs has them.
fn strip(quads: usize) -> (Vec<Point>, Vec<[usize; 3]>) {
    let ends = (0..=quads).flat_map(|it| [0.0, 2.0].map(|z| Point::new(0.0, 10.0 * it as f64, z)));
    let triangles = (0..quads).flat_map(|it| {
        let a = 2 * it;
        [[a, a + 1, a + 3], [a, a + 3, a + 2]]
    });
    (ends.collect(), triangles.collect())
}

/// Returns the lengths of a solid from the shortest to the longest.
fn sorted_size(solid: &Solid) -> [f64; 3] {
    let mut size = solid.size.axes();
    size.sort_by(f64::total_cmp);
    size.map(|it| (it * 1000.0).round() / 1000.0)
}

/// The quads of a strip become boxes around them, as thick as a drawing and around its plane.
#[test]
fn strips_become_boxes() {
    let (corners, triangles) = strip(3);
    let solids = build(&corners, &triangles, 2.0, Surface::Scenery).unwrap();
    assert_eq!(solids.len(), 3);
    for (index, solid) in solids.iter().enumerate() {
        assert_eq!(solid.shape, Shape::Box);
        assert_eq!(solid.surface, Surface::Scenery);
        assert_eq!(sorted_size(solid), [0.5, 2.0, 10.0]);
        let middle = Point::new(0.0, 10.0 * index as f64 + 5.0, 1.0);
        assert!(
            (solid.position - middle).length() < 1e-9,
            "{:?}",
            solid.position
        );
        let corners = solid.bodies().concat();
        assert!(corners.iter().all(|it| (it.x.abs() - 0.25).abs() < 1e-9));
    }
}

/// A pair shaped like a triangle would get a box twice as large, so its triangles stay, and so
/// does a triangle without a partner.
#[test]
fn triangles_stay_triangles() {
    let corners = [
        [0.0, 0.0],
        [10.0, 0.0],
        [5.0, 4.0],
        [5.0, -0.5],
        [20.0, 0.0],
        [25.0, 3.0],
    ];
    let corners = corners.map(|[y, z]| Point::new(0.0, y, z));
    let triangles = [[0, 1, 2], [1, 0, 3], [4, 5, 1]];
    let solids = build(&corners, &triangles, 1.0, Surface::Wall).unwrap();
    assert_eq!(solids.len(), 3);
    assert!(solids.iter().all(|it| matches!(it.shape, Shape::Convex(_))));
}

/// A mesh whose corners do not lie in one plane is no drawing.
#[test]
fn bodies_are_no_drawings() {
    let corners = [
        [0.0, 0.0, 0.0],
        [10.0, 0.0, 0.0],
        [0.0, 10.0, 0.0],
        [0.0, 0.0, 10.0],
    ];
    let corners = corners.map(Point::from);
    let triangles = [[0, 2, 1], [0, 1, 3], [1, 2, 3], [0, 3, 2]];
    assert_eq!(build(&corners, &triangles, 1.0, Surface::Wall), None);
}
