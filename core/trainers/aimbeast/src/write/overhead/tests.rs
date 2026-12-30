//! Tests for players who float above the map (docs/porting-followup.md, C-118).

use super::*;
use crate::recorded::{read_weapon, scenario as sample};
use crate::spawn::samples::kind;
use contracts::scenario::Sourced;
use contracts::scenario::map::Spawn;
use geometry::space::Rotation;

/// Builds a box with a surface.
fn solid(position: Point, size: Point, surface: Surface) -> Solid {
    Solid {
        shape: Shape::Box,
        position,
        rotation: Rotation::default(),
        size,
        surface,
    }
}

/// Returns a scenario with the camera 1000 cm above a player of 100 cm with a radius of 46 cm, who stands on a floor at 0 next to a wall. A sign is too high to touch, and nothing stops at a picture.
fn seen_from_above() -> Scenario {
    let bot = kind("Enemy", 0.0).profile.expect("it has one").value;
    let mut scenario = sample(bot, read_weapon(Vec::new()).value);
    let player = &mut scenario.player.as_mut().expect("there is one").value;
    player.above = Some(1000.0);
    let character = &mut player.character;
    (character.hitbox.height, character.hitbox.radius) = (100.0, 46.0);
    (character.eye_height, character.movement.gravity) = (0.0, 800.0);
    let wide = Point::new(2000.0, 2000.0, 20.0);
    scenario.geometry = Some(Sourced::unsourced(Map {
        solids: vec![
            solid(Point::new(0.0, 0.0, -10.0), wide, Surface::Wall),
            solid(
                Point::new(300.0, 0.0, 100.0),
                Point::new(20.0, 500.0, 200.0),
                Surface::Wall,
            ),
            solid(Point::new(0.0, 0.0, 500.0), wide, Surface::CharacterClip),
            solid(Point::new(0.0, 0.0, 50.0), wide, Surface::Scenery),
        ],
        player_spawns: vec![Spawn {
            position: Point::new(0.0, 0.0, 80.0),
            ..Spawn::default()
        }],
        ..Map::default()
    }));
    scenario
}

/// The eyes are where the camera was, 1000 cm above those of the source at 50 cm. The new body stands on a copy of the floor, and the copy of the wall is 20 cm wider to each side, because the new body is that much thinner. Both cannot be seen, and nothing else is copied. The picture lies on the floor of the source, where shots straight down reach the bots before it.
#[test]
fn players_stand_where_the_camera_was() {
    let mut report = Report::default();
    let new = lift(&seen_from_above(), &mut report).expect("it is above");
    let map = &new.geometry.as_ref().expect("it has a map").value;
    let player = &new.player.as_ref().expect("there is one").value;
    let bodies = &AIMBEAST.common_bodies;
    let start = map.player_spawns[0].position;
    assert!((start.z + player.character.eye_height - 1050.0).abs() < 1e-9);
    let [_, _, picture, _, floor, wall] = map.solids.as_slice() else {
        panic!("there are two copies: {}", map.solids.len());
    };
    assert_eq!(picture.surface, Surface::Wall);
    assert!((picture.position.z + picture.size.z / 2.0).abs() < 1e-9);
    let top = floor.position.z + floor.size.z / 2.0;
    assert!((start.z - bodies.half_player - top).abs() < 1e-9);
    assert_eq!([floor.surface, wall.surface], [Surface::CharacterClip; 2]);
    assert!((wall.size.x - (20.0 + 2.0 * (46.0 - bodies.player_radius))).abs() < 1e-9);
    assert_eq!(wall.size.z, 200.0);
    assert!(
        player
            .weapons
            .iter()
            .all(|it| it.value.projectile.is_none())
    );
    assert!(lift(&new, &mut report).is_none());
}

