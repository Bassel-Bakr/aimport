//! Tests for the flat sides of brushes.

use super::*;
use geometry::space::Rotation;
use std::collections::BTreeMap;

/// Domes and half balls have no gap: each edge belongs to two sides, which go along it in both directions. All of their corners are on a ball, on the smaller
/// one inside of it or at the flat ends.
#[test]
fn domes_are_closed() {
    let placement = Placement {
        position: Point::default(),
        rotation: Rotation::default(),
        scale: Point::new(1.0, 1.0, 1.0),
    };
    for (mesh, inner) in [
        ("Dome", 0.9),
        ("QuarterDome", 0.9),
        ("Hemisphere", 1.0),
        ("QuarterHemisphere", 1.0),
    ] {
        let sides = of_mesh(mesh, &placement).expect("its sides are known");
        let key = |corner: &Point| corner.axes().map(|it| (it * 1e6).round() as i64);
        let mut edges = BTreeMap::new();
        for side in &sides {
            let corners: Vec<_> = side.iter().map(key).collect();
            for (index, from) in corners.iter().enumerate() {
                let to = corners[(index + 1) % corners.len()];
                if *from != to {
                    let (edge, step) = if *from < to {
                        ((*from, to), 1)
                    } else {
                        ((to, *from), -1)
                    };
                    *edges.entry(edge).or_insert(0) += step;
                }
            }
        }
        let open: Vec<_> = edges.iter().filter(|(_, sum)| **sum != 0).take(3).collect();
        assert!(open.is_empty(), "{mesh} is open at {open:?}");
        let far = |corner: &Point| corner.length();
        let is_fine = |corner: &Point| {
            [1.0, inner]
                .iter()
                .any(|radius| (far(corner) - radius).abs() < 1e-9)
                || far(corner) < 1e-9
        };
        assert!(sides.iter().flatten().all(is_fine), "{mesh}");
    }
}
