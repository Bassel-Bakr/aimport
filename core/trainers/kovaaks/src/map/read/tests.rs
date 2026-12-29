//! Tests for the places of characters.

use super::*;
use crate::Kovaaks;
use crate::file::kinds::CHARACTER;
use crate::read::map as maps;
use crate::recorded::{Cells, Finding, Row, Table, compare, compare_within};
use contracts::scenario::Scenario;
use contracts::trainer::{Trainer, find_nothing};
use geometry::space::Rotation;

/// A scenario with three bots, of which two share a character.
const SCENARIO: &str = "Timelimit=60\nPlayerProfile=Me\nMapName=m.json\nMapScale=2\n\
    AddedBots=a.bot;b.bot;mix.rot\nPlayerTeam=1\nBotTeams=2;4;2\n\
    [Bot Profile]\nName=a\nCharacterProfile=Body\n\
    [Bot Profile]\nName=b\nCharacterProfile=Body\n\
    [Bot Profile]\nName=c\nCharacterProfile=Other\n\
    [Bot Rotation Profile]\nName=mix\nProfileNames=a;c\nProfileWeights=1;1\n\
    [Character Profile]\nName=Me\nMainBBHasHead=false\nSpawnXOffset=-5\n\
    [Character Profile]\nName=Body\nMainBBHasHead=false\n\
    SpawnOffsetMin=X=-10.0 Y=0.0 Z=10.0\nSpawnOffsetMax=X=30.0 Y=0.0 Z=10.0\n\
    [Character Profile]\nName=Other\nMainBBHasHead=false\n[Map Data]\n";

/// Builds the JSON of a spawn point.
fn point(location: &str, yaw: i32, team: i32, characters: &str) -> String {
    format!(
        r#"{{"type":"gameObject","name":"SpawnPoint","location":"{location}",
            "rotation":"0.0, 0.0, {yaw}.0","scale":"0.2, 0.2, 0.2","properties":[
            {{"name":"TeamMask","value":{team}}},
            {{"name":"PermittedCharacterProfiles","value":"{characters}"}}]}}"#
    )
}

/// Reads the test scenario with some objects in its map.
fn read(objects: &[String]) -> Scenario {
    let file = format!(
        "{SCENARIO}{{\"version\":\"1.0.0\",\"objects\":[{}]}}",
        objects.join(",")
    );
    let (scenario, _) = Kovaaks
        .read(file.as_bytes(), "Test", &find_nothing)
        .expect("the test scenario is valid");
    scenario
}

/// Returns the map of a scenario.
fn map(scenario: &Scenario) -> &Sourced<Map> {
    scenario.geometry.as_ref().expect("KovaaKs has a map")
}

/// Teams, permitted characters, offsets and the scale decide where everyone
/// appears. The scale changes the points, but as in the game no offset from them
/// (docs/porting-followup.md, C-018). Each body here is 230 cm high.
#[test]
fn everyone_has_places() {
    let scenario = read(&[
        point("100.0, 50.0, 10.0", 90, 1, ""),
        point("200.0, 60.0, 20.0", 0, 2, ""),
        point("300.0, 70.0, 30.0", 0, 2, "Other, Another"),
        point("400.0, 80.0, 40.0", 0, 4, ""),
        point("500.0, 90.0, 50.0", 0, 0, ""),
    ]);
    let found = map(&scenario);
    assert_eq!(found.caveats, [""; 0]);
    let map = &found.value;
    assert_eq!(map.player_spawns.len(), 1);
    let player = map.player_spawns[0];
    assert_eq!(player.position, Point::new(195.0, 100.0, 250.0));
    let front = player.rotation.apply(Point::new(1.0, 0.0, 0.0));
    assert!((front - Point::new(0.0, 1.0, 0.0)).length() < 1e-9);
    let names: Vec<_> = map.spawn_groups.iter().map(|group| &group.bots).collect();
    assert_eq!(names, [&["a"], &["b"], &["c"]]);
    let places = |index: usize| {
        let areas = map.spawn_groups[index].areas.iter();
        areas.map(|area| (area.position, area.size)).collect()
    };
    let places: Vec<Vec<_>> = (0..3).map(places).collect();
    let size = Point::new(40.0, 0.0, 0.0);
    assert_eq!(places[0], [(Point::new(410.0, 120.0, 280.0), size)]);
    assert_eq!(places[1], [(Point::new(810.0, 160.0, 320.0), size)]);
    let none = Point::default();
    let points = [(400.0, 120.0, 270.0), (600.0, 140.0, 290.0)];
    assert_eq!(
        places[2],
        points.map(|(x, y, z)| (Point::new(x, y, z), none))
    );
}

