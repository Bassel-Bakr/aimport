//! Tests for paths of bots.

use super::*;
use crate::editing::edit;
use crate::file::format::Document;
use crate::read::read;
use contracts::draft::{Change, Order};
use contracts::scenario::map::Map;
use geometry::space::off_line;

/// A scenario with two bots that share a character and a spawn point, at twice the size.
const TEXT: &str = "Name=Old\r\nTimelimit=60.0\r\nPlayerProfile=Me\r\nAddedBots=a.bot;b.bot\r\n\
    MapName=m.json\r\nMapScale=2.0\r\nPlayerTeam=1\r\nBotTeams=2\r\n[Bot Profile]\r\nName=a\r\n\
    CharacterProfile=body\r\nDodgeProfileNames=d\r\n[Bot Profile]\r\nName=b\r\nCharacterProfile=body\r\n\
    [Character Profile]\r\nName=Me\r\nMaxHealth=1.0\r\n[Character Profile]\r\nName=body\r\n\
    MaxHealth=5.0\r\nMaxSpeed=300.0\r\nMainBBType=Spheroid\r\nMainBBRadius=30.0\r\nMainBBHeight=60.0\r\n\
    MainBBHasHead=false\r\n[Dodge Profile]\r\nName=d\r\nToggleLeftRight=true\r\n[Map Data]\r\n\
    {\"version\":\"1.0.0\",\"objects\":[\
    {\"type\":\"gameObject\",\"name\":\"SpawnPoint\",\"location\":\"0.0, 0.0, 100.0\",\
    \"rotation\":\"0.0, 0.0, 0.0\",\"scale\":\"1.0, 1.0, 1.0\",\
    \"properties\":[{\"name\":\"TeamMask\",\"value\":1}]},\
    {\"type\":\"gameObject\",\"name\":\"SpawnPoint\",\"location\":\"400.0, 0.0, 100.0\",\
    \"rotation\":\"0.0, 0.0, 0.0\",\"scale\":\"1.0, 1.0, 1.0\",\
    \"properties\":[{\"name\":\"TeamMask\",\"value\":2},\
    {\"name\":\"PermittedCharacterProfiles\",\"value\":\"\"}]}]}";

/// The points of a path in front of the player.
const POINTS: [[f64; 3]; 4] = [
    [900.0, -200.0, 200.0],
    [900.0, 200.0, 200.0],
    [900.0, 200.0, 500.0],
    [900.0, -150.0, 480.0],
];

/// Lets a bot follow points in a scenario, and returns its new text.
fn follow(text: &str, bot: &str, points: &[[f64; 3]]) -> Result<String, String> {
    let mut document = Document::parse(text).expect("the text is valid");
    let changes = [Change::Path {
        bot: bot.to_owned(),
        points: points.to_vec(),
        speed: 512.5,
    }];
    let order = Order {
        name: "New",
        changes: &changes,
    };
    let draft = edit(&mut document, order)?;
    Ok(String::from_utf8(draft.files.content).expect("it is text"))
}

/// Reads the map of a scenario.
fn map(text: &str) -> Map {
    let document = Document::parse(text).expect("the text is valid");
    let (scenario, _) = read(&document, "New").expect("it can be read");
    scenario.geometry.expect("it has a map").value
}

/// Bots appear with their middle in a shape of spawn points, although the game puts them above these.
#[test]
fn bots_appear_in_a_shape() {
    let mut document = Document::parse(TEXT).expect("the text is valid");
    let changes = [Change::Spawns {
        places: vec![[900.0, 0.0, 500.0]],
        is_only: true,
    }];
    let order = Order {
        name: "New",
        changes: &changes,
    };
    let draft = edit(&mut document, order).expect("the map has spawn points");
    let middles: Vec<_> = draft.sheet.items.iter().map(|item| item.middle).collect();
    assert_eq!(middles, [[0.0, 0.0, 200.0], [900.0, 0.0, 440.0]]);
}

/// A bot that is too high for its radius cannot fly along a path.
#[test]
fn high_bots_walk() {
    let high = TEXT.replace("MainBBType=Spheroid", "MainBBType=Cylindrical");
    let high = high.replace("MainBBHeight=60.0", "MainBBHeight=200.0");
    for (text, walkers) in [(TEXT, 0), (high.as_str(), 2)] {
        let mut document = Document::parse(text).expect("the text is valid");
        let order = Order {
            name: "New",
            changes: &[],
        };
        let draft = edit(&mut document, order).expect("nothing changes");
        assert_eq!(draft.sheet.walkers.len(), walkers);
    }
}

