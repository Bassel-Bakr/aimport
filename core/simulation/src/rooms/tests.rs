//! Tests of the walls that a thread keeps.

use super::Rooms;
use crate::samples::map;
use geometry::space::Point;
use physics::PHYSICS;
use std::sync::Arc;

/// Whoever asks for the walls of the same map again gets the same ones, and another map has walls of its own, also if only one of its blocks is a bit larger.
#[test]
fn only_the_same_map_has_the_same_walls() {
    PHYSICS.load();
    let map = map(&[]);
    let first = Rooms::of(&map, &[]);
    assert!(Arc::ptr_eq(&first, &Rooms::of(&map.clone(), &[])));
    let mut other = map.clone();
    other.solids[0].size.x += 0.001;
    let second = Rooms::of(&other, &[]);
    assert!(!Arc::ptr_eq(&first, &second));
    assert!(!Arc::ptr_eq(&first, &Rooms::of(&map, &[None])));
}

/// The walls stop a line where the map has them.
#[test]
fn walls_are_where_the_map_has_them() {
    PHYSICS.load();
    let rooms = Rooms::of(&map(&[]), &[]);
    let (from, down) = (Point::new(0.0, 0.0, 100.0), Point::new(0.0, 0.0, -1.0));
    for walls in [
        rooms.filled(),
        rooms.solid(),
        rooms.screens(),
        rooms.shields(),
    ] {
        let way = walls.way(from, down).expect("there is a floor");
        assert!((way - 100.0).abs() < 1e-9, "{way}");
    }
}
