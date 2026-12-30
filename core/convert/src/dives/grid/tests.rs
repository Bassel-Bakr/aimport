//! Tests for the cubes of a cave (docs/porting-followup.md, C-121).

use super::*;
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::Rotation;

/// Builds the grid of a box that is 2000 cm long along each axis.
fn grid() -> Grid {
    CONVERT.load();
    let solid = Solid {
        shape: Shape::Box,
        position: Point::default(),
        rotation: Rotation::default(),
        size: Point::new(2000.0, 2000.0, 2000.0),
        surface: Surface::Wall,
    };
    let map = Map {
        solids: vec![solid],
        ..Map::default()
    };
    Grid::new(&map).expect("it is small enough")
}

/// A step goes to a neighbour, up or down by no more than the steepest way allows, and counts longer near a wall. One that is taken away never comes back.
#[test]
fn steps_are_not_too_steep() {
    let mut grid = grid();
    let room = |place: Point| {
        if place.x > 100.0 {
            Room::None
        } else if place.x > 60.0 {
            Room::Tight
        } else {
            Room::Wide
        }
    };
    let first = grid.number([0, 0, 0], &room).expect("it has room");
    grid.look(first, &room);
    let steepest = CONVERT.dives.steepest;
    for direction in 0..AROUND.len() {
        let steps = grid.steps(first, direction).to_vec();
        assert!(steps.iter().any(|step| step.up > 1), "{direction}");
        for step in steps {
            let way = middle(grid.cube(step.end));
            assert!(slope(way) <= steepest && step.price as f64 + 1.0 >= way.length());
        }
    }
    let [near, far] = [0, 4].map(|direction| {
        let mut steps = grid.steps(first, direction).iter();
        *steps.find(|step| step.up == 0).expect("it is level")
    });
    assert_eq!(near.price, far.price);
    let second = grid.number([1, 0, 0], &room).expect("it has room");
    grid.look(second, &room);
    let mut steps = grid.steps(second, 0).iter();
    let tight = steps.find(|step| step.up == 0).expect("it is level");
    assert!(tight.price > near.price);
    let end = tight.end;
    grid.shut(second, end);
    grid.look(second, &room);
    assert!(grid.steps(second, 0).iter().all(|step| step.end != end));
    assert_eq!(grid.number([3, 0, 0], &room), None);
}