/// The bot follows the path in the scenario that comes out, and the other one stays where it was.
#[test]
fn bots_follow_a_path() {
    let text = follow(TEXT, "a", &POINTS).expect("the bot is there");
    let map = map(&text);
    let mut paths = map.spawn_groups.iter().filter(|group| group.path.is_some());
    let group = paths.next().expect("a bot follows a path");
    assert_eq!((group.bots.join(","), paths.count()), ("a".to_owned(), 0));
    let path = &group.path.as_ref().expect("it has one").value;
    assert_eq!(path.speed, 512.5);
    let corners = POINTS.map(Point::from);
    for place in &path.points {
        let ends = corners.iter().zip(corners.iter().cycle().skip(1));
        let off = ends.map(|(one, other)| off_line(*place, *one, *other));
        let off = off.fold(f64::INFINITY, f64::min);
        assert!(off < 3.0, "{place:?} is {off} cm beside the path");
    }
    let start = group.areas[0].position;
    assert!((start - corners[0]).length() < 0.1, "{start:?}");
    assert!((path.points[0] - corners[0]).length() < 10.0);
    let mut others = map.spawn_groups.iter().filter(|group| group.path.is_none());
    assert!(others.all(|group| !group.bots.contains(&"a".to_owned())));
}

/// The app names bots after the slopes along which they fly, but the file does not.
#[test]
fn bots_on_slopes_are_found() {
    let text = follow(TEXT, "a (slope 20 up)", &POINTS).expect("the bot is there");
    assert!(text.contains("CharacterProfile=a path\r\n"), "{text}");
}

/// Everything that the bot does not use stays as it is, to the byte.
#[test]
fn others_keep_their_settings() {
    let text = follow(TEXT, "a", &POINTS).expect("the bot is there");
    let kept = TEXT.split("[Map Data]").next().unwrap_or_default();
    let kept = kept.replace("Name=Old", "Name=New");
    let (start, rest) = kept
        .split_once("[Bot Profile]\r\nName=a\r\n")
        .expect("it is there");
    let (_, rest) = rest
        .split_once("[Bot Profile]")
        .expect("there is another one");
    assert!(text.starts_with(start));
    assert!(text.contains(rest));
    assert!(
        text.contains("{\"name\":\"TeamMask\",\"value\":1}]}"),
        "{text}"
    );
}

/// A second path of the same bot takes the place of the first one.
#[test]
fn paths_can_change() {
    let first = follow(TEXT, "a", &POINTS).expect("the bot is there");
    let lower = POINTS.map(|[x, y, z]| [x, y, z - 50.0]);
    let map = map(&follow(&first, "a", &lower).expect("it is still there"));
    let mut paths = map
        .spawn_groups
        .iter()
        .filter(|group| !group.bots.is_empty());
    let path = paths
        .find_map(|group| group.path.as_ref())
        .expect("it has one");
    let lowest = path
        .value
        .points
        .iter()
        .map(|point| point.z)
        .fold(f64::INFINITY, f64::min);
    assert!((lowest - 150.0).abs() < 3.0, "{lowest}");
}

/// A path without a length, one for a bot that is not there, and one in a Reflex map are refused.
#[test]
fn wrong_paths_are_refused() {
    assert!(follow(TEXT, "c", &POINTS).is_err());
    assert!(follow(TEXT, "a", &POINTS[..2]).is_err());
    let (settings, _) = TEXT.split_once("[Map Data]").expect("it has a map");
    let old = format!("{settings}[Map Data]\r\nreflex map version 8\r\nglobal\r\n");
    let error = follow(&old, "a", &POINTS).expect_err("it has no waypoints");
    assert!(error.contains("Reflex"), "{error}");
}

