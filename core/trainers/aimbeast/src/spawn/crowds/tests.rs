//! Tests for the places of the bots.

use super::*;
use crate::AIMBEAST;
use crate::common::hole::box_solid;
use crate::spawn::samples::{area, kind, map};
use contracts::scenario::Sourced;
use contracts::scenario::map::SpawnGroup;
use contracts::scenario::profiles::{Flight, Pattern, Shape, Swing};
use geometry::solid::Surface;
use geometry::space::Rotation;

/// Radius of a bot next to a wall.
const RADIUS: f64 = 40.0;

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
        let points = fill(&area, grid(&area, true, AIMBEAST.spawn_crowds.most_points));
        let ahead = points.iter().map(|point| point.position.x);
        let farthest = ahead.fold(0.0, f64::max);
        let end = own / 2.0_f64.sqrt() + step / 2.0;
        assert!(farthest <= end + 0.1, "{own} {step}: {farthest}");
        assert!(
            farthest > end - AIMBEAST.spawn_crowds.closest,
            "{own} {step}: {farthest}"
        );
    }
    let line = Area {
        turn: Rotation::from_degrees(0.0, 0.0, 1.0),
        size: Point::new(200.0, 2.0, 0.0),
        spread: Point::new(0.0, 0.1, 0.0),
        ..Area::default()
    };
    assert!(!fill(&line, [1, 2, 1]).is_empty());
}

/// A bot that only flies up and down and whose spawn point is at the side of a wall begins next to it, where its source puts it with its first movement. Aimbeast itself does that with one that
/// moves to the sides, and one that never moves stays where it is, also if it could fly. What stops nothing in the source moves nobody.
#[test]
fn bots_begin_outside_of_walls() {
    let place = |surface: Surface, speed: f64, flight: Option<Flight>, upward: Option<Swing>| {
        let mut source = map(900.0, &[]);
        source.spawn_groups = vec![SpawnGroup {
            path: None,
            bots: vec!["a".to_owned()],
            areas: vec![area(0.0, 450.0, 0.0)],
        }];
        let mut new = source.clone();
        for (map, surface) in [(&mut source, surface), (&mut new, Surface::Wall)] {
            let size = Point::new(1000.0, 200.0, 2000.0);
            map.solids
                .push(box_solid(Point::new(0.0, 100.0, 450.0), size, surface));
        }
        let mut kind = kind("a", 0.0);
        let bot = &mut kind.profile.as_mut().expect("it has one").value;
        (bot.character.movement.speed, bot.character.movement.flight) = (speed, flight);
        bot.character.hitbox.radius = RADIUS;
        bot.patterns = vec![Sourced::unsourced(Pattern {
            upward,
            ..Pattern::default()
        })];
        let obstacles = Obstacles::of(&new);
        let (points, _) = place_bots(
            [&new, &source],
            &[&kind],
            &obstacles,
            Spawn::default(),
            &mut Vec::new(),
        );
        points.all[0].position
    };
    let (flies, swings) = (Some(Flight::default()), Some(Swing::default()));
    for (surface, speed, flight, upward, expected) in [
        (Surface::Wall, 0.0, flies, swings, -RADIUS),
        (Surface::CharacterClip, 0.0, flies, swings, -RADIUS),
        (Surface::Scenery, 0.0, flies, swings, 0.0),
        (Surface::ShotClip, 0.0, flies, swings, 0.0),
        (Surface::Wall, 500.0, flies, swings, 0.0),
        (Surface::Wall, 0.0, flies, None, 0.0),
        (Surface::Wall, 0.0, None, None, 0.0),
    ] {
        let place = place(surface, speed, flight, upward);
        assert!(
            (place.y - expected).abs() < 1.0,
            "{surface:?} {speed}: {place:?}"
        );
        assert_eq!([place.x, place.z], [0.0, 450.0]);
    }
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
    let place = |map: &Map, reasons: &mut _| {
        place_bots([map; 2], &kinds, &obstacles, Spawn::default(), reasons)
    };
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
            [&map; 2],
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
        let (points, _) = place_bots([&map; 2], &kinds, &obstacles, start, &mut Vec::new());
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

/// `FUN_141209170` first draws an area and then a place in it, so each area gets the same number of points, whatever its
/// size is, and each point of an area is there equally often if there is room for that.
#[test]
fn areas_are_equally_likely() {
    for (sizes, most) in [
        (&[0.0, 50.0, 75.0][..], 2000),
        (&[0.0, 125.0, 175.0], 2000),
        (&[25.0, 325.0, 425.0], 500),
    ] {
        let places = sizes.iter().zip(0..);
        let areas: Vec<_> = places
            .map(|(size, index)| area(f64::from(index) * 1000.0, 0.0, *size))
            .collect();
        let points = spread(&areas, true, most, &mut Vec::new());
        assert!(points.len() <= most, "{sizes:?}");
        let near = |index: usize| {
            let middle = index as f64 * 1000.0;
            let found = points.iter().map(|spawn| spawn.position);
            let found: Vec<_> = found
                .filter(|point| (point.x - middle).abs() < 500.0)
                .collect();
            let own = found
                .iter()
                .map(|one| found.iter().filter(|it| *it == one).count());
            let own: Vec<_> = own.collect();
            let [least, most] = [own.iter().min(), own.iter().max()]
                .map(|count| *count.expect("an area has points"));
            assert!(most - least <= 1, "{sizes:?}: {least} to {most}");
            found.len()
        };
        let counts: Vec<_> = (0..areas.len()).map(near).collect();
        assert_eq!(
            counts,
            vec![points.len() / areas.len(); areas.len()],
            "{sizes:?}"
        );
    }
}

/// Areas get points by their `Weight`, as `FUN_141068ac0` of the other game draws them, and the fewest that do it exactly. One that
/// would get less than half a point has none.
#[test]
fn areas_follow_their_weights() {
    for (counts, weights, most, expected, fair) in [
        (
            &[8, 12, 1][..],
            &[1.0, 1.0, 1.0][..],
            300,
            &[24, 24, 24][..],
            true,
        ),
        (&[1, 1], &[1.0, 1.0], 2000, &[1, 1], true),
        (&[1, 1, 1], &[1.0, 3.0, 2.0], 5000, &[1, 3, 2], true),
        (&[4, 1], &[0.5, 1.0], 2000, &[4, 8], true),
        (&[1, 1], &[100_000.0, 1.0], 5000, &[1, 0], false),
    ] {
        let shares = repeated(counts, weights, most);
        assert_eq!(shares, expected, "{counts:?}, {weights:?}");
        assert_eq!(is_fair(&shares, weights), fair, "{weights:?}");
    }
}
