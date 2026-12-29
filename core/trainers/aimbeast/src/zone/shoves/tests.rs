//! Tests for players whom launch pads move instead of bots (docs/porting-followup.md, C-041).

use super::*;
use crate::recorded::{read_weapon, scenario as sample};
use crate::spawn::samples::{area, kind};
use crate::zone::things::PAD_SIZE;
use contracts::scenario::Sourced;
use contracts::scenario::map::{Area, Spawn, SpawnGroup, Zone};
use contracts::scenario::profiles::{Bend, Drag};

/// Builds a bot that pushes the player and gives no points.
fn shover(name: &str, up: [f64; 2], aside: [f64; 2], reach: f64) -> BotKind {
    let mut kind = kind(name, 0.0);
    let bot = &mut kind.profile.as_mut().expect("it has one").value;
    bot.shove = Some(Shove {
        up: Range::new(up[0], up[1]),
        aside: Range::new(aside[0], aside[1]),
        pause: 0.02,
        reach,
    });
    bot.scores = false;
    kind
}

/// Builds a scenario with a target and other bots at their places, a weightless player who cannot walk, and no walls.
fn room(shovers: Vec<(BotKind, Point)>) -> Scenario {
    let target = kind("Target", 0.0);
    let mut scenario = sample(
        target.profile.clone().expect("it has one").value,
        read_weapon(Vec::new()).value,
    );
    let groups = shovers.iter().map(|(kind, place)| SpawnGroup {
        bots: vec![kind.name.clone()],
        areas: vec![Area {
            position: *place,
            ..Area::default()
        }],
        path: None,
    });
    let own = SpawnGroup {
        bots: vec!["Target".to_owned()],
        areas: vec![area(300.0, 0.0, 0.0)],
        path: None,
    };
    let groups = groups.chain([own]).collect();
    let bots = &mut scenario.bots.value;
    bots.count = shovers.len() as i32 + 1;
    let others = shovers.into_iter().map(|(kind, _)| kind);
    bots.kinds = [target].into_iter().chain(others).collect();
    let movement = &mut scenario
        .player
        .as_mut()
        .expect("there is one")
        .value
        .character
        .movement;
    (movement.speed, movement.acceleration, movement.gravity) = (2000.0, 0.0, 0.0);
    movement.drag = Some(Drag {
        speed: 1100.0,
        rate: 100.0,
    });
    scenario.geometry = Some(Sourced::unsourced(Map {
        player_spawns: vec![Spawn {
            position: Point::new(-896.0, 0.0, 0.0),
            ..Spawn::default()
        }],
        spawn_groups: groups,
        ..Map::default()
    }));
    scenario
}

/// Builds a room with a bot at each of its six sides that throws the player back with 2000 cm/s, and up to 700 cm/s along the wall.
fn house() -> Scenario {
    let walls = [
        ("+X", Point::new(1120.0, 0.0, 0.0)),
        ("-X", Point::new(-1120.0, 0.0, 0.0)),
        ("+Y", Point::new(0.0, 1120.0, 0.0)),
        ("-Y", Point::new(0.0, -1120.0, 0.0)),
    ];
    let walls = walls.map(|(name, place)| {
        let bot = shover(name, [-700.0, 700.0], [2000.0, 2000.0], 200.0);
        (bot, place)
    });
    let top = shover("+Z", [-2000.0, -2000.0], [-700.0, 700.0], 200.0);
    let floor = shover("-Z", [2000.0, 2000.0], [-700.0, 700.0], 200.0);
    let ends = [
        (top, Point::new(0.0, 0.0, 1120.0)),
        (floor, Point::new(0.0, 0.0, -1120.0)),
    ];
    room(walls.into_iter().chain(ends).collect())
}

/// Returns the middle of the box of a launch pad, whose position is that of its base.
fn middle(pad: &Pad) -> Point {
    let up = AIMBEAST.zone_things.pad_middle * pad.block.scale.z;
    pad.block.position + pad.block.rotation.apply(Point::new(0.0, 0.0, up))
}

/// Each wall gets a launch pad that throws into the room, and one more starts the player, who waits next to the wall at -X. The drag never lets anybody be faster than 1100 cm/s, so no mean speed is higher.
#[test]
fn rooms_throw_the_player_back() {
    let mut report = Report::default();
    let shoves = lay(&house(), &mut report).expect("it has some");
    let names: Vec<_> = shoves
        .scenario
        .bots
        .value
        .kinds
        .iter()
        .map(|kind| kind.name.as_str())
        .collect();
    assert_eq!(
        (names, shoves.scenario.bots.value.count),
        (vec!["Target"], 1)
    );
    assert_eq!((shoves.pads.len(), shoves.spread), (7, 0.0));
    let [walls @ .., first] = shoves.pads.as_slice() else {
        panic!("there are some");
    };
    for pad in walls {
        let to_middle = middle(pad) * -1.0;
        let speed = pad.speed.length();
        assert!(pad.speed.dot(to_middle) > 0.99 * speed * to_middle.length());
        assert!((500.0..=1100.0).contains(&speed), "{speed}");
        assert!(pad.range > 0.0 && pad.spreads[0] > 0.0);
    }
    assert!(first.speed.x > 0.0 && first.block.position.x < -800.0);
}

