//! Tests for the pieces of solids.

use super::*;

/// Builds a solid that is turned, moved and stretched to a size.
fn solid(shape: Shape, size: [f64; 3]) -> Solid {
    Solid {
        shape,
        position: Point::new(100.0, -200.0, 300.0),
        rotation: Rotation::from_degrees(20.0, 40.0, 70.0),
        size: size.into(),
        surface: Surface::Wall,
    }
}

/// The sides of round bodies are those that the game has, also if the body is much longer than wide or very flat. Each has its corners in the order in
/// which [`Face`] wants them, all others are behind it, and each edge belongs to two sides.
#[test]
fn round_bodies_know_their_sides() {
    for (shape, count) in [
        (Shape::Cylinder, 32 + 2),
        (Shape::Cone, 24 + 1),
        (Shape::Ball, 16 * 32),
        (Shape::Dome(0.9), 2 * 32 + 1),
    ] {
        for size in [
            [100.0, 100.0, 100.0],
            [10.0, 10.0, 5000.0],
            [3000.0, 2000.0, 20.0],
        ] {
            let solid = solid(shape.clone(), size);
            let piece = solid.pieces().pop().expect("it has a piece");
            let faces = piece.faces();
            assert_eq!(faces.len(), count, "{shape:?}");
            let mut edges = Vec::new();
            for face in &faces {
                let farthest = piece.corners.iter().map(|it| it.dot(face.normal));
                let farthest = farthest.fold(f64::MIN, f64::max);
                assert!(
                    (farthest - face.distance).abs() < 1e-6,
                    "{shape:?} {size:?}"
                );
                let next = face.corners.iter().cycle().skip(1);
                edges.extend(face.corners.iter().copied().zip(next.copied()));
            }
            for (from, to) in &edges {
                assert!(edges.contains(&(*to, *from)), "{shape:?}");
            }
        }
    }
}

/// The lid of a dome begins outside at the corners where the plates below it end.
#[test]
fn lids_fit_to_their_domes() {
    let pieces = solid(Shape::Dome(0.9), [1000.0, 1000.0, 500.0]).pieces();
    let (lid, plates) = pieces.split_last().expect("it has pieces");
    assert_eq!(plates.len(), 7 * 32);
    let beside = plates.iter().flat_map(|plate| &plate.corners);
    let is_shared = |corner: &&Point| {
        let mut own = lid.corners.iter();
        own.any(|other| (*other - **corner).length() < 1e-6)
    };
    let shared = beside.filter(is_shared);
    assert_eq!(shared.count(), 2 * 32);
}

/// A box is one by whatever its corners are called, and in any order. A box with one corner elsewhere is none, and neither is anything with fewer or more corners.
#[test]
fn boxes_are_known_by_their_corners() {
    let whole = solid(Shape::Box, [400.0, 300.0, 20.0]);
    let mut corners = whole.bodies().concat();
    corners.rotate_left(3);
    let body = |corners: Vec<Point>| Solid {
        shape: Shape::Convex(corners),
        position: Point::default(),
        rotation: Rotation::default(),
        size: Point::new(1.0, 1.0, 1.0),
        surface: Surface::Wall,
    };
    let found = body(corners.clone()).as_box().expect("it is a box");
    assert_eq!(found.shape, Shape::Box);
    assert!((found.position - whole.position).length() < 1e-6);
    for corner in found.bodies().concat() {
        assert!(corners.iter().any(|it| (*it - corner).length() < 1e-6));
    }
    let mut bent = corners.clone();
    bent[2].z += 5.0;
    assert_eq!(body(bent).as_box(), None);
    assert_eq!(body(corners[1..].to_vec()).as_box(), None);
    assert_eq!(solid(Shape::Cylinder, [100.0; 3]).as_box(), None);
}
