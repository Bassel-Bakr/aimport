//! Tests for places with lists of their own.

use super::*;
use crate::common::portals::{EXIT, SOCKET};
use crate::recorded::{read_weapon, scenario};
use crate::spawn::samples::kind;
use contracts::scenario::Sourced;
use contracts::scenario::map::Spawn;

/// Where the player of the tests looks from.
const EYES: Point = Point::new(0.0, 0.0, 500.0);

/// Returns a still ball for a list, which only appears at one of two places.
fn ball(name: &str, radius: f64, place: usize) -> BotKind {
    let mut kind = kind(name, 0.0);
    let bot = &mut kind.profile.as_mut().expect("it has one").value;
    let hitbox = &mut bot.character.hitbox;
    (hitbox.shape, hitbox.radius, hitbox.height) = (Shape::Sphere, radius, 2.0 * radius);
    bot.character.name = name.to_owned();
    bot.respawn_delay = Range::new(0.3, 0.3);
    kind.places = [0, 1]
        .map(|other| f64::from(u8::from(other == place)))
        .to_vec();
    kind
}

/// Returns a scenario with a list of three balls on the left, one of them larger, and one of two on the right, for a player who stands still. They are woven for six turns, after
/// which both begin anew.
fn lists_of_two_places() -> Scenario {
    let left = [("A", 20.0), ("B", 40.0), ("A", 20.0)];
    let right = [("C", 20.0), ("D", 20.0)];
    let turns = (0..6).flat_map(|turn| {
        let ((one, small), (other, large)) = (left[turn % 3], right[turn % 2]);
        [ball(one, small, 0), ball(other, large, 1)]
    });
    let bot = kind("A", 0.0).profile.expect("it has one").value;
    let mut scenario = scenario(bot, read_weapon(Vec::new()).value);
    let bots = &mut scenario.bots.value;
    (bots.kinds, bots.order, bots.count, bots.turns) =
        (turns.collect(), Order::InTurn, 2, vec![3, 2]);
    let player = &mut scenario
        .player
        .as_mut()
        .expect("there is one")
        .value
        .character;
    (player.movement.speed, player.eye_height) = (0.0, 0.0);
    let group = |(name, side): (&str, f64)| SpawnGroup {
        bots: vec![name.to_owned()],
        areas: vec![Area {
            position: Point::new(4000.0, side, 500.0),
            size: Point::new(0.0, 100.0, 100.0),
            ..Area::default()
        }],
        path: None,
    };
    let map = Map {
        player_spawns: vec![Spawn {
            position: EYES,
            ..Spawn::default()
        }],
        spawn_groups: [("A", -500.0), ("B", -2000.0), ("C", 500.0), ("D", 2000.0)]
            .map(group)
            .to_vec(),
        ..Map::default()
    };
    scenario.geometry = Some(Sourced::unsourced(map));
    scenario
}

/// Returns where somebody gets out of a teleporter.
fn exit(portal: &Portal) -> Point {
    portal.block.position + SOCKET.scaled(portal.block.scale) + EXIT
}

/// Returns the teleporter whose side is at a point.
fn at(portals: &[Portal], place: Point) -> &Portal {
    let is_there = |portal: &&Portal| {
        (portal.block.position + Point::new(7.5, 0.0, 100.0) - place).length() < 1e-6
    };
    portals.iter().find(is_there).expect("there is one")
}

/// Returns the points at which the bots of a place can come out, turn by turn.
fn turns(sides: &Sides, place: usize) -> Vec<Vec<Point>> {
    let map = &sides
        .scenario
        .geometry
        .as_ref()
        .expect("it has a map")
        .value;
    let portals = &sides.portals;
    let first = at(portals, map.spawn_groups[0].areas[place].position);
    assert!(!first.is_random);
    let ends = first.outs.iter().map(|out| {
        let second = at(portals, exit(&portals[*out]));
        assert!(second.is_random);
        second.outs.iter().map(|out| exit(&portals[*out])).collect()
    });
    ends.collect()
}

/// Each place has a spawn point in a teleporter that goes through the list of that place alone, as long as it is in the source, and each turn leads to the points of its bot.
#[test]
fn places_go_through_their_own_lists() {
    let mut report = Report::default();
    let sides = part(&lists_of_two_places(), |_| false, &mut report).expect("they can be apart");
    let bots = &sides.scenario.bots.value;
    assert_eq!(
        (bots.count, bots.order, bots.kinds.len()),
        (2, Order::Fixed, 1)
    );
    let (left, right) = (turns(&sides, 0), turns(&sides, 1));
    assert_eq!([left.len(), right.len()], [3, 2]);
    let is_near = |ends: &[Point], y: f64, share: f64| {
        let middle = EYES + (Point::new(4000.0, y, 500.0) - EYES) * share;
        ends.iter()
            .all(|end| (*end - middle).length() <= share * 100.0 / 2.0_f64.sqrt() + 1e-6)
    };
    assert!(
        left.iter()
            .zip([(-500.0, 1.0), (-2000.0, 0.5), (-500.0, 1.0)])
            .all(|(ends, (y, share))| is_near(ends, y, share)),
        "{left:?}"
    );
    assert!(
        right
            .iter()
            .zip([500.0, 2000.0])
            .all(|(ends, y)| is_near(ends, y, 1.0)),
        "{right:?}"
    );
    assert_eq!(left[0], left[2]);
}

