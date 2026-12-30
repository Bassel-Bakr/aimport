//! Tests for bots that are tied to their places. A bot of the source always comes back to its own slot (docs/spawning.md).

use super::*;
use crate::common::portals::{EXIT, SOCKET};
use crate::recorded::{read_weapon, scenario as sample};
use crate::spawn::samples::kind;
use contracts::scenario::Sourced;
use contracts::scenario::map::{Area, Passage, SpawnGroup};
use geometry::space::Rotation;

/// Where the player of the tests stands.
const PLAYER: Point = Point::new(0.0, 0.0, 85.0);

/// Returns a scenario with one bot `A` on the left and two bots `B` on the right, for a player who cannot walk. Each of them waits 0.3 s.
fn slots() -> Scenario {
    let kinds = [("A", 1.0), ("B", 2.0)].map(|(name, weight)| {
        let mut kind = kind(name, 0.0);
        let bot = &mut kind.profile.as_mut().expect("it has one").value;
        bot.respawn_delay = Range::new(0.3, 0.3);
        kind.weight = weight;
        kind
    });
    let bot = kinds[0].profile.clone().expect("it has one").value;
    let mut scenario = sample(bot, read_weapon(Vec::new()).value);
    let bots = &mut scenario.bots.value;
    (bots.kinds, bots.order, bots.count) = (kinds.to_vec(), Order::Fixed, 3);
    let player = &mut scenario.player.as_mut().expect("there is one").value;
    player.character.movement.speed = 0.0;
    let group = |(name, side): (&str, f64)| SpawnGroup {
        bots: vec![name.to_owned()],
        areas: vec![Area {
            position: Point::new(2000.0, side, 300.0),
            ..Area::default()
        }],
        path: None,
    };
    scenario.geometry = Some(Sourced::unsourced(Map {
        player_spawns: vec![Spawn {
            position: PLAYER,
            ..Spawn::default()
        }],
        spawn_groups: [("A", -500.0), ("B", 500.0)].map(group).to_vec(),
        ..Map::default()
    }));
    scenario
}

/// Places with a bot of their own are tied, and wait as long as in the source.
#[test]
fn slots_are_tied() {
    let tie = tie(&slots()).expect("they can be tied");
    assert_eq!(
        (tie.counts.as_slice(), tie.number()),
        ([1, 2].as_slice(), 4)
    );
    assert!((tie.wait - 0.3).abs() < 1e-9, "{}", tie.wait);
}

/// Nothing is tied if a player can leave the place that has to stay taken, by the keys or because something moves them, if chance chooses the bots, if there is a single kind, or if nobody dies.
#[test]
fn others_are_not_tied() {
    let changes: [fn(&mut Scenario); 5] = [
        |it| {
            let player = &mut it.player.as_mut().expect("there is one").value;
            player.character.movement.speed = 500.0;
        },
        |it| {
            let passage = Passage {
                place: Point::new(900.0, 0.0, 85.0),
                rise: 0.0,
                rotation: Rotation::default(),
                delay: 0.0,
            };
            let map = &mut it.geometry.as_mut().expect("there is one").value;
            map.zones = vec![Zone {
                position: PLAYER,
                rotation: Rotation::default(),
                size: Point::new(200.0, 200.0, 200.0),
                effect: Effect::Move(passage),
            }];
        },
        |it| it.bots.value.order = Order::Random,
        |it| {
            it.bots.value.kinds.truncate(1);
            it.bots.value.count = 1;
        },
        |it| {
            for kind in &mut it.bots.value.kinds {
                let bot = &mut kind.profile.as_mut().expect("it has one").value;
                bot.character.invincible = true;
            }
        },
    ];
    for (number, change) in changes.iter().enumerate() {
        let mut scenario = slots();
        change(&mut scenario);
        assert_eq!(tie(&scenario), None, "{number}");
    }
}

/// Each place gets a point of its own in a teleporter that only leads to the points of its kind, and the last one is where the player stands.
#[test]
fn hidden_points_lead_to_their_kind() {
    let scenario = slots();
    let tie = tie(&scenario).expect("they can be tied");
    let ends = [(-500.0, 1), (-400.0, 1), (500.0, 2)];
    let at = |side: f64| Spawn {
        position: Point::new(2000.0, side, 300.0),
        ..Spawn::default()
    };
    let mut points = Points {
        all: ends.map(|(side, _)| at(side)).to_vec(),
        places: ends.map(|(side, _)| at(side).position).to_vec(),
        groups: ends.map(|(_, group)| group).to_vec(),
        halves: vec![50.0; 3],
        stays: vec![None; 3],
    };
    let mut groups = vec![1, 2];
    let map = &scenario.geometry.as_ref().expect("it has a map").value;
    let player = map.player_spawns[0];
    let (portals, _) = tie.hide(&mut points, &mut groups, (map, player));
    assert_eq!(points.groups, [1, 2, 2, 3]);
    assert_eq!(groups, [1, 2]);
    assert_eq!(points.all[3], player);
    for (spawn, side) in points.all.iter().zip([-1.0, 1.0, 1.0]) {
        let is_there = |portal: &&Portal| {
            let middle = portal.block.position + Point::new(7.5, 0.0, 100.0);
            (middle - spawn.position).length() < 1e-6
        };
        let mut found = portals.iter().filter(is_there);
        let portal = found.next().expect("it is in a teleporter");
        assert!(found.next().is_none() && portal.is_random && !portal.outs.is_empty());
        for out in &portal.outs {
            let block = &portals[*out].block;
            let end = block.position + SOCKET.scaled(block.scale) + EXIT;
            assert!(
                end.y * side > 0.0 && (end.z - 300.0).abs() < 1e-6,
                "{end:?}"
            );
        }
    }
}

