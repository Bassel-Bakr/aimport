//! Tests for the heights in a map.

use super::*;
use crate::common::hole::box_solid;
use geometry::solid::Surface;
use geometry::space::Rotation;

/// Returns a spawn point at a height.
fn spawn(height: f64) -> Spawn {
    Spawn {
        position: Point::new(10.0, 20.0, height),
        ..Spawn::default()
    }
}

/// Lifts a map with a visible and an invisible cube whose middles are at the first two heights,
/// two spawn points for bots that are 100 and 300 high, and one for the player. Returns the
/// distance, and how far each of them went up.
fn lift_all(roll: f64, [wall, clip, small, tall, player]: [f64; 5]) -> (f64, [f64; 5]) {
    let cube = |height, surface| {
        let middle = Point::new(0.0, 0.0, height);
        let mut solid = box_solid(middle, Point::new(100.0, 100.0, 100.0), surface);
        solid.rotation = Rotation::from_degrees(roll, 0.0, 0.0);
        build(&solid)
    };
    let mut walls = cube(wall, Surface::Wall);
    let mut invisible = cube(clip, Surface::CharacterClip);
    let mut points = Points {
        all: [small, tall].map(spawn).to_vec(),
        groups: vec![1, 2],
        halves: vec![50.0, 150.0],
        ..Points::default()
    };
    let mut player = spawn(player);
    let places = |walls: &[Block], invisible: &[Block], points: &Points, player: Spawn| {
        let blocks = [&walls[0], &invisible[0]].map(|block| block.position);
        let bodies = [points.all[0], points.all[1], player].map(|spawn| spawn.position);
        [blocks[0], blocks[1], bodies[0], bodies[1], bodies[2]]
    };
    let before = places(&walls, &invisible, &points, player);
    let lift = lift(&mut walls, &mut invisible, &mut points, &mut player);
    let after = places(&walls, &invisible, &points, player);
    let steps = [0, 1, 2, 3, 4].map(|index| after[index] - before[index]);
    assert!(steps.iter().all(|step| step.x == 0.0 && step.y == 0.0));
    (lift, steps.map(|step| step.z))
}

/// Whatever is the lowest in a map, everything goes up by the same distance until nothing is
/// below 0: no corner of a block, also of a turned one, and no part of a body. A map without
/// anything below 0 stays as it is. What is far below all bodies may stay below 0.
#[test]
fn maps_are_lifted_as_a_whole() {
    for (roll, heights, expected) in [
        (0.0, [50.0, 50.0, 50.0, 150.0, 85.0], 0.0),
        (0.0, [500.0, 600.0, 700.0, 800.0, 900.0], 0.0),
        (0.0, [49.995, 50.0, 50.0, 150.0, 85.0], 0.0),
        (0.0, [-5134.0, 0.0, 0.0, 0.0, -75.0], 5184.0),
        (0.0, [0.0, -300.0, 200.0, 200.0, 200.0], 350.0),
        (0.0, [50.0, 50.0, 20.0, 150.0, 85.0], 30.0),
        (0.0, [50.0, 50.0, 50.0, 50.0, 85.0], 100.0),
        (0.0, [50.0, 50.0, 50.0, 150.0, 15.0], 70.0),
        (0.0, [49.5, 50.0, 50.0, 150.0, 85.0], 1.0),
        (45.0, [71.0, 71.0, 50.0, 150.0, 85.0], 0.0),
        (45.0, [60.0, 71.0, 50.0, 150.0, 85.0], 11.0),
        (45.0, [71.0, 50.0, 50.0, 150.0, 85.0], 21.0),
        (0.0, [-49_950.0, 50.0, 50.0, 150.0, 85.0], 50_000.0),
        (0.0, [-4e6, 50.0, 50.0, 150.0, 85.0], 50_000.0),
        (0.0, [50.0, -4e6, -50.0, 150.0, 85.0], 50_100.0),
        (0.0, [-4e6, 50.0, 450.0, 450.0, 385.0], 49_700.0),
        (0.0, [-4e6, 50.0, 6e4, 6e4, 6e4], 0.0),
    ] {
        let found = lift_all(roll, heights);
        assert_eq!(found, (expected, [expected; 5]), "{roll} {heights:?}");
    }
}
