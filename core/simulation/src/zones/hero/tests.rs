//! Tests for players.

use super::*;
use crate::samples::{map, runner};
use contracts::scenario::map::{Effect, Harm};

/// Lets a player hold the same keys for some seconds, and returns the player.
fn walk(map: &Map, keys: Keys, time: f64, check: impl FnOnce(&Hero)) {
    let mut character = runner().character;
    character.movement.gravity = 1.0;
    character.movement.jump_speed = 500.0;
    character.movement.keeps_jumping = true;
    character.movement.speed = 400.0;
    character.eye_height = 30.0;
    let obstacles = Obstacles::of(&map);
    let stand = Stand::new(&character, &map.player_spawns[0], map, &obstacles);
    let mut hero = Hero::new(&stand);
    for frame in 0..(time / FRAME).round() as usize {
        hero.step(keys, frame as f64 * FRAME);
    }
    check(&hero);
}

/// Keys lead where the player looks, and the jump key lifts the player.
#[test]
fn keys_move_players() {
    let keys = Keys {
        yaw: std::f64::consts::FRAC_PI_2,
        ways: [1.0, 0.0],
        jumps: false,
    };
    walk(&map(&[]), keys, 1.0, |hero| {
        let way = hero.middle() - Point::new(3000.0, 0.0, 50.0);
        assert!(way.x.abs() < 1.0 && (way.y - 400.0).abs() < 15.0, "{way:?}");
        assert!((hero.eyes().z - 80.0).abs() < 1.0, "{:?}", hero.eyes());
    });
    let jumps = Keys {
        jumps: true,
        ..Keys::default()
    };
    walk(&map(&[]), jumps, 0.4, |hero| {
        assert!(hero.middle().z > 100.0, "{:?}", hero.middle());
    });
}

/// A floor lifts players who begin with their feet in it, and does not push them out of its side.
#[test]
fn floors_lift_players() {
    let mut map = map(&[]);
    map.player_spawns[0].position.z = 30.0;
    walk(&map, Keys::default(), 1.0, |hero| {
        let way = hero.middle() - Point::new(3000.0, 0.0, 50.0);
        assert!(way.length() < 0.1, "{way:?}");
    });
}

/// A deadly zone lets the player begin again.
#[test]
fn players_begin_again() {
    let harm = Effect::Hurt(Harm {
        damage: f64::INFINITY,
        pause: 1.0,
        spares_player: false,
    });
    let map = map(&[(Point::new(3400.0, 0.0, 50.0), harm)]);
    let keys = Keys {
        ways: [1.0, 0.0],
        ..Keys::default()
    };
    walk(&map, keys, 1.0, |hero| {
        assert_eq!(hero.deaths, 1);
        assert!(hero.middle().x < 3300.0, "{:?}", hero.middle());
    });
}