/// Props that only look good are built beside and behind the player and behind the bots, but not at the
/// player or close in front of bots.
#[test]
fn props_near_the_player_are_kept_beside_the_bots() {
    let count_prop = |name: &str, location: &str, scale: &str| {
        let prop = format!(
            r#"{{"type":"prop","name":"{name}","location":"{location}",
                "rotation":"0.0, 0.0, 0.0","scale":"{scale}",
                "properties":[{{"name":"EnableCollision","value":false}}]}}"#
        );
        let player = point("0.0, 0.0, 0.0", 0, 1, "");
        let bot = point("1000.0, 0.0, 0.0", 0, 2, "");
        let scenario = read(&[player, bot, prop]);
        let found = map(&scenario);
        let is_left_out = found.caveats.contains(&TOO_NEAR);
        (found.value.solids.len(), is_left_out)
    };
    let count = |location: &str| count_prop("Crate", location, "0.2, 0.2, 0.2");
    assert_eq!(count("0.0, 0.0, 100.0"), (0, true));
    assert_eq!(count("150.0, 0.0, 100.0"), (0, true));
    assert_eq!(count("0.0, 150.0, 100.0"), (1, false));
    assert_eq!(count("-150.0, 0.0, 100.0"), (1, false));
    assert_eq!(count("600.0, 0.0, 100.0"), (1, false));
    let window = |x: &str| {
        let place = format!("{x}, 0.0, -1000.0");
        count_prop("Window", &place, "0.01, 4.0, 8.0")
    };
    assert_eq!(window("1050.0"), (1, false));
    assert_eq!(window("950.0"), (0, true));
}

/// The middle of a body is above its point by its whole height, which the scale of the map
/// does not change. A ball is at least as high as it is wide. With a head it is lower by half of
/// what the head adds, and the eyes are at the head.
#[test]
fn bodies_are_above_their_points() {
    let points = [
        point("0.0, 0.0, 10.0", 0, 1, ""),
        point("0.0, 0.0, 10.0", 0, 2, ""),
    ];
    let head = "MainBBHasHead=true\nMainBBHeadRadius=20\nMainBBHeadOffset=-6\n";
    for (body, middle, eyes) in [
        ("MainBBHeight=200\n".to_owned(), 220.0, 15.0),
        (format!("MainBBHeight=200\n{head}"), 203.0, 129.0),
        (
            "MainBBType=Spheroid\nMainBBHeight=80\nMainBBRadius=30\n".to_owned(),
            100.0,
            15.0,
        ),
        (
            "MainBBType=Spheroid\nMainBBHeight=60\nMainBBRadius=50\n".to_owned(),
            120.0,
            15.0,
        ),
    ] {
        let camera = "CameraOffset=X=0.0 Y=0.0 Z=15.0\n";
        let file = format!(
            "PlayerProfile=Me\nMapName=m.json\nMapScale=2\nAddedBots=a.bot\nPlayerTeam=1\n\
             BotTeams=2\n[Bot Profile]\nName=a\nCharacterProfile=Me\n\
             [Character Profile]\nName=Me\nMainBBHasHead=false\n{body}{camera}[Map Data]\n{{\"version\":\"1.0.0\",\"objects\":[{}]}}",
            points.join(",")
        );
        let scenario = Kovaaks.read(file.as_bytes(), "Test", &find_nothing);
        let (scenario, _) = scenario.expect("the test scenario is valid");
        let map = map(&scenario);
        assert_eq!(map.value.player_spawns[0].position.z, middle, "{body}");
        assert_eq!(
            map.value.spawn_groups[0].areas[0].position.z, middle,
            "{body}"
        );
        let player = scenario.player.expect("the player is there").value;
        assert_eq!(player.character.eye_height, eyes, "{body}");
    }
}

