//! Tests for players.

use super::*;
use crate::SIMULATION;
use crate::samples::{map, runner};
use contracts::scenario::map::{Effect, Harm};
use contracts::scenario::profiles::{Leap, Range};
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
    let stand = Stand::new(
        &character,
        &map.player_spawns[0],
        (map, &obstacles),
        SIMULATION.play.beat,
    );
    let mut hero = Hero::new(&stand);
    for frame in 0..(time / SIMULATION.play.beat).round() as usize {
        hero.step(keys, frame as f64 * SIMULATION.play.beat);
    }
    check(&hero);
}

/// Returns the middle of a player who stands at the first place of the map. The engine keeps the capsule between two gaps above the floor, and puts it in the
/// middle of both if it is not there (`AdjustFloorHeight`, 0x1429f08b0).
fn standing() -> Point {
    let [_, gap, _] = PHYSICS.ground.heights;
    Point::new(3000.0, 0.0, 50.0 + gap)
}

/// Keys lead where the player looks, and the jump key lifts the player.
#[test]
fn keys_move_players() {
    let keys = Keys {
        yaw: std::f64::consts::FRAC_PI_2,
        ways: [1.0, 0.0],
        ..Keys::default()
    };
    walk(&map(&[]), keys, 1.0, |hero| {
        let way = hero.middle() - standing();
        assert!(way.x.abs() < 1.0 && (way.y - 400.0).abs() < 15.0, "{way:?}");
        let high = hero.eyes().z - standing().z;
        assert!((high - 30.0).abs() < 1.0, "{high}");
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
        let way = hero.middle() - standing();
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

/// The highest speed is the product of two numbers of 32 bits (AB_C_Trainer 52698 to 52888).
#[test]
fn highest_speeds_have_32_bits() {
    let mut differs = false;
    for (speed, part) in [(400.0, 0.7), (333.3, 0.35), (512.0, 0.5), (400.1, 1.0)] {
        let mut character = runner().character;
        character.movement.speed = speed;
        let map = map(&[]);
        let obstacles = Obstacles::of(&map);
        let place = (&map, &obstacles);
        let stand = Stand::new(
            &character,
            &map.player_spawns[0],
            place,
            SIMULATION.play.beat,
        );
        let mut hero = Hero::new(&stand);
        hero.slow(Some(part));
        hero.step(Keys::default(), 0.0);
        hero.act();
        let expected = f64::from(speed as f32 * part as f32);
        assert_eq!(hero.top, expected, "{speed} and {part}");
        differs |= expected != speed * part;
    }
    assert!(differs);
}

/// Health and damage have 32 bits, so a player with 150 health needs 126 hits for 1.2 each, and not 125 (AB_C_Trainer 64573 to 64680).
#[test]
fn health_has_32_bits() {
    let mut character = runner().character;
    (character.health, character.invincible) = (150.0, false);
    let map = map(&[]);
    let obstacles = Obstacles::of(&map);
    let stand = Stand::new(
        &character,
        &map.player_spawns[0],
        (&map, &obstacles),
        SIMULATION.play.beat,
    );
    let mut hero = Hero::new(&stand);
    let hits = (1..).find(|_: &usize| hero.suffer(1.2, Point::default(), false));
    let mut left = 150.0_f32;
    let expected = (1..).find(|_: &usize| {
        left -= 1.2;
        left <= 0.0
    });
    assert_eq!((hits, expected), (Some(126), Some(126)));
}

/// A jump key that is pressed and let go again between two frames does nothing: letting it go takes the wish for a jump back before the next movement asks for that
/// (0x142b412e0, 0x142b494b0 and 0x142b33b90).
#[test]
fn short_jumps_get_lost() {
    for (jumps, is_high) in [(false, false), (true, true)] {
        let keys = Keys {
            jumps,
            pressed: [true, false],
            ..Keys::default()
        };
        walk(&map(&[]), keys, 0.2, |hero| {
            let high = hero.middle().z - standing().z;
            assert_eq!(high > 1.0, is_high, "{high}");
        });
    }
}

/// Returns how fast a player is on the level right after a leap ahead in the air, in the frame after a death or without one.
fn leap(dies: bool) -> f64 {
    let mut map = map(&[]);
    map.player_spawns[0].position.z = 5000.0;
    let mut character = runner().character;
    character.health = 100.0;
    character.movement.gravity = 980.0;
    character.movement.speed = 400.0;
    character.movement.rules.leap = Some(Leap {
        way: Range::new(1000.0, 1000.0),
        up: Some(Range::new(300.0, 300.0)),
        time: 0.0,
        pause: 1.0,
        bonuses: [0.0; 2],
    });
    let obstacles = Obstacles::of(&map);
    let stand = Stand::new(
        &character,
        &map.player_spawns[0],
        (&map, &obstacles),
        SIMULATION.play.beat,
    );
    let mut hero = Hero::new(&stand);
    let ahead = Keys {
        ways: [1.0, 0.0],
        ..Keys::default()
    };
    let leaps = Keys {
        jumps: true,
        pressed: [true, false],
        ..ahead
    };
    hero.step(ahead, 0.0);
    if dies {
        assert!(hero.suffer(1000.0, Point::default(), false));
    }
    hero.step(leaps, SIMULATION.play.beat);
    let speed = hero.speed();
    speed.x.hypot(speed.y)
}

/// A new life stops the movement, also what its keys accelerated, so a leap in the frame after that only leads up (`AB_C_Trainer` 66724, 702 and 18244, 0x142a0eef0).
#[test]
fn leaps_after_a_death_lead_up() {
    let [alive, reborn] = [leap(false), leap(true)];
    assert!(alive > 900.0 && reborn < 500.0, "{alive} {reborn}");
}

/// A run that begins again puts the player at the first spawn point with all health back and without a speed or a count of deaths, but the wait for the next leap goes on (`TPMainSpawn` 66803 to 67572 in
/// `AB_C_Trainer`, which asks nothing of `AbilityCooldown`). In a map without a spawn point, the player stays as they are (67071).
#[test]
fn players_keep_their_wait_for_a_leap() {
    let mut map = map(&[]);
    map.player_spawns[0].position.z = 5000.0;
    let mut character = runner().character;
    character.health = 100.0;
    character.movement.gravity = 980.0;
    character.movement.rules.leap = Some(Leap {
        way: Range::new(1000.0, 1000.0),
        up: Some(Range::new(300.0, 300.0)),
        time: 0.0,
        pause: 1.0,
        bonuses: [0.0; 2],
    });
    let obstacles = Obstacles::of(&map);
    let beat = SIMULATION.play.beat;
    let leaps = Keys {
        jumps: true,
        pressed: [true, false],
        ..Keys::default()
    };
    for stays in [false, true] {
        let room = (&map, &obstacles);
        let stand = Stand::new(&character, &map.player_spawns[0], room, beat);
        let stand = if stays { stand.staying() } else { stand };
        let mut hero = Hero::new(&stand);
        let begin = hero.middle();
        assert!(!hero.suffer(50.0, Point::default(), false));
        hero.step(leaps, 0.0);
        assert!(hero.speed().z > 200.0);
        hero.step(Keys::default(), beat);
        hero.slow(Some(0.5));
        hero.deaths = 3;
        let (last, health) = (hero.middle(), hero.health());
        hero.restart(2.0 * beat);
        assert_eq!(hero.deaths, 0);
        if stays {
            assert_eq!((hero.middle(), hero.health()), (last, health));
            assert_eq!(hero.slowdown, Some(0.5));
            continue;
        }
        assert_eq!((hero.middle(), hero.health()), (begin, 1.0));
        assert_eq!((hero.speed(), hero.slowdown), (Point::default(), None));
        hero.step(leaps, 2.0 * beat);
        assert!(hero.speed().z < 0.0, "{:?}", hero.speed());
    }
}
