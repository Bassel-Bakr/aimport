//! Tests for where a player can walk (docs/porting-followup.md, C-120).

use super::*;
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::Rotation;

/// Builds a box from its middle and its size.
fn solid(place: [f64; 3], size: [f64; 3]) -> Solid {
    Solid {
        shape: Shape::Box,
        position: Point::from(place),
        rotation: Rotation::default(),
        size: Point::from(size),
        surface: Surface::Wall,
    }
}

/// Floods a map from its middle for a body that is 40 wide and 60 high, with some bodies in the way, and tells which places it gets to.
fn reached(solids: Vec<Solid>, closed: &[(Point, f64)], places: &[[f64; 3]]) -> Vec<bool> {
    CONVERT.load();
    let map = Map {
        solids,
        ..Map::default()
    };
    let mut ground = Ground {
        map: &map,
        obstacles: Obstacles::of(&map),
        wide: 20.0,
        height: 60.0,
        step: 30.0,
        rooms: BTreeMap::new(),
        fits: BTreeMap::new(),
    };
    let reach = ground.flood(&[Point::new(0.0, 0.0, 30.0)], closed);
    let far = |place: &[f64; 3]| {
        let place = Point::from(*place);
        let near = reach.nearest(place).map(|cell| reach.middle(cell));
        near.is_some_and(|near| (near - place).length() < 40.0)
    };
    places.iter().map(far).collect()
}

/// A body gets up a step that is low enough and down from it, but not through a wall without any thickness, or through a gap that is narrower than it.
#[test]
fn bodies_walk_where_they_fit() {
    let floor = solid([0.0, 0.0, -50.0], [1000.0, 1000.0, 100.0]);
    let step = |height: f64| solid([300.0, 0.0, height / 2.0], [200.0, 1000.0, height]);
    let up = |height: f64| [[300.0, 0.0, height + 30.0]];
    assert_eq!(
        reached(vec![floor.clone(), step(25.0)], &[], &up(25.0)),
        [true]
    );
    assert_eq!(
        reached(vec![floor.clone(), step(45.0)], &[], &up(45.0)),
        [false]
    );
    let beyond = [[300.0, 0.0, 30.0]];
    let plate = solid([200.0, 0.0, 100.0], [0.0, 1000.0, 200.0]);
    assert_eq!(reached(vec![floor.clone(), plate], &[], &beyond), [false]);
    let halves = |gap: f64| {
        let long = 500.0 - gap / 2.0;
        [-1.0, 1.0].map(|side| {
            let y = side * (gap / 2.0 + long / 2.0);
            solid([200.0, y, 100.0], [10.0, long, 200.0])
        })
    };
    for (gap, expected) in [(80.0, true), (25.0, false)] {
        let solids = [vec![floor.clone()], halves(gap).to_vec()].concat();
        assert_eq!(reached(solids.clone(), &[], &beyond), [expected], "{gap}");
        let door = (Point::new(200.0, 0.0, 30.0), 30.0);
        assert_eq!(reached(solids, &[door], &beyond), [false], "{gap}");
    }
}