/// Bots without a place of their own use those of other bots, or else those
/// of the player.
#[test]
fn bots_always_have_places() {
    let player = point("100.0, 0.0, 0.0", 0, 1, "");
    let other = point("200.0, 0.0, 0.0", 0, 4, "Nobody");
    for (objects, expected) in [(vec![player.clone(), other], 410.0), (vec![player], 210.0)] {
        let scenario = read(&objects);
        let map = map(&scenario);
        let caveats = map.caveats.join(" ");
        assert!(caveats.contains("so they use others"), "{caveats}");
        let place = map.value.spawn_groups[0].areas[0];
        assert_eq!(place.position.x, expected);
    }
    assert_eq!(map(&read(&[])).value, Map::default());
}

/// A body appears where the settings of its character say, with the lowest and the highest
/// random numbers.
#[test]
fn bodies_appear_where_the_game_puts_them() {
    Table::read("c015_c018_place").check(&[], 0, |row| {
        let step = Step::read(&row.settings(&CHARACTER, &[("MainBBHasHead", "false")]));
        let [low, high] = ["lowest dice", "highest dice"].map(|key| row.point(key).axes());
        let ends = [-0.5, 0.5].map(|end| (step.to_body() + step.size * end).axes());
        let lowest = [0, 1, 2].map(|axis| low[axis].min(high[axis]));
        let highest = [0, 1, 2].map(|axis| low[axis].max(high[axis]));
        compare(&ends.concat(), &[lowest, highest].concat())
    });
}

/// A turn or the size of a spawn point does not change where a body appears. It looks where the
/// spawn point does.
#[test]
fn turned_points_do_not_turn_the_distance() {
    Table::read("c018_turned_place").check(&[], 0, |row| {
        let [pitch, yaw, roll] = row.point("pitch,yaw,roll of the spawn point").axes();
        let [location, scale] = ["place of the spawn point", "scale"].map(|key| row.text(key));
        let object = format!(
            r#"{{"type":"gameObject","name":"SpawnPoint","location":"{location}",
                "rotation":"{roll}, {pitch}, {yaw}","scale":"{scale}","properties":[]}}"#
        );
        let offset = offset(row);
        let height = row.text("MainBBHeight");
        let file = format!(
            "PlayerProfile=Me\nMapName=m.json\nAddedBots=a.bot\n[Bot Profile]\nName=a\n\
             CharacterProfile=Me\n[Character Profile]\nName=Me\nMainBBHeight={height}\n\
             MainBBHasHead=false\n{offset}\n[Map Data]\n{{\"version\":\"1.0.0\",\"objects\":[{object}]}}"
        );
        let scenario = Kovaaks.read(file.as_bytes(), "Test", &find_nothing);
        let (scenario, _) = scenario.expect("the test scenario is valid");
        let Some(group) = map(&scenario).value.spawn_groups.first() else {
            return Finding::Different("nothing".to_owned());
        };
        let area = group.areas[0];
        let dice = Point::from([0, 1, 2].map(|axis| row.dice()[axis] - 0.5));
        let place = area.position + area.size.scaled(dice);
        let turn = turn_to(area.rotation, row.point("pitch,yaw,roll of the body"));
        let found = [&place.axes()[..], &[turn]].concat();
        let expected = row.point("place of the body").axes();
        compare_within(2e-3, &found, &[&expected[..], &[0.0]].concat())
    });
}

/// Returns how far the axes of a turn are from those of one by its pitch, yaw and roll.
fn turn_to(turn: Rotation, other: Point) -> f64 {
    let [pitch, yaw, roll] = other.axes();
    let other = Rotation::from_degrees(roll, pitch, yaw).axes();
    let axes = turn.axes().into_iter().zip(other);
    axes.map(|(one, other)| (one - other).length()).sum()
}

