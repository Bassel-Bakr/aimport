//! Tests for the tree of boxes.

use super::*;
use crate::heights::dice::Dice;
use crate::obstacles::way_to;

/// Returns many boxes of all sizes, one of which has no numbers.
fn rooms(dice: &mut Dice) -> Vec<Room> {
    let mut place = |size: f64| {
        Point::new(
            dice.span([-size, size]),
            dice.span([-size, size]),
            dice.span([-size, size]),
        )
    };
    let mut all: Vec<Room> = (0..400)
        .map(|index| {
            let (middle, half) = (
                place(5000.0),
                place(if index % 9 == 0 { 2000.0 } else { 200.0 }),
            );
            let half = Point::from(half.axes().map(f64::abs));
            [middle - half, middle + half]
        })
        .collect();
    all[7] = [Point::new(f64::NAN, 0.0, 0.0); 2];
    all
}

/// The tree finds exactly those bodies that a look at each of them finds, for lines in all directions and also along an axis.
#[test]
fn the_tree_leaves_nothing_out() {
    PHYSICS.load();
    let mut dice = Dice(5);
    let rooms = rooms(&mut dice);
    let grove = Grove::new(&rooms);
    for round in 0..2000 {
        let mut place = || {
            Point::new(
                dice.span([-6000.0, 6000.0]),
                dice.span([-6000.0, 6000.0]),
                dice.span([-6000.0, 6000.0]),
            )
        };
        let (from, mut way) = (place(), place());
        if round % 5 == 0 {
            (way.x, way.y) = (0.0, 0.0);
        }
        let (length, inverse) = (way.length(), Point::from(way.unit().axes().map(f64::recip)));
        let gets_to = |room: &Room| way_to(*room, from, inverse) <= length;
        for (body, room) in rooms.iter().enumerate() {
            let is_found = grove.any(gets_to, |found| found == body && gets_to(room));
            assert_eq!(is_found, gets_to(room), "round {round}, body {body}");
        }
    }
}
