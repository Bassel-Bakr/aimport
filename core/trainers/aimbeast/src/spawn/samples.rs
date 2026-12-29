//! Characters, maps and bots for tests.

use crate::common::hole::box_solid;
use contracts::scenario::map::{Area, Map, Spawn};
use contracts::scenario::profiles::{Bot, Character, Hitbox, Movement, Range, Shape};
use contracts::scenario::{BotKind, Sourced};
use geometry::solid::Surface;
use geometry::space::Point;

/// Builds a character that cannot walk and falls, unless its gravity is 0.
pub(crate) fn character(height: f64, gravity: f64) -> Character {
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
pub(crate) fn map(ceiling: f64, heights: &[f64]) -> Map {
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

/// Builds a kind of bots that fall or float.
pub(crate) fn kind(name: &str, gravity: f64) -> BotKind {
    let bot = Bot {
        character: character(100.0, gravity),
        patterns: Vec::new(),
        patterns_in_order: false,
        patterns_once: Vec::new(),
        pattern_time: Range::default(),
        waits: false,
        keeps_view: false,
        finds_late: false,
        team: None,
        blocks: false,
        respawn_delay: Range::default(),
        hidden: 0.0,
        group: None,
        free_radius: 0.0,
        free_box: None,
        player_radius: 0.0,
        is_helper: false,
        pushes: Vec::new(),
        shove: None,
        boost: None,
        dash: None,
        freeze: None,
        approach: None,
        gun: None,
        blast: 0.0,
        bite: 0.0,
        jaw: 0.0,
        touch: None,
        scores: true,
    };
    BotKind {
        name: name.to_owned(),
        weight: 1.0,
        places: Vec::new(),
        profile: Some(Sourced::unsourced(bot)),
    }
}

/// Builds a place for bots at a height, with the same size in each direction.
pub(crate) fn area(x: f64, z: f64, size: f64) -> Area {
    Area {
        position: Point::new(x, 0.0, z),
        size: Point::new(size, size, size),
        ..Area::default()
    }
}
