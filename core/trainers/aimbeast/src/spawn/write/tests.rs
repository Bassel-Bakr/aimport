//! Tests for the places of the player and the bots.

use super::*;
use crate::common::blocks::build;
use contracts::model::Sourced;
use contracts::model::map::SpawnGroup;
use contracts::model::map::Zone;
use contracts::model::profiles::Bot;
use contracts::model::profiles::Character;
use contracts::model::profiles::Head;
use contracts::model::profiles::Hitbox;
use contracts::model::profiles::Movement;
use contracts::model::profiles::Shape;

/// Builds a character that cannot walk and falls, unless its gravity is 0.
pub fn character(height: f64, gravity: f64) -> Character {
    Character {
        name: String::new(),
        hitbox: Hitbox {
            shape: Shape::Cylinder,
            radius: 10.0,
            height,
            head: None,
            only_headshots: false,
        },
        eye_height: 10.0,
        health: 100.0,
        regeneration: 0.0,
        hit_pause: 0.0,
        invincible: false,
        knockback: 0.0,
        movement: Movement {
            gravity,
            ..Movement::default()
        },
    }
}

/// Builds a map with a floor whose top is at 0 and a ceiling, and with some
/// spawn points of the player at these heights.
fn map(ceiling: f64, heights: &[f64]) -> Map {
    let size = Point::new(1000.0, 1000.0, 20.0);
    let slab = |z| box_solid(Point::new(0.0, 0.0, z), size, Surface::Wall);
    let spawns = heights.iter().map(|height| Spawn {
        position: Point::new(0.0, 0.0, *height),
        ..Spawn::default()
    });
    Map {
        solids: vec![slab(-10.0), slab(ceiling + 10.0)],
        player_spawns: spawns.collect(),
        ..Map::default()
    }
}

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

/// The feet of a player who walks and falls are where the source has them, and the eyes of
/// any other are where they come to rest there, if the body fits. Nobody without gravity
/// needs a block to stand on.
#[test]
fn players_are_placed() {
    let falls = &["would fall"][..];
    let eyes = &["higher or lower"][..];
    let stuck = &["enough room", "higher or lower"][..];
    for (speed, height, gravity, ceiling, spawn, expected, reasons) in [
        (500.0, 100.0, 1.0, 900.0, 50.0, 87.0, &[][..]),
        (500.0, 100.0, 1.0, 900.0, 250.0, 285.0, &[]),
        (500.0, 320.0, 1.0, 900.0, 0.0, 87.0, &[]),
        (500.0, 320.0, 1.0, 900.0, -150.0, 87.0, &[]),
        (0.0, 400.0, 1.0, 900.0, 200.0, 135.0, falls),
        (0.0, 400.0, 1.0, 900.0, 500.0, 135.0, falls),
        (0.0, 400.0, 1.0, 900.0, 150.0, 135.0, falls),
        (0.0, 320.0, 1.0, 900.0, 160.0, 95.0, falls),
        (0.0, 100.0, 1.0, 900.0, 250.0, 87.0, eyes),
        (0.0, 2.0, 0.0, 900.0, 400.0, 335.0, &[]),
        (0.0, 2.0, 0.0, 900.0, 153.0, 88.0, &[]),
        (500.0, 2.0, 0.0, 900.0, 400.0, 335.0, &[]),
        (0.0, 2.0, 0.0, 900.0, 20.0, 87.0, eyes),
        (0.0, 2.0, 0.0, 900.0, 880.0, 813.0, &[]),
        (0.0, 2.0, 0.0, 160.0, 80.0, 73.0, stuck),
    ] {
        let map = map(ceiling, &[spawn]);
        let mut character = character(height, gravity);
        character.movement.speed = speed;
        let player = Player {
            character,
            weapons: Vec::new(),
            clear_view: None,
        };
        let mut given = Vec::new();
        let start = place_player(Some(&player), &map, &Obstacles::of(&map), &mut given);
        let name = format!("{speed} {height} {gravity} {spawn}");
        assert_eq!(start.spawn.position.z, expected, "{name}");
        assert_eq!(start.ground.is_some(), reasons == falls, "{name}");
        let mut pairs = given.iter().zip(reasons);
        let are_equal = pairs.all(|(given, reason)| given.contains(reason));
        let count = reasons.len();
        assert!(are_equal && given.len() == count, "{name}: {given:?}");
    }
}

/// Builds a map with a floor whose top is at -400, a solid from one height to another, and a
/// start at a height of 50.
fn map_around_start(surface: Surface, [low, high]: [f64; 2]) -> Map {
    let mut map = map(900.0, &[50.0]);
    map.solids[0].position.z = -410.0;
    let middle = Point::new(0.0, 0.0, f64::midpoint(low, high));
    let size = Point::new(500.0, 500.0, high - low);
    map.solids.push(box_solid(middle, size, surface));
    map
}

