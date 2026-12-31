//! Tests for the tree of boxes.

use super::*;
use crate::PHYSICS;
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

/// The first body that a line meets is the same one that a look at each of them finds, also if several are equally near. With a limit, it is still that one, or none if it is farther away.
#[test]
fn the_first_one_is_the_same_as_among_all() {
    PHYSICS.load();
    let mut dice = Dice(6);
    let mut rooms = rooms(&mut dice);
    rooms.extend_from_within(100..200);
    let grove = Grove::new(&rooms);
    for round in 0..5000 {
        let mut place = || {
            Point::new(
                dice.span([-6000.0, 6000.0]),
                dice.span([-6000.0, 6000.0]),
                dice.span([-6000.0, 6000.0]),
            )
        };
        let (from, mut way) = (place(), place());
        if round % 5 == 0 {
            (way.x, way.z) = (0.0, 0.0);
        }
        let inverse = Point::from(way.unit().axes().map(f64::recip));
        let line = Line::new(from, inverse);
        let way_to = |body: usize| way_to(rooms[body], from, inverse);
        let meet = |body: usize| Some((way_to(body), ())).filter(|(way, ())| !way.is_nan());
        let mut all = None;
        for body in 0..rooms.len() {
            take(&mut all, body, meet(body));
        }
        let found = grove
            .first(f64::INFINITY, &line, meet)
            .map(|(way, body, ())| (way.to_bits(), body));
        assert_eq!(
            found,
            all.map(|(way, body, ())| (way.to_bits(), body)),
            "round {round}"
        );
        let limit = dice.span([0.0, 6000.0]);
        let near = grove.first(limit, &line, meet);
        let all = all.filter(|(way, ..)| *way <= limit);
        assert_eq!(near, all, "round {round} up to {limit}");
    }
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
        let line = Line::new(from, inverse);
        for (body, room) in rooms.iter().enumerate() {
            let gets_to = way_to(*room, from, inverse) <= length;
            let is_found = grove.any_on(&line, length, |found| {
                found == body && (gets_to || body != 7)
            });
            assert_eq!(is_found, gets_to, "round {round}, body {body}");
        }
    }
}

/// The tree finds something in a box exactly if a look at each body does.
#[test]
fn boxes_without_anything_are_found() {
    PHYSICS.load();
    let mut dice = Dice(8);
    let mut rooms = rooms(&mut dice);
    rooms.remove(7);
    let grove = Grove::new(&rooms);
    let mut count = 0;
    for round in 0..3000 {
        let mut place = |size: f64| {
            Point::new(
                dice.span([-size, size]),
                dice.span([-size, size]),
                dice.span([-size, size]),
            )
        };
        let (middle, half) = (
            place(6000.0),
            Point::from(place(300.0).axes().map(f64::abs)),
        );
        let own = [middle - half, middle + half];
        let touches = |room: &Room| {
            let [low, high] = near(*room).map(Point::axes);
            (0..3).all(|axis| low[axis] <= own[1].axes()[axis] && own[0].axes()[axis] <= high[axis])
        };
        let is_met = rooms.iter().any(touches);
        assert_eq!(grove.any_in(&own), is_met, "round {round}");
        count += usize::from(!is_met);
    }
    assert!(count > 300, "{count} of them are empty");
}