/// The bots reach 200 cm from 1120 cm, so they hit the player whose eyes are 920 cm away from the middle. With the eyes there, the new body touches each launch pad with its side, its head or its feet.
#[test]
fn eyes_turn_back_at_the_same_places() {
    let shoves = lay(&house(), &mut Report::default()).expect("it has some");
    let bodies = &AIMBEAST.common_bodies;
    let (head, feet) = (
        bodies.half_player - bodies.eye_height,
        bodies.half_player + bodies.eye_height,
    );
    let reaches = [
        bodies.player_radius,
        bodies.player_radius,
        bodies.player_radius,
        bodies.player_radius,
        head,
        feet,
    ];
    for (pad, body) in shoves.pads.iter().zip(reaches) {
        let place = middle(pad);
        let axis = place.unit().axes().map(f64::abs);
        let size = pad.block.scale.axes().map(|scale| scale * PAD_SIZE.x);
        let height = pad.block.scale.z * PAD_SIZE.z;
        let thickness = axis[0] * size[0] + axis[1] * size[1] + axis[2] * height;
        let turned = place.length() - thickness / 2.0 - body;
        assert!((turned - 920.0).abs() < 1.0, "{place:?}: {turned}");
    }
}

/// Without one of the six bots, or if the player has keys to move, the launch pads could not do the same.
#[test]
fn other_rooms_keep_their_bots() {
    let mut open = house();
    open.bots.value.kinds.pop();
    let mut walks = house();
    let player = &mut walks.player.as_mut().expect("there is one").value;
    player.character.movement.acceleration = 1000.0;
    for scenario in [open, walks] {
        assert!(lay(&scenario, &mut Report::default()).is_none());
    }
}

/// A run of the source with two bounces gives one launch pad where it begins, two teleporters at each bounce and at the wall behind the last one, no launch pad behind these, because the player turns back sharply at each, and nothing else at the walls. A bot that dies by itself at once is left out as well, but only then.
#[test]
fn a_run_leads_the_player() {
    let bend = |place: [f64; 3], speed: [f64; 3]| Bend {
        place: Point::from(place),
        speed: Point::from(speed).unit() * 1100.0,
        time: 0.0,
    };
    let mut scenario = house();
    let mut brief = kind("Brief", 0.0);
    let body = &mut brief.profile.as_mut().expect("it has one").value.character;
    (body.health, body.regeneration) = (10.0, -5000.0);
    scenario.bots.value.kinds.push(brief);
    scenario.bots.value.count += 1;
    let left = |scenario: &Scenario| {
        let shoves = lay(scenario, &mut Report::default()).expect("it has some");
        let bots = shoves.scenario.bots.value;
        let names: Vec<_> = bots.kinds.into_iter().map(|kind| kind.name).collect();
        (names, bots.count, shoves.pads.len(), shoves.portals.len())
    };
    let own = ["Target", "Brief"].map(str::to_owned);
    assert_eq!(left(&scenario), (own.to_vec(), 2, 7, 0));
    let player = &mut scenario.player.as_mut().expect("there is one").value;
    player.course = vec![
        bend([-800.0, 0.0, 0.0], [1600.0, 300.0, 0.0]),
        bend([800.0, 300.0, 0.0], [-1600.0, 100.0, 200.0]),
        bend([-800.0, 400.0, 200.0], [1.0, 0.0, 0.0]),
    ];
    assert_eq!(left(&scenario), (vec!["Target".to_owned()], 1, 1, 6));
}

/// Bots that push a jumping player a bit to all sides give the launch pad below a spread. A push of up to 50 cm/s each 0.02 s adds up to `√(50² / 3 · 50)` cm/s in a second in the direction of the bot, half of which counts for each side.
#[test]
fn small_pushes_spread_the_throws() {
    let bot = shover("Jump", [0.0, 0.0], [-50.0, 50.0], 8000.0);
    let mut scenario = room(vec![(bot, Point::new(0.0, 2000.0, 0.0))]);
    let player = &mut scenario.player.as_mut().expect("there is one").value;
    player.character.movement.gravity = 1000.0;
    let map = &mut scenario.geometry.as_mut().expect("it has one").value;
    map.zones.push(Zone {
        position: Point::default(),
        rotation: Rotation::default(),
        size: Point::new(200.0, 200.0, 100.0),
        effect: Effect::Throw(Point::new(0.0, 0.0, 500.0)),
    });
    let shoves = lay(&scenario, &mut Report::default()).expect("it has one");
    let time = 2.0 * (2.0_f64 * 1000.0 * 500.0).sqrt() / 1000.0;
    let expected = (50.0_f64 * 50.0 / 3.0 * 50.0 / 2.0 * time).sqrt();
    assert!(shoves.pads.is_empty());
    assert!((shoves.spread - expected).abs() < 1e-6, "{}", shoves.spread);
}
