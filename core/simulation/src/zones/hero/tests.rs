//! Tests for players.

use super::*;
use crate::samples::{map, runner};
use contracts::scenario::map::{Effect, Harm};
use contracts::scenario::profiles::{Half, Range, Recording, Step};
use physics::PHYSICS;

/// Lets a player hold the same keys for some seconds, and returns the player.
fn walk(map: &Map, keys: Keys, time: f64, check: impl FnOnce(&Hero)) {
    let mut character = runner().character;
    character.movement.gravity = 980.0;
    character.movement.jump_speed = Range::new(500.0, 500.0);
    character.movement.keeps_jumping = true;
    character.movement.speed = 400.0;
    character.eye_height = 30.0;
    let obstacles = Obstacles::of(map);
    let stand = Stand::new(&character, &map.player_spawns[0], map, &obstacles);
    let mut hero = Hero::new(&stand);
    for frame in 0..(time / PHYSICS.clock.frame).round() as usize {
        hero.step(keys, frame as f64 * PHYSICS.clock.frame);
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

/// Lets a recording that only goes to the left move a player who looks along the x axis and holds the key ahead, in steps
/// of a time, and returns how far the player gets in each direction in a second.
fn lead(map: &Map, turns: bool, time: f64) -> Point {
    let mut character = runner().character;
    character.movement.speed = 400.0;
    let step = Step {
        sideways: Some(Half::There),
        forward: None,
        time,
    };
    let possession = Possession {
        name: String::new(),
        recording: Recording {
            steps: vec![step; 6],
            run: 5,
        },
        turns,
    };
    let obstacles = Obstacles::of(map);
    let start = &map.player_spawns[0];
    let stand = Stand::new(&character, start, map, &obstacles).led_by(Some(&possession), 1);
    let mut hero = Hero::new(&stand);
    let keys = Keys {
        ways: [1.0, 0.0],
        ..Keys::default()
    };
    for frame in 0..(1.0 / PHYSICS.clock.frame) as usize {
        hero.step(keys, frame as f64 * PHYSICS.clock.frame);
    }
    hero.middle() - start.position
}

/// Returns a map with a wall at a distance to the left of the player.
fn walled(distance: f64) -> Map {
    let mut map = map(&[]);
    let mut block = map.solids[0].clone();
    block.position = map.player_spawns[0].position + Point::new(0.0, -distance, 0.0);
    block.size = Point::new(500.0, 20.0, 500.0);
    map.solids.push(block);
    map
}

/// A recording takes the place of the player's keys, and leads away from walls if it does that.
#[test]
fn recordings_lead_players() {
    let free = map(&[]);
    let way = lead(&free, true, 0.1);
    assert!(way.x.abs() < 1.0 && (way.y + 400.0).abs() < 15.0, "{way:?}");
    let narrow = walled(250.0);
    assert!(lead(&narrow, false, 0.1).y < -100.0);
    let way = lead(&narrow, true, 0.1);
    assert!(way.y > 0.0, "{way:?}");
}

/// `EnvironmentCheck` and `AdjustMovementTDS` of `AB_C_Trainer` run in each frame, so a player turns around 300 cm from a
/// wall although the step still lasts, and keeps that direction until the next one.
#[test]
fn walls_turn_players_during_a_step() {
    let wide = walled(400.0);
    assert!(lead(&wide, false, 2.0).y < -300.0);
    let way = lead(&wide, true, 2.0);
    assert!(way.y > 0.0, "{way:?}");
}
