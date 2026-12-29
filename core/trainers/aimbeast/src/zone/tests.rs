//! Compares launch pads and teleporters of maps with recordings of the game.

use crate::AIMBEAST;
use crate::common::places::{blocks, structs};
use crate::file::files::Profile;
use crate::file::format::{TagValue, Value};
use crate::file::parts::NamedValue;
use crate::file::schema::{BOT, CHARACTER, Class, MAP};
use crate::read::map;
use crate::recorded::{NAME, file, read_weapon, scenario, with_files};
use crate::write;
use crate::zone::samples;
use crate::zone::things::{PAD, PADS, Pad, pad};
use contracts::Effort;
use contracts::report::Report;
use contracts::scenario::map::{Area, Effect, Harm, Map, Passage, Spawn, SpawnGroup, Zone};
use contracts::scenario::profiles::{Character, Movement};
use contracts::scenario::{Scenario, Sourced};
use geometry::maths::Maths;
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::{Point, Rotation};
use physics::heights::pushed::samples::sphere;
use physics::obstacles::Obstacles;
use simulation::zones::Fate;
use support::recorded::{Finding, Row, Table, compare_within};

/// Half the height of the player in the source.
const HALF: f64 = 100.0;

/// Reads the only zone of a map with a list of things, of which some have these fields.
fn read_zone(list: NamedValue) -> Zone {
    let map = file(&MAP, vec![list]);
    let read = with_files(&[map], |files| map::read(NAME, files));
    let mut zones = read.convert(&[], false).value.zones;
    assert_eq!(zones.len(), 1);
    zones.remove(0)
}

/// Reads a rotation from three columns.
fn rotation(row: &Row, [pitch, yaw, roll]: [&str; 3]) -> Rotation {
    let [roll, pitch, yaw] = [roll, pitch, yaw].map(|column| row.number(column));
    Rotation::from_degrees(roll, pitch, yaw)
}

/// Reads a point from three columns.
fn point(row: &Row, columns: [&str; 3]) -> Point {
    Point::from(columns.map(|column| row.number(column)))
}

/// A launch pad that throws straight up keeps the speed up in each throw, because the speeds aside are only in its random angles, 15 cm/s for each degree.
#[test]
fn straight_pads_keep_their_height() {
    let block = PAD.fill(
        Point::default(),
        Rotation::default(),
        Point::new(1.0, 1.0, 1.0),
    );
    let straight = Pad {
        block,
        speed: Point::new(150.0, 300.0, 1000.0),
        range: 0.0,
        spreads: [30.0; 2],
        is_straight: true,
    };
    let expected = pad(&block, [1000.0; 2], [[-12.0, -8.0], [18.0, 22.0]], [0.0; 3]);
    assert_eq!(straight.fields(), expected);
}

/// The angles of a launch pad turn its throw since version 1.9 and add a speed of 15 cm/s per degree to its sides before
/// (`LaunchPad`, 1125-2193). The expected speeds follow from these instructions: up, turned by the angles, their direction and the pad.
#[test]
fn launch_pads_have_angles() {
    let angles = |ends: [f64; 4], version: f32| {
        let block = PAD.fill(
            Point::default(),
            Rotation::default(),
            Point::new(1.0, 1.0, 1.0),
        );
        let mut fields = pad(&block, [1000.0; 2], [[0.0; 2]; 2], [0.0, 0.0, 90.0]);
        for (field, end) in fields[4..8].iter_mut().zip(ends) {
            field.value = TagValue::Float(end as f32);
        }
        let list = structs(&PADS, vec![fields]);
        let map = file(&MAP, vec![("GameVersion", Value::Float(version)), list]);
        let read = with_files(&[map], |files| map::read(NAME, files));
        let mut read = read.convert(&[], false);
        let is_random = read
            .caveats
            .iter()
            .any(|it| it.contains("random direction"));
        let zone = read.value.zones.remove(0);
        let speed = zone.effect.speed(Point::default(), 0.0);
        (speed.expect("it throws").axes().map(f64::round), is_random)
    };
    for (ends, version, expected) in [
        ([10.0, 10.0, 0.0, 0.0], 1.8, ([0.0, -150.0, 1000.0], false)),
        ([0.0, 0.0, 10.0, 10.0], 1.8, ([-150.0, 0.0, 1000.0], false)),
        ([0.0, 20.0, 0.0, 0.0], 1.8, ([0.0, -150.0, 1000.0], true)),
        ([30.0, 30.0, 0.0, 0.0], 1.9, ([0.0, -500.0, 866.0], false)),
        ([0.0, 0.0, 30.0, 30.0], 1.9, ([-500.0, 0.0, 866.0], false)),
        ([-30.0, 30.0, 0.0, 0.0], 1.9, ([0.0, 0.0, 1000.0], true)),
    ] {
        assert_eq!(angles(ends, version), expected, "{ends:?} {version}");
    }
}

