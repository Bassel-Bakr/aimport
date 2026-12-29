//! Tests for pushing.

use super::*;
use crate::heights::pushed::samples::sphere;
use contracts::scenario::Sourced;
use contracts::scenario::map::{Spawn, SpawnGroup};
use contracts::scenario::profiles::Range;
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::Rotation;

/// Returns how one or more bots push another one at a place. They appear at some places 100 cm behind a wall
/// that is 100 cm thick and 1000 cm to the right, and the player stands at one of them. Their bodies have a radius of 31 cm.
fn push(surface: Surface, [speed, count]: [f64; 2], places: &[f64], target: [f64; 2]) -> [f64; 3] {
    let areas = places.iter().map(|x| Area {
        position: Point::new(*x, 1200.0, 0.0),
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
            position: Point::new(5000.0, 1200.0, 0.0),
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
        ball: 240.0,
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
        [120.0, -160.0, 50.0]
    );
}

/// A push ends at its reach from the surface of the target, and at walls. A bot at a wall is as far away from it as its radius, so its eyes are never in the
/// wall, which then stops its line (0x14103cac0). Brushes that only stop characters or shots have types of their own (`DefaultEngine.ini` of KovaaKs), which
/// that line does not look for (0x1410a4b10).
#[test]
fn pushes_have_an_end() {
    let clip = Surface::CharacterClip;
    let moving = [1000.0, 1.0];
    assert_eq!(push(clip, moving, &[0.0], [0.0, 621.0])[1], -200.0);
    assert_eq!(push(clip, moving, &[0.0], [0.0, 601.0])[1], 0.0);
    for (surface, expected) in [
        (Surface::Wall, 0.0),
        (Surface::Glass, 0.0),
        (Surface::ShotClip, 50.0),
        (Surface::Scenery, 50.0),
    ] {
        let found = push(surface, moving, &[0.0], [0.0, 800.0]);
        assert_eq!(found[2], expected, "{surface:?}");
    }
}

/// Returns a bot in the middle of the map with its eyes at a height, which never looks at anybody if it has a view.
fn pusher(eyes: f64, view: Option<Point>) -> Pusher {
    Pusher {
        corners: [Point::default(); 2],
        push: Push {
            up: 50.0,
            aside: Range::default(),
            reach: 500.0,
            ball: 240.0,
        },
        share: 1.0,
        eyes,
        view,
    }
}

/// The ball hangs in front of the eyes (0x14103c790 of KovaaKs: its middle is `MainBBRadius` and `HurtboxRadius`
/// ahead of the camera). So a bot that looks at nobody only reaches what is ahead.
#[test]
fn balls_hang_in_front_of_the_eyes() {
    let ahead = Some(Point::new(1.0, 0.0, 0.0));
    for (view, place, expected) in [
        (ahead, [100.0, 0.0, 0.0], true),
        (ahead, [510.0, 0.0, 0.0], true),
        (ahead, [530.0, 0.0, 0.0], false),
        (ahead, [-10.0, 0.0, 0.0], false),
        (ahead, [260.0, 250.0, 0.0], true),
        (ahead, [0.0, 100.0, 0.0], false),
        (None, [-100.0, 0.0, 0.0], true),
        (None, [0.0, 510.0, 0.0], true),
        (None, [0.0, 530.0, 0.0], false),
    ] {
        let touches = pusher(0.0, view).touches(Point::default(), Point::from(place), 20.0);
        assert_eq!(touches, expected, "{view:?} {place:?}");
    }
}

/// The line that has to be free goes from eyes to eyes (0x14103cac0 of KovaaKs), so both look over a low wall.
#[test]
fn pushes_look_from_eyes_to_eyes() {
    let wall = Solid {
        shape: Shape::Box,
        position: Point::new(100.0, 0.0, 0.0),
        rotation: Rotation::default(),
        size: Point::new(10.0, 1000.0, 100.0),
        surface: Surface::Wall,
    };
    for (eyes, expected) in [(0.0, 0.0), (60.0, 50.0)] {
        let pushers = Pushers {
            all: vec![pusher(eyes, None)],
            screens: Obstacles::new([&wall]),
            eyes,
        };
        let found = pushers.push(Point::new(200.0, 0.0, 0.0), 20.0, true);
        assert_eq!(found.z, expected, "{eyes}");
    }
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
