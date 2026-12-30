//! Tests for the places of the player.

use super::*;
use crate::common::blocks::INVISIBLE;
use crate::map::build::build;
use crate::spawn::crowds::place_bots;
use crate::spawn::samples::{area, character, kind, map};
use contracts::scenario::map::{SpawnGroup, Zone};
use contracts::scenario::profiles::Head;
use geometry::space::Rotation;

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
            possession: None,
            above: None,
            rocket: None,
            course: Vec::new(),
            touches: false,
            bite: 0.0,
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
            possession: None,
            above: None,
            rocket: None,
            course: Vec::new(),
            touches: false,
            bite: 0.0,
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
            possession: None,
            above: None,
            rocket: None,
            course: Vec::new(),
            touches: false,
            bite: 0.0,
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
            possession: None,
            above: None,
            rocket: None,
            course: Vec::new(),
            touches: false,
            bite: 0.0,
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
        let start = place_player(None, map, &Obstacles::of(map), &mut reasons);
        let height = start.spawn.position.z;
        (height, start.ground.is_some(), reasons.len())
    };
    assert_eq!(place(&map), (207.0, false, 1));
    map.player_spawns.pop();
    assert_eq!(place(&map), (-500.0, true, 2));
    map.player_spawns.clear();
    assert_eq!(place(&map), (207.0, false, 1));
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
        possession: None,
        above: None,
        rocket: None,
        course: Vec::new(),
        touches: false,
        bite: 0.0,
    };
    let mut map = map(900.0, &[-174.0]);
    map.spawn_groups = vec![SpawnGroup {
        path: None,
        bots: vec!["a".to_owned()],
        areas: vec![area(0.0, -174.0, 0.0)],
    }];
    let (obstacles, mut reasons) = (Obstacles::of(&map), Vec::new());
    let spawn = place_player(Some(&player), &map, &obstacles, &mut reasons).spawn;
    let (points, _) = place_bots([&map; 2], &[&kind], &obstacles, spawn, &mut reasons);
    let found = [spawn, points.all[0]].map(|spawn| spawn.position.z);
    assert_eq!(found, [87.0, 12.0]);
    assert!(reasons.is_empty(), "{reasons:?}");
}
