//! Tests for slopes, which play the rules of the game from the head of this file.

use super::*;
use crate::file::format::Value;
use contracts::model::Sourced;
use contracts::model::map::SpawnGroup;
use contracts::model::profiles::First;
use contracts::model::profiles::Flight;
use contracts::model::profiles::Pattern;
use geometry::space::Rotation;
use physics::heights::pushed::samples::sphere;

/// Time of a frame.
const FRAME: f64 = 1.0 / 144.0;

/// Returns a bot that flies to its right and up with 1800 cm/s, so many degrees above the level.
fn climber(angle: f64, acceleration: f64) -> Bot {
    let [rise, level] = [angle.to_radians().sin(), angle.to_radians().cos()];
    let start = |half| {
        Some(Start {
            half,
            returns: true,
        })
    };
    let mut bot = sphere();
    bot.keeps_view = true;
    bot.character.movement.speed = 1800.0 * level;
    bot.character.movement.acceleration = acceleration * level;
    bot.character.movement.flight = Some(Flight {
        up_speed: 1800.0 * rise,
        down_speed: 1800.0 * rise,
        up_acceleration: acceleration * rise,
        down_acceleration: acceleration * rise,
    });
    bot.patterns = vec![Sourced::unsourced(Pattern {
        first: First {
            sideways: start(Half::Back),
            upward: start(Half::There),
            ..First::default()
        },
        ..Pattern::default()
    })];
    bot
}

/// Returns a map with a small invisible wall across the slope at each end, 18 m from the bot.
fn small_walls(angle: f64) -> Map {
    let [rise, level] = [angle.to_radians().sin(), angle.to_radians().cos()];
    let wall = |side: f64| Solid {
        shape: Shape::Box,
        position: Point::new(0.0, level, rise) * (1800.0 * side),
        rotation: Rotation::from_degrees(-angle, 0.0, 0.0),
        size: Point::new(200.0, 10.0, 200.0),
        surface: Surface::CharacterClip,
    };
    Map {
        solids: vec![wall(1.0), wall(-1.0)],
        spawn_groups: vec![SpawnGroup {
            bots: vec!["A".to_owned()],
            areas: vec![Area::default()],
            path: None,
        }],
        ..Map::default()
    }
}

/// Returns how far a wall is in a direction, if a look hits it.
fn look(wall: &Solid, from: Point, way: Point) -> Option<f64> {
    let size = [wall.size.x, wall.size.y, wall.size.z];
    let (mut near, mut far) = (0.0_f64, f64::MAX);
    for (axis, size) in wall.rotation.axes().into_iter().zip(size) {
        let [place, part] = [axis.dot(from - wall.position), axis.dot(way)];
        let ends = [-1.0, 1.0].map(|side| (side * size / 2.0 - place) / part);
        near = near.max(ends[0].min(ends[1]));
        far = far.min(ends[0].max(ends[1]));
    }
    (near <= far).then_some(near)
}

/// Returns the number of a record.
fn value(records: &[NamedValue], name: &str) -> f64 {
    let found = records.iter().find(|(key, _)| *key == name);
    match found.expect("it is written").1 {
        Value::Float(number) => f64::from(number),
        _ => panic!("{name} is no number"),
    }
}

/// Plays a bot for 60 seconds, and returns how often it turned around and how far it was from its slope at
/// most.
fn fly(angle: f64, acceleration: f64) -> (usize, f64) {
    let bot = climber(angle, acceleration);
    let mut map = small_walls(angle);
    let records = records(Some(&map), "A", &bot);
    assert!(widen(&mut map, "A", &bot));
    let looks = [Point::new(0.0, 1.0, 0.0), Point::new(0.0, 0.0, 1.0)];
    let ranges = [SIDES[1], HEIGHTS[0]].map(|name| value(&records, name));
    let movement = &bot.character.movement;
    let speeds = [movement.speed, movement.flight.unwrap().up_speed];
    let forces = [
        movement.acceleration,
        movement.flight.unwrap().up_acceleration,
    ];
    let across = looks[0] * -speeds[1] + looks[1] * speeds[0];
    let radius = bot.character.hitbox.radius;
    let (mut place, mut sides, mut speed) = (Point::default(), [1.0; 2], [0.0; 2]);
    let (mut turns, mut worst) = (0, 0.0_f64);
    for _ in 0..(60.0 / FRAME) as usize {
        for part in 0..2 {
            let way = looks[part] * sides[part];
            let mut walls = map.solids.iter();
            let is_near = |wall| look(wall, place + way * radius, way);
            if walls.any(|wall| is_near(wall).is_some_and(|it| it < ranges[part])) {
                sides[part] = -sides[part];
                turns += 1;
            }
        }
        for part in 0..2 {
            let missing = sides[part] * speeds[part] - speed[part];
            let step = forces[part] * FRAME;
            speed[part] += missing.clamp(-step, step);
            place = place + looks[part] * (speed[part] * FRAME);
        }
        worst = worst.max(across.dot(place).abs() / 1800.0);
    }
    (turns, worst)
}

/// Rules 2 and 3 at the head of this file hold for steep and shallow slopes, and for a bot that slows
/// down for a long time: it turns around at both ends and stays within the way of one frame of its slope.
#[test]
fn bots_stay_on_their_slope() {
    for angle in [5.0, 20.0, 45.0, 70.0, 85.0] {
        for acceleration in [25_600.0, 5_000.0] {
            let (turns, worst) = fly(angle, acceleration);
            assert!(turns >= 40, "{angle} {acceleration}: {turns} turns");
            assert!(worst < 1800.0 * FRAME, "{angle} {acceleration}: {worst} cm");
        }
    }
}

/// Without a wall across the slope, the ranges stay as they are, and the bot leaves it.
#[test]
fn other_walls_change_nothing() {
    let bot = climber(45.0, 25_600.0);
    let mut map = small_walls(20.0);
    let before = map.clone();
    assert!(!widen(&mut map, "A", &bot));
    assert_eq!(map, before);
    assert!(records(Some(&map), "A", &bot).is_empty());
}