/// Returns the place and the scale of the volume with the mesh of the game, from 0 to 100 cm along each axis, whose box is
/// the one of a row with any mesh.
fn volume_of(row: &Row) -> [Point; 2] {
    let keys = [
        "place of the volume",
        "scale of the volume",
        "middle of its mesh",
        "half size of its mesh",
    ];
    let [place, scale, middle, half] = keys.map(|key| row.point(key));
    let [pitch, yaw, roll] = row.point("pitch,yaw,roll of the volume").axes();
    let turn = Rotation::from_degrees(roll, pitch, yaw);
    [
        place + turn.apply((middle - half).scaled(scale)),
        half.scaled(scale) * (1.0 / 50.0),
    ]
}

/// A body appears anywhere in the turned box of a volume, and then moves along the axes of the
/// map.
#[test]
fn volumes_put_bodies_where_the_game_does() {
    Table::read("c018_volume_place").check(&[], 0, |row| {
        let [pitch, yaw, roll] = row.point("pitch,yaw,roll of the volume").axes();
        let [location, scale] = volume_of(row).map(|point| {
            let [x, y, z] = point.axes();
            format!("{x}, {y}, {z}")
        });
        let layout = maps::read_json(
            &format!(
                r#"{{"version":"1.0.0","objects":[{{"type":"gameObject","name":"SpawnVolume","location":"{location}",
                "rotation":"{roll}, {pitch}, {yaw}","scale":"{scale}"}}]}}"#
            ),
            1.0,
        );
        let ends = ["SpawnOffsetMin", "SpawnOffsetMax"].map(|key| {
            let [x, y, z] = row.point(key).axes();
            (key, format!("X={x} Y={y} Z={z}"))
        });
        let [low, high] = ends.each_ref().map(|(key, end)| (*key, end.as_str()));
        let settings = row.settings(&CHARACTER, &[low, high, ("MainBBHasHead", "false")]);
        let rule = Rule {
            places: vec![0],
            step: Step::read(&settings),
        };
        let area = layout.areas(&rule, 1.0)[0];
        let step = row.point("place of the body") - area.position;
        if !area.reach().contains(step) {
            return Finding::Different("it is out of reach".to_owned());
        }
        let dice = ["dice in the volume", "dice of the offset"].map(|key| {
            let dice = row.dice_of(key);
            Point::new(dice[0], dice[1], dice[2]) - Point::new(0.5, 0.5, 0.5)
        });
        let found =
            area.turn.apply(area.fixed_size().scaled(dice[0])) + area.spread.scaled(dice[1]);
        let turn = turn_to(area.rotation, row.point("pitch,yaw,roll of the view"));
        let found = [&found.axes()[..], &[turn]].concat();
        compare_within(1e-2, &found, &[&step.axes()[..], &[0.0]].concat())
    });
}

/// Returns the settings for the distance between the spawn point of a row and the body.
fn offset(row: &Row) -> String {
    let [low, high] = ["smallest offset", "largest offset"].map(|key| row.point(key).axes());
    let keys: Vec<_> = row.text("keys of the offset").split(", ").collect();
    if let [min, max] = keys[..] {
        let vector = |[x, y, z]: [f64; 3]| format!("X={x} Y={y} Z={z}");
        format!("{min}={}\n{max}={}", vector(low), vector(high))
    } else {
        let lines = keys
            .iter()
            .zip(low)
            .map(|(key, value)| format!("{key}={value}"));
        lines.collect::<Vec<_>>().join("\n")
    }
}

/// The place of a volume is a corner of its box, which turns around it.
#[test]
fn volumes_start_at_a_corner() {
    let layout = maps::read_json(
        r#"{"version":"1.0.0","objects":[{"type":"gameObject","name":"SpawnVolume","location":"100.0, 200.0, 300.0",
        "rotation":"0.0, 0.0, 90.0","scale":"4.0, 2.0, 1.0"}]}"#,
        1.0,
    );
    let area = layout.places[0].area;
    let middle = Point::new(0.0, 400.0, 350.0);
    assert!((area.position - middle).length() < 1e-9, "{area:?}");
    assert_eq!(area.size, Point::new(400.0, 200.0, 100.0));
}