/// A launch pad gives the same speed.
#[test]
fn launch_pads_are_the_same() {
    Table::read("aimbeast/launch_pads").check(&[], 0, |row| {
        let turn = rotation(row, ["pitch of the pad", "yaw", "roll"]);
        let directions = ["DirectionX", "DirectionY", "DirectionZ"];
        let directions = directions.map(|column| row.number(column));
        let height = row.number("MinHeight and MaxHeight");
        let zone = read_zone(samples::pads(turn, height, directions));
        let speed = zone.effect.speed(Point::default(), 0.0);
        let speed = speed.expect("it throws").axes();
        let columns = ["new speed x", "new speed y", "new speed z"];
        compare_within(0.01, &speed, &columns.map(|column| row.number(column)))
    });
}

/// A teleporter moves a body to the same place.
#[test]
fn teleporters_are_the_same() {
    Table::read("aimbeast/teleporters").check(&[], 0, |row| {
        let place = point(row, ["way out x", "way out y", "way out z"]);
        let turn = rotation(row, ["its pitch", "its yaw", "its roll"]);
        let list = samples::portals(place, turn, row.number("its scale"));
        let Effect::Move(passage) = read_zone(list).effect else {
            return Finding::Different("it moves nobody".to_owned());
        };
        let columns = ["new place x", "new place y", "new place z"];
        let expected = columns.map(|column| row.number(column));
        compare_within(0.01, &passage.place.axes(), &expected)
    });
}

/// Builds a room with a floor and a zone, a still player, and a bot that moves to the right.
fn room(zone: Zone, player: Point, bot: Area) -> Scenario {
    let mut runner = sphere();
    runner.character.invincible = false;
    let mut scenario = scenario(runner, read_weapon(Vec::new()).value);
    let character = &mut scenario
        .player
        .as_mut()
        .expect("it is there")
        .value
        .character;
    character.hitbox.height = 2.0 * HALF;
    character.hitbox.radius = 60.0;
    character.eye_height = 70.0;
    character.movement = Movement {
        gravity: 1470.0,
        ..Movement::default()
    };
    let floor = Solid {
        shape: Shape::Box,
        position: Point::new(0.0, 0.0, 50.0),
        rotation: Rotation::default(),
        size: Point::new(9000.0, 9000.0, 100.0),
        surface: Surface::Wall,
    };
    let map = Map {
        solids: vec![floor],
        player_spawns: vec![Spawn {
            position: player,
            ..Spawn::default()
        }],
        spawn_groups: vec![SpawnGroup {
            path: None,
            bots: vec![NAME.to_owned()],
            areas: vec![bot],
        }],
        zones: vec![zone],
        ..Map::default()
    };
    scenario.geometry = Some(Sourced::unsourced(map));
    scenario
}

/// Converts a scenario, and returns its map with the records of its first bot.
fn converted(scenario: &Scenario) -> (Map, Profile) {
    let new = write::write(scenario, Effort::Quick, &mut Report::default());
    let files = new.expect("the scenario can be written").parts;
    let name = |class: &Class| {
        let mut files = files.iter();
        let file = files.find(|file| file.extension == class.extension);
        file.expect("there is such a file").name.clone()
    };
    let map = with_files(&files, |files| map::read(&name(&MAP), files));
    let bot = with_files(&files, |files| files.load(&BOT, &[], &name(&BOT)));
    (map.convert(&[], false).value, bot)
}

/// Builds a zone that is not turned.
fn zone(position: Point, size: Point, effect: Effect) -> Zone {
    Zone {
        position,
        rotation: Rotation::default(),
        size,
        effect,
    }
}

/// Where a bot appears that meets nobody.
fn far_away() -> Area {
    Area {
        position: Point::new(4000.0, 4000.0, 400.0),
        ..Area::default()
    }
}

