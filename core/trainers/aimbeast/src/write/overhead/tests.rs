//! Tests for players who float above the map (docs/porting-followup.md, C-118).

use super::*;
use crate::Aimbeast;
use crate::recorded::{read_weapon, scenario as sample};
use crate::spawn::samples::kind;
use contracts::Effort;
use contracts::run::{Later, Moment, Turn};
use contracts::scenario::Sourced;
use contracts::scenario::map::Spawn;
use contracts::scenario::profiles::Head;
use contracts::scene::{Show, Wish};
use contracts::trainer::{FileName, Trainer};
use geometry::space::Rotation;
use simulation::session::finish;
use std::future::ready;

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
    player.above = Some([1000.0, -89.9]);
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

/// The head of the player counts for what is in the way of the body, because what moves in the source holds it too (docs/porting-followup.md, C-107).
#[test]
fn heads_touch_what_is_above_the_body() {
    let copies = |head: Option<Head>| {
        let mut scenario = seen_from_above();
        let player = &mut scenario.player.as_mut().expect("there is one").value;
        player.character.hitbox.head = head;
        let map = &mut scenario.geometry.as_mut().expect("it has a map").value;
        let size = Point::new(2000.0, 2000.0, 20.0);
        map.solids.push(solid(
            Point::new(0.0, 0.0, 130.0),
            size,
            Surface::CharacterClip,
        ));
        let count = map.solids.len();
        let new = lift(&scenario, &mut Report::default()).expect("it is above");
        new.geometry.expect("it has a map").value.solids.len() - count
    };
    let head = Head {
        radius: 20.0,
        offset: 20.0,
    };
    assert_eq!([None, Some(head)].map(copies), [2, 3]);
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

/// The player begins at the place where the camera was and looks down by exactly the angle of the source, turned like its start, although only a teleporter can do that. After that, the body is upright and walks.
#[test]
fn players_look_down_from_the_start() {
    let mut scenario = seen_from_above();
    let map = &mut scenario.geometry.as_mut().expect("it has a map").value;
    map.player_spawns[0].rotation = Rotation::from_degrees(0.0, 0.0, 90.0);
    let player = &mut scenario.player.as_mut().expect("there is one").value;
    let movement = &mut player.character.movement;
    (movement.speed, movement.acceleration) = (500.0, 4000.0);
    scenario.infinite_time.value = true;
    let new = Aimbeast.write(&scenario, Effort::Quick.into(), &mut Report::default());
    let new = new.expect("it can be written");
    let find = |name: &FileName| {
        let mut parts = new.parts.iter();
        let part = parts.find(|part| part.file_name() == name.to_string());
        part.map(|part| part.content.clone())
    };
    let wish = Wish {
        time: 0.5,
        life: None,
        seed: 1,
        frames: None,
        is_plain: false,
        is_uneven: false,
    };
    let scene = finish(Aimbeast.play(&new.content, "New", &find, Show::Watch(wish)));
    let scene = scene.expect("nobody plays").expect("it is valid");
    let corners = scene
        .solids
        .iter()
        .flat_map(|solid| solid.sides.iter().flatten());
    let low = corners.fold(f32::INFINITY, |low, corner| low.min(corner[2]));
    let height = scene.eyes[2] - low;
    assert!((height - 1070.0).abs() < 5.0, "{height}");
    assert!(scene.eyes[0].abs() < 1.0 && scene.eyes[1].abs() < 1.0);
    let [x, y, z] = scene.ahead.map(f64::from);
    assert!((z.asin().to_degrees() + 89.9).abs() < 0.01, "{z}");
    assert!((y.atan2(x).to_degrees() - 90.0).abs() < 0.1, "{x} {y}");
    let mut turns = [0.2, 1.2].map(|until| Turn {
        until,
        yaw: 90.0_f64.to_radians(),
        pitch: -89.9_f64.to_radians(),
        keys: [f64::from(until > 1.0), 0.0],
        ..Turn::default()
    });
    let mut turns = turns.iter_mut();
    let mut eyes = Vec::new();
    let mut talk = |moments: Vec<Moment>| {
        eyes.extend(moments.iter().filter_map(|moment| moment.eyes));
        let next: Later<_> = Box::pin(ready(turns.next().map(std::mem::take)));
        next
    };
    let show = Show::Play {
        seed: 1,
        talk: &mut talk,
    };
    let run = finish(Aimbeast.play(&new.content, "New", &find, show));
    run.expect("no turn has to wait").expect("it is valid");
    let [first, last] = [eyes[0], eyes[eyes.len() - 1]];
    assert!(first[0].abs() < 1.0 && first[1].abs() < 1.0, "{first:?}");
    assert!(last[1] - first[1] > 100.0, "{first:?} {last:?}");
}