/// An old map says that it is one until somebody updates it. Then it takes a path, and has the name of a map in the format of
/// now.
#[test]
fn updated_maps_take_paths() {
    let (settings, _) = TEXT.split_once("[Map Data]").expect("it has a map");
    let settings = settings.replace("m.json", "m.map");
    let old = format!(
        "{settings}[Map Data]\r\nreflex map version 8\r\nglobal\r\n\tentity\r\n\t\ttype PlayerSpawn\r\n"
    );
    let path = Change::Path {
        bot: "a".to_owned(),
        points: POINTS.to_vec(),
        speed: 500.0,
    };
    let made = |changes: &[Change]| {
        let mut document = Document::parse(&old).expect("the text is valid");
        let order = Order {
            name: "New",
            changes,
        };
        edit(&mut document, order).expect("the changes are valid")
    };
    let before = made(&[]);
    assert!(before.sheet.is_old && !before.sheet.has_paths);
    let after = made(&[Change::Update, path]);
    assert!(!after.sheet.is_old && after.sheet.has_paths);
    let text = String::from_utf8(after.files.content).expect("it is text");
    assert!(text.contains("MapName=m.json"));
    let groups = map(&text).spawn_groups;
    assert!(groups.iter().any(|group| group.path.is_some()));
}

/// A body that is too high to fly walks at the height of its path, although bodies appear above their spawn points.
#[test]
fn high_bodies_keep_their_height() {
    let text = TEXT.replace("Type=Spheroid", "Type=Cylindrical");
    let text = text.replace("BBHeight=60.0", "BBHeight=300.0");
    let level = POINTS.map(|[x, y, z]| [x + z, y, 150.0]);
    let map = map(&follow(&text, "a", &level).expect("the bot is there"));
    let mut paths = map
        .spawn_groups
        .iter()
        .filter_map(|group| group.path.as_ref());
    let path = &paths.next().expect("a bot follows a path").value;
    let is_level = |point: &Point| (point.z - 150.0).abs() < 0.1;
    assert!(path.points.iter().all(is_level), "{:?}", path.points);
}

/// Makes changes to the scenario, and returns its new text.
fn changed(changes: &[Change]) -> String {
    let mut document = Document::parse(TEXT).expect("the text is valid");
    let order = Order {
        name: "New",
        changes,
    };
    let draft = edit(&mut document, order).expect("the changes are valid");
    String::from_utf8(draft.files.content).expect("it is text")
}

/// A path that is taken back leaves the bots as they were, also if another one was put on top of it. One that replaces
/// it is the only one that is left.
#[test]
fn paths_can_be_taken_back() {
    let path = || Change::Path {
        bot: "a.bot".to_owned(),
        points: POINTS.to_vec(),
        speed: 500.0,
    };
    let sections = |text: &str| text[..text.find("[Map Data]").expect("a map")].to_owned();
    let old = sections(&changed(&[]));
    let drop = |change| Change::Drop { change };
    for changes in [
        vec![path(), drop(0)],
        vec![path(), path(), drop(0), drop(1)],
        vec![path(), path(), drop(1), drop(0)],
    ] {
        let new = changed(&changes);
        assert_eq!(sections(&new), old);
        assert!(!new.contains("Path1_1"));
    }
    let new = changed(&[path(), drop(0), path()]);
    assert_eq!(new.matches("[Character Profile]").count(), 3);
    assert_eq!(new.matches("[Dodge Profile]").count(), 2);
    assert_eq!(new.matches("\"Path1_1\"").count(), 1);
}

/// A bot that may not use its movements gets a path all the same, and stands still again when the path is gone.
#[test]
fn bots_that_stand_still_follow_a_path() {
    let still = "Name=a\r\nNoDodging=true\r\n";
    let text = TEXT.replacen("Name=a\r\n", still, 1);
    let new = follow(&text, "a", &POINTS).expect("the bot is there");
    let groups = map(&new).spawn_groups;
    assert!(groups.iter().any(|group| group.path.is_some()));
    let path = Change::Path {
        bot: "a".to_owned(),
        points: POINTS.to_vec(),
        speed: 300.0,
    };
    let changes = [path, Change::Drop { change: 0 }];
    let order = Order {
        name: "New",
        changes: &changes,
    };
    let mut document = Document::parse(&text).expect("the text is valid");
    let draft = edit(&mut document, order).expect("a path can be taken back");
    let old = String::from_utf8(draft.files.content).expect("it is text");
    assert!(old.contains("NoDodging=true"), "{old}");
}
