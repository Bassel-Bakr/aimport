//! Tests for the places of the bots.

use super::*;
use crate::spawn::crowds::CLOSEST;
use crate::spawn::crowds::MOST_POINTS;
use crate::spawn::crowds::fill;
use crate::spawn::crowds::grid;
use crate::spawn::crowds::most_points;
use crate::spawn::crowds::place_bots;
use crate::spawn::crowds::share;
use crate::spawn::crowds::spread;
use crate::spawn::samples::area;
use crate::spawn::samples::kind;
use crate::spawn::samples::map;
use contracts::model::map::Area;
use contracts::model::map::Map;
use contracts::model::map::SpawnGroup;
use contracts::model::profiles::Shape;
use geometry::space::Rotation;
use physics::obstacles::Obstacles;

/// A turned box with a random step along the axes of the map has no points in the corners that
/// nothing gets to, but always at least one.
#[test]
fn corners_out_of_reach_have_no_points() {
    let level = |length: f64| Point::new(length, length, 0.0);
    for (own, step) in [(200.0, 0.0), (0.0, 200.0), (200.0, 100.0)] {
        let turn = Rotation::from_degrees(0.0, 0.0, 45.0);
        let spread = level(step);
        let size = level(own) + level(step * 2.0_f64.sqrt());
        let area = Area {
            turn,
            size,
            spread,
            ..Area::default()
        };
        let points = fill(&area, grid(&area, true, MOST_POINTS));
        let ahead = points.iter().map(|point| point.position.x);
        let farthest = ahead.fold(0.0, f64::max);
        let end = own / 2.0_f64.sqrt() + step / 2.0;
        assert!(farthest <= end + 0.1, "{own} {step}: {farthest}");
        assert!(farthest > end - CLOSEST, "{own} {step}: {farthest}");
    }
    let line = Area {
        turn: Rotation::from_degrees(0.0, 0.0, 1.0),
        size: Point::new(200.0, 2.0, 0.0),
        spread: Point::new(0.0, 0.1, 0.0),
        ..Area::default()
    };
    assert!(!fill(&line, [1, 2, 1]).is_empty());
}

/// Bots for the same areas share points if they all fall or all float. Those
/// that fall are raised out of the ground and only need one layer.
#[test]
fn bots_are_placed() {
    let mut map = map(900.0, &[]);
    map.spawn_groups = vec![
        SpawnGroup {
            path: None,
            bots: vec!["a".to_owned(), "b".to_owned(), "c".to_owned()],
            areas: vec![area(0.0, 10.0, 50.0)],
        },
        SpawnGroup {
            path: None,
            bots: vec!["d".to_owned()],
            areas: vec![area(300.0, 700.0, 0.0)],
        },
    ];
    let kinds = [
        kind("a", 1.0),
        kind("b", 0.0),
        kind("c", 1.0),
        kind("d", 1.0),
    ];
    let kinds: Vec<_> = kinds.iter().collect();
    let obstacles = Obstacles::of(&map);
    let mut reasons = Vec::new();
    let place =
        |map: &Map, reasons: &mut _| place_bots(map, &kinds, &obstacles, Spawn::default(), reasons);
    let (points, numbers) = place(&map, &mut reasons);
    assert_eq!(numbers, [1, 2, 1, 3]);
    assert_eq!(points.groups, [[1; 4].as_slice(), &[2; 8], &[3]].concat());
    let heights: Vec<_> = points.all.iter().map(|spawn| spawn.position.z).collect();
    assert_eq!(heights[..4], [52.0; 4]);
    assert_eq!(heights[4..8], [-2.5; 4]);
    assert_eq!(heights[12], 700.0);
    assert_eq!(points.all[0].position, Point::new(-12.5, -12.5, 52.0));
    assert_eq!(reasons.len(), 1);
    map.spawn_groups.clear();
    let (points, numbers) = place(&map, &mut reasons);
    assert_eq!(numbers, [1, 2, 1, 1]);
    assert_eq!(points.all[1].position, Point::new(1000.0, 0.0, 0.0));
}