/// A player who touches bots stays on the ground. What everybody sees 40 to 60 cm above the floor lies on it now, so the player walks on it. The wall gets an invisible copy that stands 20 cm farther into the room to each side, because the new body is that much thinner, and the floor gets none.
#[test]
fn players_who_touch_stay_on_the_ground() {
    let mut scenario = seen_from_above();
    let player = &mut scenario.player.as_mut().expect("there is one").value;
    player.touches = true;
    player.character.movement.step_height = 0.0;
    let mut report = Report::default();
    let new = lift(&scenario, &mut report).expect("it is above");
    let [old, map] = [&scenario, &new].map(|it| &it.geometry.as_ref().expect("it has one").value);
    assert_eq!(map.player_spawns, old.player_spawns);
    let [_, _, plate, _, copy] = map.solids.as_slice() else {
        panic!("there is one copy: {}", map.solids.len());
    };
    assert_eq!(plate.surface, Surface::Wall);
    assert!((plate.position.z + plate.size.z / 2.0).abs() < 1e-9);
    assert_eq!(copy.surface, Surface::CharacterClip);
    assert_eq!(copy.position, map.solids[1].position);
    let wider = 2.0 * (46.0 - AIMBEAST.common_bodies.player_radius);
    assert!((copy.size.x - 20.0 - wider).abs() < 1e-9);
}

/// The camera of the source is 1000 cm above eyes at 50 cm, and that of the game at most 760 cm above the floor. So a wall of 200 cm gets 760 / 1050 as high, and a field of view of 90 degrees shows as much of the floor with 2 · atan(1050 / 760) = 108.2 degrees.
#[test]
fn lower_cameras_see_as_much() {
    let mut scenario = seen_from_above();
    let player = &mut scenario.player.as_mut().expect("there is one").value;
    player.touches = true;
    scenario.field_of_view.value = Some(Range::new(90.0, 90.0));
    let new = lift(&scenario, &mut Report::default()).expect("it is above");
    let map = &new.geometry.as_ref().expect("it has a map").value;
    let share = 760.0 / 1050.0;
    assert!((map.solids[1].size.z - 200.0 * share).abs() < 1e-9);
    let field = new.field_of_view.value.expect("it has one");
    let expected = 2.0 * (1.0 / share).atan().to_degrees();
    assert!((field.min - expected).abs() < 1e-6 && field.min == field.max);
}

/// A visible wall that stops nothing and an invisible one at the same place are one wall. Another visible one, and another invisible one, stay as they are.
#[test]
fn twins_are_one_wall() {
    let size = Point::new(20.0, 500.0, 200.0);
    let [here, there] = [0.0, 300.0].map(|x| Point::new(x, 0.0, 100.0));
    let mut solids = vec![
        solid(here, size, Surface::Scenery),
        solid(here, size, Surface::CharacterClip),
        solid(there, size, Surface::Scenery),
        solid(there, size * 2.0, Surface::CharacterClip),
    ];
    show_walls(&mut solids);
    let left: Vec<_> = solids.iter().map(|it| (it.position, it.surface)).collect();
    let expected = [
        (here, Surface::Wall),
        (there, Surface::Scenery),
        (there, Surface::CharacterClip),
    ];
    assert_eq!(left, expected);
}

/// A hit ends the run if it does as much damage as nobody may do, or if the bot bites a player with the last life who is seen from above.
#[test]
fn deadly_touches_end_the_run() {
    let ends = |change: fn(&mut Scenario)| {
        let mut scenario = seen_from_above();
        let weapon = &mut scenario
            .player
            .as_mut()
            .expect("there is one")
            .value
            .weapons[0];
        weapon.value.damage.body = 5.0;
        let bot = scenario.bots.value.kinds[0].profile.as_mut();
        bot.expect("it has one").value.bite = 200.0;
        change(&mut scenario);
        let bot = scenario.bots.value.kinds[0].profile.as_ref();
        ends_run(&scenario, &bot.expect("it has one").value)
    };
    assert!(ends(|it| it.damage_limit.value = Some(5.0)));
    assert!(!ends(|it| it.damage_limit.value = Some(6.0)));
    assert!(!ends(|_| ()));
    assert!(ends(|it| {
        it.player_lives.value = Some(1.0);
        it.player
            .as_mut()
            .expect("there is one")
            .value
            .character
            .health = 100.0;
    }));
    assert!(!ends(|it| {
        it.player_lives.value = Some(1.0);
        it.player
            .as_mut()
            .expect("there is one")
            .value
            .character
            .health = 300.0;
    }));
    assert!(!ends(|it| {
        it.player_lives.value = Some(1.0);
        let player = &mut it.player.as_mut().expect("there is one").value;
        (player.character.health, player.above) = (100.0, None);
    }));
}
