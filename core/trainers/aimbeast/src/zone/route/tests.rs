//! Tests for the way along which teleporters lead a player (docs/porting-followup.md, C-041).

use super::*;
use crate::common::blocks::Block;
use crate::common::portals::{EXIT, SOCKET};

/// Builds a bend with the speed in a direction, whose time nobody knows.
fn bend(place: [f64; 3], way: [f64; 3], speed: f64) -> Bend {
    Bend {
        place: Point::from(place),
        speed: Point::from(way).unit() * speed,
        time: 0.0,
    }
}

/// A launch pad begins a way. The first teleporter of a bend begins to touch the body when its eyes are there, not 1 cm before, and the way out of the second one puts the body at the same place, turned to the next bend.
#[test]
fn teleporters_turn_the_player_at_the_bends() {
    let course = [
        bend([0.0, 0.0, 0.0], [800.0, 300.0, 100.0], 1100.0),
        bend([800.0, 300.0, 100.0], [-1600.0, 100.0, 200.0], 1100.0),
        bend([-800.0, 400.0, 300.0], [0.0, 0.0, 1.0], 1100.0),
    ];
    let route = Route::along(&course, |eyes| eyes);
    assert_eq!((route.pads.len(), route.portals.len()), (2, 4));
    assert!((route.pads[0].speed - course[0].speed).length() < 1e-6);
    let bodies = &AIMBEAST.common_bodies;
    let straight = Point::new(0.0, 0.0, bodies.half_player - bodies.player_radius);
    let start = course[0].place - Point::new(0.0, 0.0, bodies.eye_height);
    let body = [start - straight, start + straight];
    let first = gap(&[route.pads[0].block.position], &body).length();
    assert!(first < 0.6 * bodies.player_radius, "{first}");
    for (index, pair) in route.portals.as_chunks::<2>().0.iter().enumerate() {
        let [into, out] = pair;
        assert_eq!((&into.outs, &out.outs), (&vec![2 * index + 1], &vec![]));
        let place = course[index + 1].place - Point::new(0.0, 0.0, bodies.eye_height);
        let way = course[index].speed.unit();
        let spot = into.block.position;
        let far = |middle: Point| {
            let body = [middle - straight, middle + straight];
            gap(&[spot], &body).length() - bodies.player_radius
        };
        assert!(far(place).abs() < 1.5, "{}", far(place));
        assert!(far(place - way * 4.0) > 0.0);
        let Block {
            position,
            rotation,
            scale,
            ..
        } = out.block;
        let there = position + rotation.apply(SOCKET.scaled(scale) + EXIT);
        assert!((there - place).length() < 1e-6);
        let [ahead, ..] = rotation.axes();
        assert!((ahead - course[index + 1].speed.unit()).length() < 1e-6);
    }
}

/// Behind its last bend, a way goes on to the wall and from there back to its second bend, so that it never ends. It comes back by the same way, so there is no room for a launch pad.
#[test]
fn ways_begin_again_at_the_next_wall() {
    let course = [
        bend([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 900.0),
        bend([1000.0, 0.0, 0.0], [0.0, 1.0, 0.0], 900.0),
    ];
    let room = |eyes: Point| Point::new(eyes.x, eyes.y.min(400.0), eyes.z);
    let last = back(&course, room).expect("there is a wall");
    assert!((last.place - Point::new(1000.0, 400.0, 0.0)).length() < 1.5);
    assert!((last.speed - Point::new(0.0, -900.0, 0.0)).length() < 1e-6);
    let route = Route::along(&course, room);
    assert_eq!((route.pads.len(), route.portals.len()), (1, 4));
}

/// Behind a teleporter, a launch pad gives the player the speed with which they get to the next bend in time. The body does not touch it before it gets to the bend, and touches it soon after that.
#[test]
fn launch_pads_keep_the_player_in_time() {
    let mut course = [
        bend([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 1000.0),
        bend([1000.0, 0.0, 0.0], [0.0, 1.0, 0.0], 1000.0),
        bend([1000.0, 1000.0, 0.0], [1.0, 0.0, 0.0], 1000.0),
    ];
    (course[1].time, course[2].time) = (1.05, 2.0);
    let route = Route::along(&course, |eyes| eyes);
    let speeds: Vec<_> = route.pads.iter().map(|pad| pad.speed.length()).collect();
    assert!((speeds[0] - 1000.0 / 1.05).abs() < 1e-6, "{speeds:?}");
    assert!((speeds[1] - 1000.0 / 0.95).abs() < 1e-6, "{speeds:?}");
    let numbers = &AIMBEAST.zone_route;
    let bodies = &AIMBEAST.common_bodies;
    let straight = Point::new(0.0, 0.0, bodies.half_player - bodies.player_radius);
    let place = course[1].place - Point::new(0.0, 0.0, bodies.eye_height);
    let far = |middle: Point| {
        let body = [middle - straight, middle + straight];
        let pad = &route.pads[1].block;
        let up = AIMBEAST.zone_things.pad_middle * pad.scale.z;
        let spot = pad.position + Point::new(0.0, 0.0, up);
        gap(&[spot], &body).length() - bodies.player_radius - numbers.spot / 2.0
    };
    assert!(far(place) > 0.0);
    let ways = (0..20).map(|way| far(place + Point::new(0.0, f64::from(way), 0.0)));
    assert!(ways.reduce(f64::min).is_some_and(|nearest| nearest < 0.0));
}

/// Where the source changes the speed, a launch pad does that, because a teleporter keeps it.
#[test]
fn launch_pads_change_the_speed() {
    let course = [
        bend([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 50.0),
        bend([500.0, 0.0, 0.0], [1.0, 0.0, 0.0], 250.0),
    ];
    let route = Route::along(&course, |eyes| eyes);
    let speeds: Vec<_> = route.pads.iter().map(|pad| pad.speed.x).collect();
    assert_eq!((speeds, route.portals.len()), (vec![50.0, 250.0], 0));
}

/// A body that passes close to a later bend does not touch its teleporter on the way, because that is on the side of the body where the most room is.
#[test]
fn other_parts_of_the_way_touch_nothing() {
    let course = [
        bend([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 900.0),
        bend([1000.0, 0.0, 0.0], [0.0, 1.0, 0.0], 900.0),
        bend([1000.0, 500.0, 0.0], [-1.0, -1.0, 0.0], 900.0),
        bend([500.0, 40.0, 0.0], [0.0, 1.0, 0.0], 900.0),
    ];
    let route = Route::along(&course, |eyes| eyes);
    let up = Point::new(0.0, 0.0, AIMBEAST.common_bodies.eye_height);
    let first = Leg {
        start: course[0].place - up,
        end: course[1].place - up,
    };
    let last = &route.portals[4].block;
    assert!(
        first.room(last.position) > 10.0,
        "{}",
        first.room(last.position)
    );
}