/// Invisible blocks get a hole for the body of a player who cannot walk if the eyes would be
/// higher or lower otherwise. What is left of them carries the player, unless it is too low.
/// One who starts in such a block falls out of it. Nobody else gets a hole, and visible blocks
/// never do.
#[test]
fn invisible_blocks_make_room() {
    let clip = Surface::CharacterClip;
    let [deep, thin, around] = [[-200.0, 0.0], [-20.0, 0.0], [-300.0, 700.0]];
    for (speed, gravity, eyes, surface, heights, expected, [has_hole, has_ground]) in [
        (0.0, 1.0, 10.0, clip, deep, -15.0, [true, false]),
        (0.0, 0.0, 10.0, clip, deep, -15.0, [true, false]),
        (0.0, 1.0, 10.0, clip, thin, -15.0, [true, true]),
        (0.0, 0.0, 10.0, clip, thin, -15.0, [true, false]),
        (0.0, 1.0, 300.0, clip, around, -125.0, [true, false]),
        (500.0, 1.0, 10.0, clip, deep, 87.0, [false, false]),
        (500.0, 0.0, 10.0, clip, deep, 87.0, [false, false]),
        (0.0, 1.0, 10.0, Surface::Wall, deep, 87.0, [false, false]),
    ] {
        let map = map_around_start(surface, heights);
        let mut character = character(100.0, gravity);
        character.eye_height = eyes;
        character.movement.speed = speed;
        let player = Player {
            character,
            weapons: Vec::new(),
            clear_view: None,
        };
        let start = place_player(Some(&player), &map, &Obstacles::of(&map), &mut Vec::new());
        let name = format!("{speed} {gravity} {surface:?} {heights:?}");
        assert_eq!(start.spawn.position.z, expected, "{name}");
        let found = [start.hole.is_some(), start.ground.is_some()];
        assert_eq!(found, [has_hole, has_ground], "{name}");
    }
}

/// A player whom a zone throws starts beside the wall that guides the way, and gets a tunnel through what is
/// invisible below the feet and above the body. The wall stays, but it does not throw the player back any more.
/// If one of these blocks is visible, there is no tunnel, and the player may be stuck.
#[test]
fn thrown_players_get_a_tunnel() {
    let clip = Surface::CharacterClip;
    let size = Point::new(9000.0, 9000.0, 100.0);
    let slab = |z, surface| box_solid(Point::new(0.0, 0.0, z), size, surface);
    let wall = box_solid(
        Point::new(0.0, 60.0, 80.0),
        Point::new(9000.0, 100.0, 200.0),
        clip,
    );
    for (floor, ceiling) in [(clip, clip), (Surface::Wall, clip), (clip, Surface::Wall)] {
        let mut map = map(900.0, &[40.0]);
        map.solids = vec![slab(-50.0, floor), slab(210.0, ceiling), wall.clone()];
        map.zones.push(Zone {
            position: Point::new(0.0, 0.0, 50.0),
            rotation: Rotation::default(),
            size: Point::new(100.0, 100.0, 100.0),
            effect: Effect::Throw(Point::new(0.0, 0.0, 120.0)),
        });
        let mut character = character(100.0, 1.0);
        character.eye_height = 60.0;
        character.movement.bounces = true;
        let player = Player {
            character,
            weapons: Vec::new(),
            clear_view: None,
        };
        let mut reasons = Vec::new();
        let start = place_player(Some(&player), &map, &Obstacles::of(&map), &mut reasons);
        assert_eq!(reasons.len(), 2, "{reasons:?}");
        assert!(start.ground.is_none());
        let Some(hole) = start.hole else {
            assert!(reasons[0].contains("enough room"), "{reasons:?}");
            continue;
        };
        let step = start.spawn.position - Point::new(0.0, -18.0, 35.0);
        assert!(step.length() < 0.01, "{step:?}");
        assert!(reasons[0].contains("slower"), "{reasons:?}");
        assert_eq!(reasons[1], ASIDE_OF_WALLS);
        let blocks: Vec<_> = map.solids.iter().flat_map(build).collect();
        let left = hole.cut(&blocks);
        assert!(left.contains(&blocks[2]), "{left:?}");
        let left: Vec<_> = left.iter().map(|block| INVISIBLE.solid(block)).collect();
        let column = Obstacles::new(&left).column(100.0, -18.0);
        let free = Range::new(column[0].max, column[1].min);
        assert!((free.min + 52.0).abs() < 0.01, "{column:?}");
        assert!((free.max - 182.0).abs() < 0.01, "{column:?}");
    }
}

/// A player who falls does not stay in a place without room, so the eyes get to another height.
/// Without gravity they stay.
#[test]
fn places_without_room_move_the_eyes() {
    for (gravity, expected) in [(1.0, 2), (0.0, 1)] {
        let mut map = map(900.0, &[0.0]);
        map.solids[0].size.z = 1000.0;
        let player = Player {
            character: character(100.0, gravity),
            weapons: Vec::new(),
            clear_view: None,
        };
        let mut reasons = Vec::new();
        place_player(Some(&player), &map, &Obstacles::of(&map), &mut reasons);
        assert_eq!(reasons.len(), expected, "{gravity}: {reasons:?}");
        assert!(reasons[0].contains("enough room"), "{reasons:?}");
    }
}

