//! Tests for the bent meshes.

use super::*;
use contracts::model::map::Map;
use geometry::mesh::Placement;
use geometry::solid::Surface;
use geometry::space::Point;
use geometry::space::Rotation;
use physics::obstacles::Obstacles;

/// Returns the heights between which a mesh with a length of 100 is at a place, as shares of it.
fn heights(mesh: &str, x: f64, y: f64) -> Vec<[f64; 2]> {
    let brush = Placement {
        position: Point::default(),
        rotation: Rotation::default(),
        scale: Point::new(100.0, 100.0, 100.0),
    };
    let parts = parts(mesh).expect("the mesh is known");
    let map = Map {
        solids: parts
            .iter()
            .map(|part| part.place(&brush, Surface::Wall))
            .collect(),
        ..Map::default()
    };
    let column = Obstacles::of(&map).column(100.0 * x, 100.0 * y);
    let found = column.iter().map(|it| [it.min, it.max]);
    found
        .map(|ends| ends.map(|it| (it / 10.0).round() / 10.0))
        .collect()
}

/// Returns the highest point of a mesh at a place, as a share of its length.
fn top(mesh: &str, x: f64, y: f64) -> Option<f64> {
    let heights = heights(mesh, x, y).into_iter();
    heights.map(|[_, top]| top).reduce(f64::max)
}

/// Pipes start forward from their origin and turn to the right.
#[test]
fn pipes_turn_right() {
    assert_eq!(heights("Pipe90", 0.02, 0.0), [[-0.1, 0.1]]);
    assert_eq!(heights("Pipe90", 0.5, 0.48), [[-0.1, 0.1]]);
    assert_eq!(heights("Pipe90", 0.5, 0.52).len(), 0);
    assert_eq!(heights("Pipe90", 0.0, 0.5).len(), 0);
    assert_eq!(heights("Pipe180", 0.02, 1.0), [[-0.1, 0.1]]);
    assert_eq!(heights("Pipe180", 0.49, 0.5), [[-0.1, 0.1]]);
}

/// Trims are high at one side, which is inside of the corner or outside of it.
#[test]
fn trims_are_high_at_one_side() {
    assert_eq!(top("Trim90In", 0.02, 0.1), Some(0.5));
    assert_eq!(top("Trim90In", 0.02, 0.49), Some(0.3));
    assert_eq!(top("Trim90Out", 0.02, 0.4), Some(0.5));
    assert_eq!(top("Trim90Out", 0.02, 0.01), Some(0.3));
    assert_eq!(top("Trim90Out", 0.6, 0.98), Some(0.5));
    assert_eq!(top("Trim90In", 0.2, 0.8), None);
}

/// The first step of the spiral staircase points back, and the next ones go over to the right.
#[test]
fn stairs_go_around() {
    let first = heights("StairsSpiral", -0.4, 0.0);
    assert_eq!(first[0], [0.0, 0.0]);
    assert_eq!(heights("StairsSpiral", 0.4, 0.0), [[0.5, 0.5]]);
    assert_eq!(heights("StairsSpiral", 0.0, 0.4)[0], [0.2, 0.3]);
    assert_eq!(heights("StairsSpiral", 0.0, 0.0), [[0.0, 1.0]]);
    assert_eq!(parts("SomethingElse"), None);
}