/// The teleporters in which bots appear are above everything else, and far enough apart that a bot only touches one of them.
#[test]
fn entrances_are_above_the_map() {
    let sides =
        part(&lists_of_two_places(), |_| false, &mut Report::default()).expect("they can be apart");
    let rooms: Vec<_> = sides
        .portals
        .iter()
        .filter(|portal| !portal.outs.is_empty())
        .map(|portal| portal.block.position)
        .collect();
    assert_eq!(rooms.len(), 6);
    assert!(rooms.iter().all(|room| room.z > EYES.z));
    let is_apart = |(number, one): (usize, &Point)| {
        rooms[number + 1..]
            .iter()
            .all(|other| (*one - *other).length() >= AIMBEAST.spawn_sides.apart)
    };
    assert!(rooms.iter().enumerate().all(is_apart), "{rooms:?}");
}

/// Bots that differ in more than their size, that hits or gravity move, or that share their points with another place keep one list, and so do those of other sizes if the player can move.
#[test]
fn others_share_one_list() {
    type Change = fn(&mut Scenario);
    let changes: [Change; 6] = [
        |scenario| {
            scenario.bots.value.kinds.iter_mut().for_each(|kind| {
                if kind.name == "B" {
                    change(kind, |bot| bot.character.health = 7.0)
                }
            })
        },
        |scenario| {
            scenario
                .bots
                .value
                .kinds
                .iter_mut()
                .for_each(|kind| change(kind, |bot| bot.character.movement.gravity = 980.0))
        },
        |scenario| {
            scenario
                .bots
                .value
                .kinds
                .iter_mut()
                .for_each(|kind| change(kind, |bot| bot.character.hitbox.shape = Shape::Box))
        },
        |scenario| {
            scenario
                .player
                .as_mut()
                .expect("there is one")
                .value
                .character
                .movement
                .speed = 300.0
        },
        |scenario| {
            let groups = &mut scenario
                .geometry
                .as_mut()
                .expect("it has a map")
                .value
                .spawn_groups;
            groups[0].bots.push("C".to_owned());
            groups[2].bots.clear();
        },
        |scenario| scenario.geometry = None,
    ];
    for (number, change) in changes.into_iter().enumerate() {
        let mut scenario = lists_of_two_places();
        change(&mut scenario);
        assert!(
            part(&scenario, |_| false, &mut Report::default()).is_none(),
            "{number}"
        );
        assert_eq!(
            loss(&scenario.bots.value.kinds, Order::InTurn),
            Some(ONE_ORDER)
        );
    }
    assert!(part(&lists_of_two_places(), |_| true, &mut Report::default()).is_none());
}

/// Changes the bot of a kind.
fn change(kind: &mut BotKind, change: impl Fn(&mut Bot)) {
    change(&mut kind.profile.as_mut().expect("it has one").value);
}

/// Targets of one size do not need a player who stands still, because they are as far away as in the source.
#[test]
fn targets_of_one_size_stay_where_they_are() {
    let mut scenario = lists_of_two_places();
    scenario.bots.value.kinds.iter_mut().for_each(|kind| {
        change(kind, |bot| {
            (bot.character.hitbox.radius, bot.character.hitbox.height) = (30.0, 60.0)
        })
    });
    scenario
        .player
        .as_mut()
        .expect("there is one")
        .value
        .character
        .movement
        .speed = 300.0;
    let sides = part(&scenario, |_| false, &mut Report::default()).expect("they can be apart");
    assert!(
        sides.ends.iter().all(|end| (end.x - 4000.0).abs() < 1e-6),
        "{:?}",
        sides.ends
    );
}

/// Two places with these delays, in their turns.
fn delays(turns: [(f64, f64); 4], ends: &[usize]) -> Option<(f64, Vec<&'static str>)> {
    let kinds = turns.map(|(min, max)| {
        let mut kind = ball("A", 20.0, 0);
        change(&mut kind, |bot| bot.respawn_delay = Range::new(min, max));
        kind
    });
    wait(&kinds.iter().collect::<Vec<_>>(), 2, ends)
}

/// All places wait for the mean of the delays, in which each place counts as much as the others and a turn that comes again counts once. None waits less than its teleporter needs to
/// open again.
#[test]
fn places_wait_for_the_mean_delay() {
    let [short, usual, random, never] = [(0.05, 0.05), (0.25, 0.25), (0.25, 0.75), (1e9, 1e9)];
    let opens = AIMBEAST.spawn_sides.opens;
    assert_eq!(delays([usual; 4], &[2, 2]), Some((0.25, vec![])));
    assert_eq!(
        delays([usual, random, usual, random], &[2, 2]),
        Some((0.375, vec![ONE_DELAY]))
    );
    assert_eq!(
        delays([usual, random, random, random], &[1, 2]),
        Some((0.375, vec![ONE_DELAY]))
    );
    assert_eq!(delays([short; 4], &[2, 2]), Some((opens, vec![OPENS])));
    assert_eq!(delays([usual, usual, never, usual], &[2, 2]), None);
}

/// A list that begins anew within its own pattern is as long as in the source.
#[test]
fn lists_begin_anew_where_the_source_does() {
    let mut scenario = lists_of_two_places();
    scenario.bots.value.turns = vec![5, 2];
    let sides = part(&scenario, |_| false, &mut Report::default()).expect("they can be apart");
    assert_eq!([turns(&sides, 0).len(), turns(&sides, 1).len()], [5, 2]);
}