/// The body that moves is as high as the target, but at least as high as it is
/// wide. One that falls starts above the ground, and one that floats stays where
/// it is.
#[test]
fn falling_bodies_start_above_the_ground() {
    for (shape, radius, gravity, height, expected) in [
        (Shape::Sphere, 50.0, 1.0, 10.0, 52.0),
        (Shape::Sphere, 50.0, 1.0, 80.0, 80.0),
        (Shape::Sphere, 50.0, 1.0, 500.0, 500.0),
        (Shape::Sphere, 50.0, 0.0, 10.0, 10.0),
        (Shape::Box, 10.0, 1.0, 10.0, 52.0),
        (Shape::Box, 80.0, 1.0, 10.0, 82.0),
        (Shape::Cylinder, 80.0, 1.0, 10.0, 82.0),
        (Shape::Cylinder, 80.0, 0.0, 10.0, 10.0),
    ] {
        let mut kind = kind("a", gravity);
        let bot = kind.profile.as_mut().expect("the bot is known");
        bot.value.character.hitbox.shape = shape;
        bot.value.character.hitbox.radius = radius;
        let mut map = map(900.0, &[]);
        map.spawn_groups = vec![SpawnGroup {
            path: None,
            bots: vec!["a".to_owned()],
            areas: vec![area(0.0, height, 0.0)],
        }];
        let player = Spawn::default();
        let (points, _) = place_bots(
            &map,
            &[&kind],
            &Obstacles::of(&map),
            player,
            &mut Vec::new(),
        );
        let found = points.all[0].position.z;
        assert_eq!(found, expected, "{shape:?} {radius} {gravity} {height}");
    }
}

/// Every place gets a point, also if there are more places than points in most maps.
#[test]
fn many_places_get_a_point_each() {
    let mut map = map(900.0, &[]);
    for (places, most) in [(10, 2000), (2240, 2240), (9000, 5000)] {
        map.spawn_groups = vec![SpawnGroup {
            path: None,
            bots: vec!["a".to_owned()],
            areas: vec![area(0.0, 100.0, 50.0); places],
        }];
        assert_eq!(most_points(&map), most);
    }
}

/// Places keep some points each if many kinds share them, unless that makes too many.
#[test]
fn many_kinds_keep_points_in_each_place() {
    for (places, expected) in [(24, 192), (60, 60)] {
        let names: Vec<_> = (0..13).map(|index| index.to_string()).collect();
        let kinds: Vec<_> = names.iter().map(|name| kind(name, 0.0)).collect();
        let mut map = map(900.0, &[]);
        let groups = names.iter().map(|name| SpawnGroup {
            path: None,
            bots: vec![name.clone()],
            areas: vec![area(0.0, 100.0, 1200.0); places],
        });
        map.spawn_groups = groups.collect();
        let kinds: Vec<_> = kinds.iter().collect();
        let obstacles = Obstacles::of(&map);
        let start = Spawn::default();
        let (points, _) = place_bots(&map, &kinds, &obstacles, start, &mut Vec::new());
        assert_eq!(points.all.len(), 13 * expected);
    }
}

/// Each area has nearly the same number of points, and there are never more
/// than allowed.
#[test]
fn points_are_limited() {
    let mut reasons = Vec::new();
    let areas = [area(0.0, 0.0, 0.0), area(0.0, 0.0, 75.0)];
    assert_eq!(spread(&areas, true, 100, &mut reasons).len(), 54);
    assert_eq!(spread(&areas, false, 100, &mut reasons).len(), 18);
    assert_eq!(reasons.len(), 1);
    let points = spread(&[area(0.0, 0.0, 1e300)], true, 100, &mut reasons);
    assert!((50..=100).contains(&points.len()), "{}", points.len());
    let many: Vec<_> = (0..300).map(|x| area(f64::from(x), 0.0, 0.0)).collect();
    let points = spread(&many, true, 100, &mut reasons);
    assert_eq!(points.len(), 100);
    assert_eq!(points[99].position.x, 297.0);
    assert_eq!(reasons.len(), 2);
    assert_eq!(share(&[500, 10, 900], 1000), [495, 10, 495]);
    assert_eq!(share(&[5, 10], 1000), [5, 10]);
}
