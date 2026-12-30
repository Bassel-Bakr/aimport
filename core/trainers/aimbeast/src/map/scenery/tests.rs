//! Tests for solids that stop nothing.

use super::*;
use crate::common::hole::box_solid;
use crate::spawn::samples::{character, kind};
use crate::write::map::settled;
use contracts::scenario::map::{Area, Spawn, SpawnGroup};
use contracts::scenario::profiles::Player;
use geometry::solid::Solid;

/// Builds a plate that stands across the way forward.
fn plate([x, y, z]: [f64; 3], surface: Surface) -> Solid {
    let size = Point::new(20.0, 200.0, 200.0);
    box_solid(Point::new(x, y, z), size, surface)
}

/// Builds an invisible room between -1000 and 1000 with the player at one end and a bot at the
/// other.
fn room() -> Map {
    let walls = [0, 1, 2].into_iter().flat_map(|axis| {
        [-1050.0, 1050.0].map(|far| {
            let (mut place, mut size) = ([0.0; 3], [2100.0; 3]);
            (place[axis], size[axis]) = (far, 100.0);
            box_solid(place.into(), size.into(), Surface::CharacterClip)
        })
    });
    let place = |x| Point::new(x, 0.0, 0.0);
    Map {
        solids: walls.collect(),
        player_spawns: vec![Spawn {
            position: place(-800.0),
            ..Spawn::default()
        }],
        spawn_groups: vec![SpawnGroup {
            path: None,
            bots: vec!["Bot".to_owned()],
            areas: vec![Area {
                position: place(800.0),
                ..Area::default()
            }],
        }],
        zones: Vec::new(),
        ..Map::default()
    }
}

/// Settles a map whose last solid stops nothing. The player and the bot float with these
/// speeds. It returns whether there is a wall now, and the changes.
fn settle_last(map: &Map, [player, bot]: [f64; 2]) -> (bool, [usize; 2]) {
    let mut shooter = character(170.0, 0.0);
    shooter.movement.speed = player;
    let player = Player {
        character: shooter,
        weapons: Vec::new(),
        clear_view: None,
        possession: None,
        above: None,
        rocket: None,
        course: Vec::new(),
        mirrors: Vec::new(),
        touches: false,
        bite: 0.0,
    };
    let mut kind = kind("Bot", 0.0);
    let target = kind.profile.as_mut().expect("the bot is known");
    target.value.character.movement.speed = bot;
    let (new, changes, _) = settled(map, Some(&player), &[&kind], &[]);
    let is_wall = new.solids.len() == map.solids.len();
    if is_wall {
        let last = new.solids.last().expect("the map has solids");
        assert_eq!(last.surface, Surface::Wall);
    }
    (is_wall, [changes.reached, changes.left_out])
}

/// A plate that nobody can get to becomes a wall without a word. In reach, it does the same
/// with one, or is left out if it is in front of the bot or around somebody.
#[test]
fn plates_become_walls_or_go() {
    for (place, speeds, expected) in [
        ([1200.0, 0.0, 0.0], [300.0, 300.0], (true, [0, 0])),
        ([0.0, 0.0, 1200.0], [300.0, 300.0], (true, [0, 0])),
        ([0.0, 700.0, 0.0], [0.0, 0.0], (true, [0, 0])),
        ([0.0, 700.0, 0.0], [0.0, 300.0], (true, [1, 0])),
        ([0.0, 700.0, 0.0], [300.0, 0.0], (false, [0, 1])),
        ([0.0, 0.0, 0.0], [0.0, 300.0], (false, [0, 1])),
        ([0.0, 0.0, 0.0], [0.0, 0.0], (false, [0, 1])),
        ([805.0, 0.0, 0.0], [0.0, 0.0], (false, [0, 1])),
        ([-805.0, 0.0, 0.0], [0.0, 0.0], (false, [0, 1])),
    ] {
        let mut map = room();
        map.solids.push(plate(place, Surface::Scenery));
        assert_eq!(settle_last(&map, speeds), expected, "{place:?} {speeds:?}");
    }
}

/// Shots at a bot behind a wall do not count. If that is the only bot and it moves, the player
/// may aim anywhere.
#[test]
fn hidden_bots_come_into_sight() {
    let mut map = room();
    map.solids.push(plate([-600.0, 0.0, 0.0], Surface::Wall));
    map.solids.push(plate([0.0, 700.0, 0.0], Surface::Scenery));
    assert_eq!(settle_last(&map, [0.0, 300.0]), (false, [0, 1]));
    let mut other = map.spawn_groups[0].areas[0];
    other.position = Point::new(0.0, -900.0, 0.0);
    map.spawn_groups[0].areas.push(other);
    assert_eq!(settle_last(&map, [0.0, 300.0]), (true, [1, 0]));
}
