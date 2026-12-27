//! Tests for pushing.

use super::*;
use crate::heights::pushed::samples::sphere;
use contracts::scenario::Sourced;
use contracts::scenario::map::{Spawn, SpawnGroup};
use contracts::scenario::profiles::Range;
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::Rotation;

/// Returns how one or more bots push another one at a place. They appear at some places behind a wall
/// that is 100 cm thick and 1000 cm to the right, and the player stands at one of them.
fn push(surface: Surface, [speed, count]: [f64; 2], places: &[f64], target: [f64; 2]) -> [f64; 3] {
    let areas = places.iter().map(|x| Area {
        position: Point::new(*x, 1100.0, 0.0),
        ..Area::default()
    });
    let map = Map {
        solids: vec![Solid {
            shape: Shape::Box,
            position: Point::new(0.0, 1050.0, 0.0),
            rotation: Rotation::default(),
            size: Point::new(10_000.0, 100.0, 10_000.0),
            surface,
        }],
        player_spawns: vec![Spawn {
            position: Point::new(5000.0, 1100.0, 0.0),
            ..Spawn::default()
        }],
        spawn_groups: vec![SpawnGroup {
            path: None,
            bots: vec!["Pusher".to_owned()],
            areas: areas.collect(),
        }],
        ..Map::default()
    };
    let mut bot = sphere();
    bot.character.movement.speed = speed;
    bot.pushes = vec![Push {
        up: 50.0,
        aside: Range::new(100.0, 300.0),
        reach: 500.0,
    }];
    let kinds = [BotKind {
        name: "Pusher".to_owned(),
        weight: count,
        places: Vec::new(),
        profile: Some(Sourced::unsourced(bot)),
    }];
    let pushers = Pushers::of("Target", &kinds, &map, &Obstacles::of(&map));
    assert!(!pushers.is_empty() && pushers.push_aside());
    let [x, y] = target;
    let found = pushers.push(Point::new(x, y, 0.0), 20.0, true).axes();
    let lift = pushers.push(Point::new(x, y, 0.0), 20.0, false);
    assert_eq!(lift.z, found[2], "up and down is always the same");
    found.map(f64::round)
}

/// A bot that moves stays right opposite its target, so it pushes it straight away from the wall. One
/// that does not move pushes it away from its own place.
#[test]
fn pushers_follow_their_target_along_walls() {
    let clip = Surface::CharacterClip;
    assert_eq!(
        push(clip, [1000.0, 1.0], &[0.0], [300.0, 800.0]),
        [0.0, -200.0, 50.0]
    );
    assert_eq!(
        push(clip, [0.0, 1.0], &[0.0], [300.0, 800.0]),
        [141.0, -141.0, 50.0]
    );
}

/// A push ends at its reach from the surface of the target, and at what shots do not pass.
#[test]
fn pushes_have_an_end() {
    let clip = Surface::CharacterClip;
    let moving = [1000.0, 1.0];
    assert_eq!(push(clip, moving, &[0.0], [0.0, 590.0])[1], -200.0);
    assert_eq!(push(clip, moving, &[0.0], [0.0, 570.0])[1], 0.0);
    assert_eq!(push(Surface::Wall, moving, &[0.0], [0.0, 800.0]), [0.0; 3]);
}

/// Each place has one bot at most, and none appears where the player is.
#[test]
fn pushers_share_their_places() {
    let clip = Surface::CharacterClip;
    let target = [0.0, 800.0];
    for (count, places, expected) in [
        (1.0, &[0.0, 0.0][..], -200.0),
        (4.0, &[0.0, 0.0], -400.0),
        (1.0, &[0.0, 5000.0], -200.0),
    ] {
        let found = push(clip, [1000.0, count], places, target);
        assert_eq!(found[1], expected, "{count} {places:?}");
    }
}
