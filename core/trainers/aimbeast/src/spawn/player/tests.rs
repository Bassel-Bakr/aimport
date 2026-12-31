//! Tests for the places of the player.

use super::*;
use crate::common::blocks::INVISIBLE;
use crate::map::build::build;
use crate::spawn::crowds::place_bots;
use crate::spawn::samples::{area, character, kind, map};
use contracts::scenario::map::{Harm, SpawnGroup, Zone};
use contracts::scenario::profiles::Head;
use geometry::solid::Shape;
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
            bite: 0.0,
        };
        let mut given = Vec::new();
        let start = place_player(Some(&player), &map, &Obstacles::of(&map), false, &mut given);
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
            bite: 0.0,
        };
        let start = place_player(
            Some(&player),
            &map,
            &Obstacles::of(&map),
            false,
            &mut Vec::new(),
        );
        let name = format!("{speed} {gravity} {surface:?} {heights:?}");
        assert_eq!(start.spawn.position.z, expected, "{name}");
        let found = [start.hole.is_some(), start.ground.is_some()];
        assert_eq!(found, [has_hole, has_ground], "{name}");
    }
}

/// A player whom a zone throws starts beside the wall that guides the way, and gets a tunnel through what is
/// invisible below the feet and above the body. The wall stays.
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
            bite: 0.0,
        };
        let mut reasons = Vec::new();
        let start = place_player(
            Some(&player),
            &map,
            &Obstacles::of(&map),
            false,
            &mut reasons,
        );
        assert!(start.ground.is_none());
        let Some(hole) = start.hole else {
            assert!(reasons[0].contains("enough room"), "{reasons:?}");
            continue;
        };
        let step = start.spawn.position - Point::new(0.0, -18.0, 35.0);
        assert!(step.length() < 0.01, "{step:?}");
        assert_eq!(reasons, [ASIDE_OF_WALLS]);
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
            bite: 0.0,
        };
        let mut reasons = Vec::new();
        place_player(
            Some(&player),
            &map,
            &Obstacles::of(&map),
            false,
            &mut reasons,
        );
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
        let start = place_player(None, map, &Obstacles::of(map), false, &mut reasons);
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
        bite: 0.0,
    };
    let mut map = map(900.0, &[-174.0]);
    map.spawn_groups = vec![SpawnGroup {
        path: None,
        bots: vec!["a".to_owned()],
        areas: vec![area(0.0, -174.0, 0.0)],
    }];
    let (obstacles, mut reasons) = (Obstacles::of(&map), Vec::new());
    let spawn = place_player(Some(&player), &map, &obstacles, false, &mut reasons).spawn;
    let (points, _) = place_bots([&map; 2], &[&kind], &obstacles, spawn, &mut reasons);
    let found = [spawn, points.all[0]].map(|spawn| spawn.position.z);
    assert_eq!(found, [87.0, 12.0]);
    assert!(reasons.is_empty(), "{reasons:?}");
}

/// Places a player with a speed and a height of 100 cm on a map, who may stand in a pit or not. Returns how far the eyes are above where they are in the source, and what is said about that.
fn placed(map: &Map, speed: f64, digs: bool) -> (f64, Start, Vec<&'static str>) {
    let mut character = character(100.0, 1.0);
    character.movement.speed = speed;
    let wanted = 50.0 + character.eye_height;
    let player = Player {
        character,
        weapons: Vec::new(),
        clear_view: None,
        possession: None,
        above: None,
        rocket: None,
        bite: 0.0,
    };
    let mut reasons = Vec::new();
    let start = place_player(Some(&player), map, &Obstacles::of(map), digs, &mut reasons);
    let eyes = start.spawn.position.z + AIMBEAST.common_bodies.eye_height;
    (eyes - wanted, start, reasons)
}

/// A player whose eyes would be too high stands in a pit in a visible floor, and an invisible block carries them if the floor is not that deep. If nobody wants that, nothing changes, but somebody can still
/// choose it.
#[test]
fn short_players_stand_in_pits() {
    let map = map(900.0, &[50.0]);
    let (above, start, reasons) = placed(&map, 0.0, true);
    assert!(above.abs() < 1e-9, "{above}");
    let pit = start.pit.expect("there is one");
    assert!(pit.solids.len() > map.solids.len());
    assert!(!Obstacles::of(&pit).contains(start.spawn.position));
    assert!(start.ground.is_some() && start.can_dig);
    assert_eq!(
        reasons
            .iter()
            .filter(|it| it.contains("stands in a pit"))
            .count(),
        1
    );
    assert!(!reasons.iter().any(|it| it.contains("higher or lower")));
    let (above, start, reasons) = placed(&map, 0.0, false);
    assert!(above > 1.0 && start.pit.is_none() && start.can_dig);
    assert!(reasons.iter().any(|it| it.contains("higher or lower")));
}

/// Returns whether a player with a height of 100 cm and a head of 80 cm on top of that stands in a pit below a ceiling that is this high above the floor.
fn digs_below(ceiling: f64) -> bool {
    let map = map(ceiling, &[0.0]);
    let mut character = character(100.0, 1.0);
    character.hitbox.head = Some(Head {
        radius: 40.0,
        offset: 40.0,
    });
    let player = Player {
        character,
        weapons: Vec::new(),
        clear_view: None,
        possession: None,
        above: None,
        rocket: None,
        bite: 0.0,
    };
    let mut reasons = Vec::new();
    let start = place_player(
        Some(&player),
        &map,
        &Obstacles::of(&map),
        true,
        &mut reasons,
    );
    start.pit.is_some()
}

/// The body of the source needs room for its head too (docs/porting-followup.md, C-107), so a player whose head has no room appears elsewhere there, and nobody knows how deep a pit has to be.
#[test]
fn heads_need_room_for_a_pit() {
    assert!(digs_below(900.0));
    assert!(!digs_below(170.0));
}

/// Nobody who can walk gets a pit, because they could not leave it. Only boxes get one, and none of them where a zone would notice the player.
#[test]
fn some_floors_stay_closed() {
    let plain = map(900.0, &[50.0]);
    let (_, start, _) = placed(&plain, 500.0, true);
    assert!(start.pit.is_none() && !start.can_dig);
    let mut round = plain.clone();
    round.solids[0].shape = Shape::Cylinder;
    let mut deadly = plain;
    deadly.zones.push(Zone {
        position: Point::new(0.0, 0.0, -50.0),
        rotation: Rotation::default(),
        size: Point::new(100.0, 100.0, 20.0),
        effect: Effect::Hurt(Harm {
            damage: f64::INFINITY,
            pause: 1.0,
            spares_player: false,
        }),
    });
    for map in [round, deadly] {
        let (above, start, _) = placed(&map, 0.0, true);
        assert!(above > 1.0 && start.pit.is_none() && !start.can_dig);
    }
}
