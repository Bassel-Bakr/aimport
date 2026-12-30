//! Tests for doors that are as wide as their doorways (docs/porting-followup.md, C-120).

use super::*;
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::Rotation;

/// Returns a door from its middle and its sizes.
fn bar(place: [f64; 3], size: [f64; 3]) -> Bar {
    let [place, size] = [place, size].map(Point::from);
    [place - size * 0.5, place + size * 0.5]
}

/// Two doors with a gap that is too narrow for the player become one, which also goes on to the walls beside them. Where the player gets through, nothing changes.
#[test]
fn doors_fill_the_gaps_where_nobody_fits() {
    let wall = |x: f64| Solid {
        shape: Shape::Box,
        position: Point::new(x, 0.0, 50.0),
        rotation: Rotation::default(),
        size: Point::new(20.0, 100.0, 100.0),
        surface: Surface::Wall,
    };
    let walls = [wall(-110.0), wall(110.0)];
    let obstacles = Obstacles::new(&walls);
    let size = [70.0, 40.0, 100.0];
    let doors = || [-45.0, 45.0].map(|x| bar([x, 0.0, 50.0], size)).to_vec();
    let whole = bar([0.0, 0.0, 50.0], [200.0, 40.0, 100.0]);
    assert_eq!(filled(doors(), &obstacles, 25.0), [whole]);
    let joined = bar([0.0, 0.0, 50.0], [160.0, 40.0, 100.0]);
    assert_eq!(filled(doors(), &Obstacles::default(), 25.0), [joined]);
    assert_eq!(filled(doors(), &obstacles, 15.0), doors());
}

/// Doors behind each other stay apart, also if one of them is a little to the side.
#[test]
fn doors_that_are_not_side_by_side_stay_apart() {
    let doors = vec![
        bar([0.0, 0.0, 50.0], [70.0, 40.0, 100.0]),
        bar([80.0, 60.0, 50.0], [70.0, 40.0, 100.0]),
    ];
    assert_eq!(filled(doors.clone(), &Obstacles::default(), 25.0), doors);
}
