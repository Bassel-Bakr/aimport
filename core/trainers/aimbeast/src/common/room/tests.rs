//! Tests for the room of a body.

use crate::common::room::Room;
use crate::spawn::hole::box_solid;
use crate::spawn::samples::map;
use geometry::solid::Surface;
use geometry::space::Point;
use physics::obstacles::Obstacles;

/// A body at the side of a wall has the room beside it, even if its middle is a bit inside, but none
/// deeper in it.
#[test]
fn walls_leave_the_room_beside_them() {
    let mut map = map(900.0, &[]);
    let wall = Point::new(100.0, 100.0, 2000.0);
    let place = Point::new(100.0, 0.0, 0.0);
    map.solids.push(box_solid(place, wall, Surface::Wall));
    let room = Room {
        ground: Some(0.0),
        ceiling: Some(900.0),
    };
    for (x, expected) in [(49.0, Some(room)), (50.0005, Some(room)), (60.0, None)] {
        let found = Room::around(&Obstacles::of(&map), Point::new(x, 0.0, 300.0), 50.0);
        assert_eq!(found, expected, "{x}");
    }
}