/// A place with room and ground is better than the first one, and a map may
/// have none.
#[test]
fn best_place_is_used() {
    let mut map = map(100.0, &[50.0, -500.0, 200.0]);
    let place = |map: &Map| {
        let mut reasons = Vec::new();
        let start = place_player(None, map, &Obstacles::of(&map), &mut reasons);
        let height = start.spawn.position.z;
        (height, start.ground.is_some(), reasons.len())
    };
    assert_eq!(place(&map), (207.0, false, 1));
    map.player_spawns.pop();
    assert_eq!(place(&map), (-500.0, true, 2));
    map.player_spawns.clear();
    assert_eq!(place(&map), (207.0, false, 1));
}

/// Builds a kind of bots that fall or float.
pub fn kind(name: &str, gravity: f64) -> BotKind {
    let bot = Bot {
        character: character(100.0, gravity),
        patterns: Vec::new(),
        patterns_in_order: false,
        pattern_time: Range::default(),
        waits: false,
        keeps_view: false,
        blocks: false,
        respawn_delay: Range::default(),
        free_radius: 0.0,
        free_box: None,
        is_helper: false,
        pushes: Vec::new(),
        boost: None,
        dash: None,
        freeze: None,
        approach: None,
        gun: None,
        blast: 0.0,
        scores: true,
    };
    BotKind {
        name: name.to_owned(),
        weight: 1.0,
        profile: Some(Sourced::unsourced(bot)),
    }
}

/// Builds a place for bots at a height, with the same size in each direction.
fn area(x: f64, z: f64, size: f64) -> Area {
    Area {
        position: Point::new(x, 0.0, z),
        size: Point::new(size, size, size),
        ..Area::default()
    }
}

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

/// A body whose head is in the room above the floor belongs there, even if the body itself is
/// below the floor. Both the player and the bot get out of it.
#[test]
fn heads_decide_the_room() {
    let mut character = character(1.0, 1.0);
    character.movement.speed = 500.0;
    character.hitbox.head = Some(Head {
        radius: 70.0,
        offset: 280.0,
    });
    let mut kind = kind("a", 1.0);
    let bot = kind.profile.as_mut().expect("the bot is known");
    bot.value.character = character.clone();
    let player = Player {
        character,
        weapons: Vec::new(),
        clear_view: None,
    };
    let mut map = map(900.0, &[-174.0]);
    map.spawn_groups = vec![SpawnGroup {
        path: None,
        bots: vec!["a".to_owned()],
        areas: vec![area(0.0, -174.0, 0.0)],
    }];
    let (obstacles, mut reasons) = (Obstacles::of(&map), Vec::new());
    let spawn = place_player(Some(&player), &map, &obstacles, &mut reasons).spawn;
    let (points, _) = place_bots(&map, &[&kind], &obstacles, spawn, &mut reasons);
    let found = [spawn, points.all[0]].map(|spawn| spawn.position.z);
    assert_eq!(found, [87.0, 12.0]);
    assert!(reasons.is_empty(), "{reasons:?}");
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

/// Points last if the other bots cannot block all of any group, wherever they
/// appear.
#[test]
fn points_last() {
    let place = |x| Spawn {
        position: Point::new(x, 0.0, 0.0),
        ..Spawn::default()
    };
    let mut points = Points {
        all: [0.0, 100.0, 200.0, 300.0, 400.0, 100.0].map(place).to_vec(),
        groups: vec![1, 1, 1, 1, 1, 2],
        ..Points::default()
    };
    assert!(points.last(1, 1000.0));
    assert!(!points.last(2, 0.0));
    points.groups = vec![1; 6];
    assert!(points.last(2, 100.0));
    assert!(!points.last(3, 100.0));
    assert!(!points.last(2, 400.0));
    assert!(points.last(3, 99.0));
    assert!(!points.last(i32::MAX, 0.0));
}

/// The player sees a wider part of the points that are farther away, but only within reach.
#[test]
fn the_view_is_wider_far_away() {
    let place = |x| Spawn {
        position: Point::new(x, 0.0, 0.0),
        ..Spawn::default()
    };
    let points = Points {
        all: [100.0, 300.0, 1000.0].map(place).to_vec(),
        groups: vec![1; 3],
        ..Points::default()
    };
    for (angle, reach, radius) in [
        (45.0, 300.0, 200.0),
        (45.0, 100.0, 100.0),
        (45.0, 99.0, 0.0),
        (90.0, 300.0, f64::INFINITY),
    ] {
        let found = points.seen_radius(ClearView { angle, reach }, Point::default());
        assert!(found == radius || (found - radius).abs() < 1e-9, "{found}");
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