/// The spawner goes through all kinds in turn with an entry for nobody before each, and only an event goes on.
#[test]
fn lists_have_an_entry_for_nobody_before_each_kind() {
    let tie = tie(&slots()).expect("they can be tied");
    let records = tie.records(&["A".to_owned(), "B".to_owned()]);
    let value = |name: &str| {
        let mut all = records.iter();
        all.find(|(found, _)| *found == name)
            .map(|(_, value)| value.clone())
    };
    assert_eq!(value("BotsGroups"), Some(Value::Ints(vec![3, 1, 3, 2])));
    assert_eq!(value("BotNumber"), Some(Value::Int(0)));
    assert_eq!(
        value("Cycle Bot Profiles Only with Events?"),
        Some(Value::Bool(true))
    );
}

/// Places take points one after the other, and none gets one that is too close to that of another. If one place gets nothing like that, bodies only must not touch, and with a single point for two places, both have it.
#[test]
fn points_are_dealt_out() {
    let row = |ends: &[f64]| -> Vec<Spawn> {
        let at = |side: &f64| Spawn {
            position: Point::new(0.0, *side, 0.0),
            ..Spawn::default()
        };
        ends.iter().map(at).collect()
    };
    let mut tie = tie(&slots()).expect("they can be tied");
    let six = row(&[0.0, 100.0, 200.0, 300.0, 400.0, 500.0]);
    let three = row(&[0.0, 100.0, 200.0]);
    for (apart, ends, slots, expected) in [
        (
            [100.0, 20.0],
            vec![six.clone()],
            vec![0, 0],
            vec![row(&[0.0, 200.0, 400.0]), row(&[100.0, 300.0, 500.0])],
        ),
        (
            [150.0, 20.0],
            vec![six.clone()],
            vec![0, 0],
            vec![row(&[0.0, 400.0, 500.0]), row(&[200.0])],
        ),
        (
            [900.0, 20.0],
            vec![six],
            vec![0, 0],
            vec![row(&[0.0, 200.0, 400.0]), row(&[100.0, 300.0, 500.0])],
        ),
        (
            [100.0, 20.0],
            vec![three.clone(), three],
            vec![0, 1],
            vec![row(&[0.0, 200.0]), row(&[100.0])],
        ),
        (
            [100.0, 20.0],
            vec![row(&[0.0])],
            vec![0, 0],
            vec![row(&[0.0]), row(&[0.0])],
        ),
    ] {
        tie.apart = apart;
        assert_eq!(tie.share(&ends, &slots), expected, "{apart:?}");
    }
}

/// A bot that runs at the player waits up to one round of the list longer than in the source. So a launch pad right before it gives it the speed that it would have by then. It comes first in the list, and others get nothing.
#[test]
fn runners_set_off_faster() {
    let mut scenario = slots();
    let bot = scenario.bots.value.kinds[1].profile.as_mut();
    let bot = &mut bot.expect("it has one").value;
    bot.patterns = simulation::samples::runner().patterns;
    let movement = &mut bot.character.movement;
    (movement.gravity, movement.flight) = (0.0, None);
    (movement.acceleration, movement.air_control, movement.speed) = (5000.0, 1.0, 3000.0);
    let tie = tie(&scenario).expect("they can be tied");
    let late = 2.0 * AIMBEAST.spawn_slots.step;
    assert_eq!(tie.run, [false, true]);
    assert_eq!(tie.paces[0], 0.0);
    assert!((tie.paces[1] - 5000.0 * late).abs() < 1e-6);
    let records = tie.records(&["A".to_owned(), "B".to_owned()]);
    let groups = records.iter().find(|(name, _)| *name == "BotsGroups");
    assert_eq!(
        groups.map(|(_, it)| it),
        Some(&Value::Ints(vec![3, 2, 3, 1]))
    );
    let pad = start(Point::default(), Point::new(900.0, 0.0, 50.0), 20.0, 250.0);
    assert!((pad.speed - Point::new(250.0, 0.0, 0.0)).length() < 1e-9);
    assert!(pad.middle.x - pad.size.x / 2.0 > 20.0);
}