/// A still player who stands in a jump pad gets the same speed at once, although the new body is smaller
/// and its eyes are in another place.
#[test]
fn players_are_thrown_as_before() {
    let place = Point::new(0.0, 0.0, 100.0 + HALF + 20.0);
    let peak = Effect::Throw(Point::new(300.0, 200.0, 900.0));
    let pad = zone(
        Point::new(0.0, 0.0, 110.0),
        Point::new(200.0, 200.0, 20.0),
        peak,
    );
    let scenario = room(pad, place, far_away());
    let map = &scenario.geometry.as_ref().expect("it is there").value;
    let player = scenario.player.as_ref().expect("it is there");
    let mut character = player.value.character.clone();
    let play = |character: &_, map: &Map| {
        let spawn = &map.player_spawns[0];
        Fate::of_player(character, spawn, map, &Obstacles::of(map)).expect("there are zones")
    };
    let before = play(&character, map);
    let (new, _) = converted(&scenario);
    character.hitbox.height = 2.0 * AIMBEAST.common_bodies.half_player;
    character.hitbox.radius = AIMBEAST.common_bodies.player_radius;
    let after = play(&character, &new);
    let [before, after] = [before, after].map(|fate| fate.throws[0].speed);
    assert!(
        (after - before).length() < 0.05 * before.length(),
        "{after:?} {before:?}"
    );
    assert!(before.z > 1000.0, "{before:?}");
}

/// Builds a room in which two jump pads throw a player without keys back and forth along an invisible wall, between
/// an invisible floor and an invisible ceiling. The body of the source fits between these, but no other one.
fn low_room() -> Scenario {
    let size = Point::new(100.0, 400.0, 100.0);
    let pads = [-1.0, 1.0].map(|side| {
        let peak = Point::new(-15000.0 * side, 2000.0, 2000.0);
        zone(
            Point::new(1000.0 * side, 0.0, 450.0),
            size,
            Effect::Throw(peak),
        )
    });
    let [first, second] = pads;
    let mut scenario = room(first, Point::new(-1000.0, 0.0, 420.0), far_away());
    let map = &mut scenario.geometry.as_mut().expect("it is there").value;
    map.zones.push(second);
    let clip = |middle: Point, size: Point| Solid {
        position: middle,
        size,
        surface: Surface::CharacterClip,
        ..map.solids[0].clone()
    };
    let slab = Point::new(6000.0, 4000.0, 150.0);
    let walls = [
        clip(Point::new(0.0, 0.0, 325.0), slab),
        clip(Point::new(0.0, 0.0, 635.0), slab),
        clip(
            Point::new(0.0, 100.0, 500.0),
            Point::new(6000.0, 100.0, 300.0),
        ),
    ];
    map.solids.extend(walls);
    let character = &mut scenario
        .player
        .as_mut()
        .expect("it is there")
        .value
        .character;
    character.hitbox.height = 60.0;
    character.hitbox.radius = 2.0;
    character.eye_height = 40.0;
    character.movement.gravity = 24.5;
    scenario
}

/// A player whom jump pads throw back and forth in a way that is too low for the new body gets a tunnel. So the player
/// turns around as often, and the eyes get as low and as high within the gap of 2 cm around each body.
#[test]
fn low_ways_get_a_tunnel() {
    let scenario = low_room();
    let map = &scenario.geometry.as_ref().expect("it is there").value;
    let player = scenario.player.as_ref().expect("it is there");
    let mut character = player.value.character.clone();
    let play = |character: &Character, map: &Map| {
        let spawn = &map.player_spawns[0];
        let fate = Fate::of_player(character, spawn, map, &Obstacles::of(map));
        let fate = fate.expect("there are zones");
        let floor = map.solids[0].position.z - character.eye_height;
        let heights = fate.way.expect("it is somewhere").map(|end| end.z - floor);
        (fate.throws.len() as f64, heights)
    };
    let (count, heights) = play(&character, map);
    let (new, _) = converted(&scenario);
    character.hitbox.height = 2.0 * AIMBEAST.common_bodies.half_player;
    character.hitbox.radius = AIMBEAST.common_bodies.player_radius;
    character.eye_height = AIMBEAST.common_bodies.eye_height;
    let (new_count, new_heights) = play(&character, &new);
    assert!(count > 500.0, "{count}");
    assert!(
        (new_count / count - 1.0).abs() < 0.05,
        "{new_count} {count}"
    );
    let mut pairs = heights.iter().zip(new_heights);
    let is_same = pairs.all(|(old, new)| (old - new).abs() < 2.01);
    assert!(is_same, "{new_heights:?} {heights:?}");
}

