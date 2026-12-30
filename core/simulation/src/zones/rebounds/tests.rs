//! Tests for walls that throw a recorded player back (docs/porting-followup.md, C-094).

use super::*;
use crate::samples::{map, runner};
use contracts::scenario::profiles::{Half, JumpKey, Possession, Recording, Step};
use geometry::solid::{Shape, Solid, Surface};

/// Returns a player who always goes ahead, and jumps as soon as they land.
fn player(bounces: bool) -> Player {
    let mut character = runner().character;
    let movement = &mut character.movement;
    (movement.gravity, movement.jump_speed) = (1000.0, Range::new(500.0, 500.0));
    (movement.keeps_jumping, movement.bounces) = (true, bounces);
    movement.can_jump = true;
    movement.jump_key = Some(JumpKey {
        remembers: true,
        blocked: [0.0; 2],
        counts: 0.0,
    });
    Player {
        character,
        weapons: Vec::new(),
        clear_view: None,
        above: None,
        rocket: None,
        course: Vec::new(),
        mirrors: Vec::new(),
        touches: false,
        bite: 0.0,
        possession: Some(Sourced::unsourced(Possession {
            name: "Ahead".to_owned(),
            recording: Recording {
                steps: vec![Step {
                    forward: Some(Half::There),
                    sideways: None,
                    time: 100.0,
                }],
                run: 1,
            },
            turns: false,
            stands: Some(0.0),
            whims: None,
        })),
    }
}

/// Returns a room of 2000 cm with walls on all four sides.
fn room() -> Map {
    let mut room = map(&[]);
    let sides = [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)];
    room.solids.extend(sides.map(|(x, y)| Solid {
        shape: Shape::Box,
        position: Point::new(1050.0 * x, 1050.0 * y, 1000.0),
        rotation: Rotation::default(),
        size: Point::new(100.0 + 2000.0 * y * y, 100.0 + 2000.0 * x * x, 2000.0),
        surface: Surface::Wall,
    }));
    room.player_spawns[0].position = Point::new(0.0, 0.0, 50.0);
    room
}

/// Whoever goes ahead with any view meets all four walls. Each is 50 cm away from the middle of the body, and the speed leads out of it.
#[test]
fn all_walls_throw_back() {
    let room = room();
    let found = rebounds(
        &player(true),
        &room.player_spawns[0],
        &room,
        &Obstacles::of(&room),
    );
    for out in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
        let out = Point::new(out.0, out.1, 0.0);
        let mut own = found.iter().filter(|it| it.out.dot(out) > 0.99).peekable();
        assert!(own.peek().is_some(), "{out:?}");
        for it in own {
            let way = it.place.dot(out) + 950.0;
            assert!(way.abs() < 20.0 && it.speed.dot(out) > 0.0, "{it:?}");
        }
    }
}

/// Without a recording, or if walls only stop the player, there is nothing.
#[test]
fn others_have_none() {
    let room = room();
    let mut free = player(true);
    free.possession = None;
    for player in [player(false), free] {
        let spawn = &room.player_spawns[0];
        assert!(rebounds(&player, spawn, &room, &Obstacles::of(&room)).is_empty());
    }
}
