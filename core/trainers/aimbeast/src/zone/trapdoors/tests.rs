//! Tests for trapdoors that let the player fall into a teleporter (docs/porting-followup.md, C-041).

use super::*;
use crate::common::portals::PORTAL;
use crate::recorded::{read_weapon, scenario as sample};
use crate::spawn::samples::{area, kind};
use contracts::scenario::map::SpawnGroup;
use contracts::scenario::profiles::Range;
use contracts::scenario::{BotKind, Sourced};
use geometry::space::Rotation;

/// Where the player arrives in the room of the first bot.
const CELL: Point = Point::new(5000.0, 0.0, 200.0);

/// Builds a teleporter that leads to a place.
fn door(position: Point, size: f64, place: Point) -> Zone {
    Zone {
        position,
        rotation: Rotation::default(),
        size: Point::new(size, size, size),
        effect: Effect::Move(Passage {
            place,
            rise: 0.0,
            rotation: Rotation::default(),
            delay: 0.0,
        }),
    }
}

/// Builds a bot at a place, which may throw the player up and die by itself after 2 s.
fn bot(name: &str, throws: bool) -> BotKind {
    let mut kind = kind(name, 0.0);
    let bot = &mut kind.profile.as_mut().expect("it has one").value;
    if throws {
        bot.shove = Some(Shove {
            up: Range::new(100_000.0, 100_000.0),
            aside: Range::default(),
            pause: 1.0,
            reach: 1000.0,
        });
        (bot.scores, bot.character.regeneration) = (false, -bot.character.health / 2.0);
    }
    kind
}

/// Returns a scenario with a boss, a bot that throws the player up after it, and another boss. A teleporter leads to a cell of walls, above which another one leads back.
fn rooms() -> Scenario {
    let kinds = vec![bot("A", false), bot("Up", true), bot("B", false)];
    let first = kinds[0].profile.clone().expect("it has one").value;
    let mut scenario = sample(first, read_weapon(Vec::new()).value);
    let bots = &mut scenario.bots.value;
    (bots.kinds, bots.order, bots.count) = (kinds, Order::InTurn, 1);
    let wall = |x: f64, y: f64| {
        let size = Point::new(30.0, 30.0, 400.0);
        box_solid(CELL + Point::new(x, y, 0.0), size, Surface::CharacterClip)
    };
    let group = |name: &str| SpawnGroup {
        bots: vec![name.to_owned()],
        areas: vec![area(CELL.x, CELL.z, 0.0)],
        path: None,
    };
    let floor = Point::new(20_000.0, 2000.0, 20.0);
    scenario.geometry = Some(Sourced::unsourced(Map {
        solids: vec![
            box_solid(Point::new(0.0, 0.0, -10.0), floor, Surface::Wall),
            wall(45.0, 0.0),
            wall(-45.0, 0.0),
            wall(0.0, 45.0),
            wall(0.0, -45.0),
        ],
        zones: vec![
            door(Point::new(500.0, 0.0, 100.0), 200.0, CELL),
            door(
                CELL + Point::new(0.0, 0.0, 2000.0),
                60.0,
                Point::new(1000.0, 0.0, 100.0),
            ),
        ],
        spawn_groups: ["A", "Up", "B"].map(group).to_vec(),
        ..Map::default()
    }));
    scenario
}

/// The bot that throws the player up is left out, and a trapdoor below the cell opens at the kill before it.
#[test]
fn throwing_bots_become_trapdoors() {
    let mut report = Report::default();
    let new = lay(&rooms(), &mut report).expect("it has one");
    let names: Vec<_> = new
        .scenario
        .bots
        .value
        .kinds
        .iter()
        .map(|kind| kind.name.as_str())
        .collect();
    assert_eq!(names, ["A", "B"]);
    let expected = Trapdoor {
        place: CELL,
        above: 1,
        kills: 1,
    };
    assert_eq!(new.all, [expected]);
}

/// Nothing changes if chance chooses the bots, if several are there at once, if another one dies by itself, if there is no teleporter above or if there are two, or if the player can leave the place.
#[test]
fn others_keep_their_bots() {
    /// Returns the map of a scenario.
    fn map(scenario: &mut Scenario) -> &mut Map {
        &mut scenario.geometry.as_mut().expect("it has one").value
    }
    let changes: [fn(&mut Scenario); 6] = [
        |it| it.bots.value.order = Order::Random,
        |it| it.bots.value.count = 2,
        |it| {
            let bot = it.bots.value.kinds[0].profile.as_mut();
            bot.expect("it has one").value.character.regeneration = -1.0;
        },
        |it| map(it).zones.truncate(1),
        |it| {
            let above = map(it).zones[1].clone();
            map(it).zones.push(above);
        },
        |it| map(it).solids.truncate(1),
    ];
    for (number, change) in changes.iter().enumerate() {
        let mut scenario = rooms();
        change(&mut scenario);
        assert!(lay(&scenario, &mut Report::default()).is_none(), "{number}");
    }
}

/// The player stands on the trapdoor without touching the teleporter below, which lies on the floor, and invisible blocks leave the way down free.
#[test]
fn shafts_have_a_teleporter_below_the_trapdoor() {
    let trapdoor = Trapdoor {
        place: CELL,
        above: 1,
        kills: 3,
    };
    let shaft = trapdoor.build(40.0);
    let ends = |solid: &Solid| {
        let half = solid.size * 0.5;
        [solid.position.z - half.z, solid.position.z + half.z]
    };
    let slab = INVISIBLE.solid(&shaft.slab);
    let [bottom, top] = ends(&shaft.hatch);
    assert!((bottom - 40.0).abs() < 1e-9 && top < ends(&slab)[0]);
    assert!(ends(&slab)[1] < 50.0, "{slab:?}");
    let portal = PORTAL.fill(shaft.hatch.position, shaft.hatch.rotation, shaft.hatch.size);
    assert!((portal.position.z - 40.0).abs() < 1e-9, "{portal:?}");
    let size = Point::new(20.0, 20.0, 20.0);
    let block = |place: Point| INVISIBLE.fill(place, Rotation::default(), size);
    let (inside, outside) = (
        block(CELL - Point::new(0.0, 0.0, 50.0)),
        block(CELL + Point::new(200.0, 0.0, 0.0)),
    );
    assert_eq!(shaft.clear(&[inside, outside]), [outside]);
}

/// A trapdoor has all fields that a container of the game has, and is an invisible block that is gone after so many kills.
#[test]
fn trapdoors_vanish_at_a_kill() {
    let block = INVISIBLE.fill(CELL, Rotation::default(), Point::new(100.0, 100.0, 2.0));
    let fields = vanishing(&block, 5);
    let value = |start: &str| {
        let mut fields = fields.iter();
        let found = fields.find(|tag| tag.name.to_string().starts_with(start));
        found.expect("it has the field").value.clone()
    };
    assert_eq!(value("EventTrigger_"), TagValue::Str("KILL COUNT".into()));
    assert_eq!(value("EventTriggered_"), TagValue::Str("DESTROY".into()));
    assert_eq!(value("KillsRequired_"), TagValue::Int(5));
    assert_eq!(value("BlockIndex_"), TagValue::Int(UNSEEN));
    assert_eq!(value("ShowinGame?_"), TagValue::Bool(false));
}
