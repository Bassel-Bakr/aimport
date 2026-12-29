//! Tests for the corners along which a player is thrown.

use super::*;
use crate::AIMBEAST;
use geometry::maths::Maths;

use crate::common::hole::box_solid;
use contracts::scenario::profiles::Range;
use physics::obstacles::Obstacles;
use physics::walking::{Body, Walls};

/// Returns a map with an invisible round wall, which has a radius of 5 m inside.
fn map() -> Map {
    let size = Point::new(2000.0, 2000.0, 400.0);
    let wall = box_solid(Point::default(), size, Surface::CharacterClip);
    Map {
        solids: vec![Solid {
            shape: Shape::Tube(0.5),
            ..wall
        }],
        ..Map::default()
    }
}

/// Returns a hole for a player whom walls between two heights guide.
fn hole(middle: Point, length: f64, guided: Option<Range>) -> Hole {
    let size = Point::new(length, length, 200.0);
    Hole {
        space: box_solid(middle, size, Surface::CharacterClip),
        guided,
    }
}

/// Slides a body along the wall past one corner, and returns which part of its speed is left.
fn kept(solids: &[Solid]) -> f64 {
    let near = Obstacles::new(solids).outlines([-50.0, 50.0], 0.0);
    let mut body = Body::new([460.0, -60.0]);
    body.speed = [0.0, 1000.0];
    for _ in 0..15 {
        body.slide(Walls {
            near: &near,
            others: &[],
            radius: AIMBEAST.common_bodies.player_radius,
            reach: 0.0,
        });
    }
    body.speed[0].hypotenuse(body.speed[1]) / 1000.0
}

/// Only corners on the way of the player get a box, and only of walls that guide the player.
#[test]
fn corners_on_the_way_are_cut() {
    let corner = Point::new(500.0, 0.0, 0.0);
    let beside = Some(Range::new(-50.0, 50.0));
    let above = Some(Range::new(300.0, 400.0));
    for (length, guided, count) in [
        (100.0, beside, 1),
        (1100.0, beside, 16),
        (100.0, above, 0),
        (100.0, None, 0),
    ] {
        let middle = if count == 16 {
            Point::default()
        } else {
            corner
        };
        let sides = cut_corners(&map(), &hole(middle, length, guided));
        assert_eq!(sides.len(), count, "{length} {guided:?}");
    }
}

/// A body that slides past a corner that is cut off loses about half as much of its speed.
#[test]
fn cut_corners_keep_the_speed() {
    let mut map = map();
    let before = kept(&map.solids);
    let hole = hole(Point::default(), 1100.0, Some(Range::new(-50.0, 50.0)));
    map.solids.extend(cut_corners(&map, &hole));
    let after = kept(&map.solids);
    assert!(after > before + 0.03, "{before} {after}");
}