/// Returns how often a body is thrown. Two pads that throw it in the same frame, because it lands on both, count once.
fn bounces(fate: &Fate) -> f64 {
    let mut places: Vec<_> = fate.throws.iter().map(|thrown| thrown.place).collect();
    places.dedup();
    places.len() as f64
}

/// A wide jump pad throws to its point from everywhere. Many launch pads do about the same, and no bot
/// falls between them.
#[test]
fn wide_pads_throw_to_their_point() {
    let start = Area {
        position: Point::new(0.0, 0.0, 800.0),
        size: Point::new(1800.0, 1800.0, 10.0),
        ..Area::default()
    };
    let peak = Point::new(0.0, 0.0, 1100.0);
    let size = Point::new(2000.0, 2000.0, 50.0);
    let pad = zone(Point::new(0.0, 0.0, 125.0), size, Effect::Throw(peak));
    let mut scenario = room(pad, Point::new(-4000.0, 0.0, 200.0), start);
    let bot = scenario.bots.value.kinds[0].profile.as_mut();
    let bot = &mut bot.expect("it is there").value;
    bot.patterns.clear();
    bot.character.movement = Movement {
        gravity: 980.0,
        ..Movement::default()
    };
    let bot = bot.clone();
    let (new, _) = converted(&scenario);
    let map = &scenario.geometry.as_ref().expect("it is there").value;
    assert!((40..=96).contains(&new.zones.len()), "{}", new.zones.len());
    let new = Map {
        zones: new.zones,
        ..map.clone()
    };
    let fates = [map, &new]
        .map(|map| Fate::of_bot(NAME, &bot, map, &Obstacles::of(map)).expect("there are zones"));
    for thrown in &fates[1].throws {
        let way = thrown.speed * (thrown.speed.z / 980.0);
        let miss = thrown.place + way - peak;
        assert!(miss.x.hypotenuse(miss.y) < 300.0, "{thrown:?} {miss:?}");
    }
    let [before, after] = fates.each_ref().map(bounces);
    assert!((after / before - 1.0).abs() < 0.1, "{after} {before}");
}

/// A bot that gets into a teleporter gets to the same place. One that waits is left out.
#[test]
fn bots_are_moved_as_before() {
    let place = Point::new(0.0, 0.0, 400.0);
    let start = Area {
        position: place,
        ..Area::default()
    };
    let player = Point::new(-3000.0, 0.0, 200.0);
    for (delay, count) in [(0.0, 1), (5.0, 0)] {
        let passage = Passage {
            place: Point::new(1000.0, -700.0, 300.0),
            rise: 1.0,
            rotation: Rotation::from_degrees(0.0, 0.0, 70.0),
            delay,
        };
        let door = zone(
            place,
            Point::new(500.0, 500.0, 500.0),
            Effect::Move(passage),
        );
        let scenario = room(door, player, start);
        let height = sphere().character.hitbox.height;
        let (new, _) = converted(&scenario);
        assert_eq!(new.zones.len(), count);
        for zone in new.zones {
            let Effect::Move(found) = zone.effect else {
                panic!("it moves the bot");
            };
            let expected = passage.place + Point::new(0.0, 0.0, height);
            assert!((found.place - expected).length() < 0.01, "{found:?}");
            assert!((zone.position - place).length() < 0.01);
        }
    }
}

/// A bot that a zone kills gets a life time, and one that a zone seldom meets does not.
#[test]
fn killed_bots_have_a_life_time() {
    let place = Point::new(0.0, 0.0, 400.0);
    let harm = Effect::Hurt(Harm {
        damage: f64::INFINITY,
        pause: 0.0,
        spares_player: true,
    });
    let player = Point::new(-3000.0, 0.0, 200.0);
    for (distance, lives) in [(0.0, false), (3000.0, true)] {
        let size = Point::new(500.0, 500.0, 500.0);
        let scenario = room(
            zone(place + Point::new(distance, 0.0, 0.0), size, harm),
            player,
            Area {
                position: place,
                ..Area::default()
            },
        );
        let (new, bot) = converted(&scenario);
        assert_eq!(new.zones, []);
        assert_eq!(bot.flag("LifeTime?"), !lives, "{distance}");
    }
}

