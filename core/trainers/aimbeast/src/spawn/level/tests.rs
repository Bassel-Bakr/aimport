//! Tests for tilted spawn points (docs/porting-followup.md, C-018).

use super::*;
use crate::recorded::{read_weapon, scenario as sample};
use crate::spawn::samples::kind;
use contracts::scenario::Sourced;
use contracts::scenario::map::{Area, Map, Spawn};
use contracts::scenario::profiles::Flight;
use geometry::space::{Point, Rotation};

/// Returns a scenario with a bot and a player whose spawn points look up by an angle.
fn tilted(up: f64) -> Scenario {
    let rotation = Rotation::from_degrees(0.0, up, 30.0);
    let bot = kind("Bot", 0.0);
    let mut scenario = sample(
        bot.profile.clone().expect("it has one").value,
        read_weapon(Vec::new()).value,
    );
    scenario.bots.value.kinds = vec![bot];
    scenario.geometry = Some(Sourced::unsourced(Map {
        player_spawns: vec![Spawn {
            rotation,
            ..Spawn::default()
        }],
        spawn_groups: vec![SpawnGroup {
            bots: vec!["Bot".to_owned()],
            areas: vec![Area {
                rotation,
                ..Area::default()
            }],
            path: None,
        }],
        ..Map::default()
    }));
    scenario
}

/// Returns how far up the bot and the player of a scenario look at the start, in degrees.
fn looks(scenario: &Scenario) -> [f64; 2] {
    let map = &scenario.geometry.as_ref().expect("it has a map").value;
    let bot = map.spawn_groups[0].areas[0].rotation;
    [bot, map.player_spawns[0].rotation].map(|it| it.degrees()[1].round())
}

/// Whoever walks starts level. One who flies keeps the tilt, and level spawn points change nothing.
#[test]
fn walkers_start_level() {
    let walking = tilted(40.0);
    assert_eq!(settle(&walking).as_ref().map(looks), Some([0.0, 0.0]));
    let mut flying = walking;
    let bot = flying.bots.value.kinds[0].profile.as_mut();
    let movement = &mut bot.expect("it has one").value.character.movement;
    movement.flight = Some(Flight::default());
    assert_eq!(settle(&flying).as_ref().map(looks), Some([40.0, 0.0]));
    assert!(settle(&tilted(0.0)).is_none());
}

/// The keys of a tilted body lead along its axes in the source (docs/porting-followup.md, C-018), and only the level part of that counts. So who runs ahead keeps the direction of the front, and who only strafes the one of the right side.
#[test]
fn axes_keep_their_direction() {
    let tilted = Rotation::from_degrees(20.0, 30.0, 45.0);
    let [front, right, _] = tilted.axes();
    let level = |to_sides: bool| {
        let mut rotation = tilted;
        assert!(stand(&mut rotation, to_sides));
        rotation.axes()
    };
    let same = |one: Point, other: Point| {
        let flat = Point::new(other.x, other.y, 0.0).unit();
        (one - flat).length() < 1e-9
    };
    assert!(same(level(false)[0], front));
    assert!(same(level(true)[1], right));
    let mut up = Rotation::from_degrees(-90.0, 90.0, 0.0);
    let [_, right, _] = up.axes();
    assert!(stand(&mut up, false) && same(up.axes()[1], right));
}