/// A bot that a zone hurts more than anybody may be hurt in a run ends it there, and dies nowhere before (0x14106bbf0 and 0x1411f1fb0 of the source, `AB_M_BOT` 51258). A
/// weaker zone does what it did.
#[test]
fn zones_above_the_limit_end_the_run() {
    let place = Point::new(0.0, 0.0, 400.0);
    let harm = |damage| {
        Effect::Hurt(Harm {
            damage,
            pause: 0.0,
            spares_player: false,
        })
    };
    let player = Point::new(-3000.0, 0.0, 200.0);
    let size = Point::new(500.0, 500.0, 500.0);
    let start = Area {
        position: place,
        ..Area::default()
    };
    for (damage, ends) in [(100_000.0, true), (50_000.0, false)] {
        let mut scenario = room(zone(place, size, harm(damage)), player, start);
        scenario.damage_limit = Sourced::unsourced(Some(50_000.0));
        let new = write::write(&scenario, Effort::Quick, &mut Report::default());
        let files = new.expect("the scenario can be written").parts;
        let name = |class: &Class| {
            let file = files.iter().find(|file| file.extension == class.extension);
            file.expect("there is such a file").name.clone()
        };
        let map = with_files(&files, |files| files.load(&MAP, &[], &name(&MAP)));
        let bot = with_files(&files, |files| files.load(&BOT, &[], &name(&BOT)));
        let found: Vec<_> = blocks(&map, "Objects")
            .filter(|(name, _)| name == "End_Game_Block")
            .collect();
        assert_eq!(found.len(), usize::from(ends), "{damage}");
        assert_eq!(bot.flag("LifeTime?"), !ends, "{damage}");
    }
}

/// A zone that kills the player ends the run if that is the only life, and else the next one begins. The upper side of the block goes through the middle of a player whom a teleporter leads into it, because it only notices who touches a side. The file of the
/// character has the version from which on such blocks notice the player at all (`AB_C_Trainer` 6640).
#[test]
fn the_last_life_ends_the_run() {
    let (place, size) = (Point::new(0.0, 0.0, 400.0), Point::new(500.0, 500.0, 500.0));
    let harm = Effect::Hurt(Harm {
        damage: f64::INFINITY,
        pause: 0.0,
        spares_player: false,
    });
    let far = Area {
        position: Point::new(3000.0, 0.0, 200.0),
        ..Area::default()
    };
    let door = Effect::Move(Passage {
        place,
        rise: 0.0,
        rotation: Rotation::default(),
        delay: 0.0,
    });
    let player = Point::new(-3000.0, 0.0, 200.0);
    for (lives, name, leads, top) in [
        (Some(1.0), "End_Game_Block", false, 650.0),
        (Some(1.0), "End_Game_Block", true, 400.0),
        (None, "Kill_Block", false, 650.0),
    ] {
        let mut scenario = room(zone(place, size, harm), player, far);
        let movement = &mut scenario.player.as_mut().expect("there is one").value;
        movement.character.movement.speed = 500.0;
        scenario.player_lives = Sourced::unsourced(lives);
        let map = &mut scenario.geometry.as_mut().expect("there is one").value;
        if leads {
            let at = Point::new(-2000.0, 0.0, 200.0);
            map.zones.push(zone(at, size, door));
        }
        let new = write::write(&scenario, Effort::Quick, &mut Report::default());
        let files = new.expect("the scenario can be written").parts;
        let load = |class: &'static Class| {
            let file = files.iter().find(|file| file.extension == class.extension);
            let name = file.expect("there is such a file").name.clone();
            with_files(&files, |files| files.load(class, &[], &name))
        };
        let map = load(&MAP);
        let mut found = blocks(&map, "Objects").filter(|(found, _)| *found == name);
        let (_, block) = found.next().expect("it has the block");
        let height = block.position.z + block.scale.z * 100.0;
        assert!(
            height <= top && height > top - 30.0,
            "{lives:?} {leads}: {height}"
        );
        assert!(load(&CHARACTER).number("GameVersion") as f32 >= AIMBEAST.play.blocks_reach as f32);
    }
}
