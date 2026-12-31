//! Tests for the copies.

use super::*;
use crate::file::format::{StructArray, Tag, TagValue};
use crate::file::parts::{NamedValue, encode, number, text};
use crate::file::schema;
use contracts::draft::Model;

/// Builds a list of things at some places along the first axis.
pub(super) fn things(list: &'static str, places: &[f32]) -> NamedValue {
    let elements = places.iter().map(|x| {
        vec![Tag {
            name: "Translation".into(),
            array_index: 0,
            value: TagValue::Vector([*x, 0.0, 0.0]),
        }]
    });
    let things = StructArray {
        name: list.into(),
        array_index: 0,
        struct_name: "Transform".into(),
        guid: [0; 16],
        elements: elements.collect(),
    };
    (list, Value::Structs(things))
}

/// Builds a list of structs with one field.
fn structs(list: &'static str, field: &'static str, values: Vec<TagValue>) -> StructArray {
    let elements = values.into_iter().map(|value| {
        vec![Tag {
            name: field.into(),
            array_index: 0,
            value,
        }]
    });
    StructArray {
        name: list.into(),
        array_index: 0,
        struct_name: "Any".into(),
        guid: [0; 16],
        elements: elements.collect(),
    }
}

/// Builds two events with two actions each.
fn events() -> NamedValue {
    let actions = || {
        let what = ["CYCLE BOTS", "POINTS BONUS"].map(|what| TagValue::Str(what.into()));
        TagValue::Structs(structs(
            "EventsTriggered_28_AB",
            "EventTriggered_2_CD",
            what.into(),
        ))
    };
    let events = structs(
        "Events",
        "EventsTriggered_28_AB",
        vec![actions(), actions()],
    );
    ("Events", Value::Structs(events))
}

/// Returns the content of a file that the scenario names. The bot also names a movement that it does not use.
fn part(name: &FileName) -> Option<Vec<u8>> {
    let (class, records): (&Class, Vec<NamedValue>) = match name.to_string().as_str() {
        "Old Me.char" => (&schema::CHARACTER, vec![("Weapon", text("gun"))]),
        "gun.weap" => (
            &schema::WEAPON,
            vec![
                ("FireRate", number(120.0)),
                (
                    "RecoilPattern",
                    Value::Structs(structs("RecoilPattern", "", Vec::new())),
                ),
            ],
        ),
        "other.weap" => (&schema::WEAPON, vec![("FireRate", number(60.0))]),
        "Old Bot.bot" => (
            &schema::BOT,
            vec![
                ("MovementProfile01", text("way")),
                ("MovementProfile02", text("unused")),
                ("MovementProfilesCount", number(1.0)),
                ("CanShoot?", Value::Bool(false)),
                ("Health", number(100.0)),
            ],
        ),
        "way.lmp" | "unused.lmp" => (&schema::MOVEMENT, vec![("CanJump?", Value::Bool(true))]),
        "Room.map" => (
            &schema::MAP,
            vec![
                ("Objects", Value::Strs(Vec::new())),
                things("ObjectsTransform", &[]),
                ("AISpawnPoints", Value::Strs(vec!["a".into(), "a".into()])),
                things("AISpawnPointsTransform", &[100.0, 200.0]),
                ("AISpawnPointsGroups", Value::Ints(vec![1, 2])),
                things("PSpawnPointsTransform", &[0.0]),
                things("Teleporters", &[500.0, 600.0]),
            ],
        ),
        _ => return None,
    };
    Some(encode(class, records).expect("the records are small"))
}

/// Changes a copy with the name "New" of a scenario.
fn change(changes: &[Change]) -> Result<Draft, Box<dyn Error>> {
    let records = vec![
        ("CharacterProfile", text("Old Me")),
        ("Map", text("Room")),
        ("Bots", Value::Strs(vec!["gone".into(), "Old Bot".into()])),
        ("BotsGroups", Value::Ints(vec![1, 2])),
        ("BotsWeight", Value::Floats(vec![1.0])),
        events(),
        ("BotNumber", Value::Int(2)),
        ("TimeLimit", number(60.0)),
        (VERSION, number(1.0)),
    ];
    let scenario = encode(&SCENARIO, records)?;
    let order = Order {
        name: "New",
        changes,
    };
    edit(parse(&scenario, &SCENARIO)?, "Old", &part, order)
}

/// Builds the change of a setting.
fn set(group: &str, key: &str, value: &str) -> Change {
    Change::Set {
        group: group.to_owned(),
        key: key.to_owned(),
        value: value.to_owned(),
    }
}

/// Returns the value of a setting in a sheet.
fn value(draft: &Draft, group: &str, key: &str) -> Option<String> {
    let mut groups = draft.sheet.groups.iter();
    let group = groups.find(|it| it.id == group)?;
    let field = group.fields.iter().find(|field| field.key == key)?;
    Some(field.value.clone())
}

/// Returns the names of the items in a sheet, and where they are ahead.
fn items(draft: &Draft) -> Vec<(String, f64)> {
    let items = draft.sheet.items.iter();
    items
        .map(|item| (item.name.clone(), item.middle[0]))
        .collect()
}

/// All files that the game uses get new names, and name each other by those. A file that is missing keeps its name.
#[test]
fn copies_have_their_own_files() {
    let draft = change(&[]).expect("nothing changes");
    let mut names: Vec<_> = draft.files.parts.iter().map(Part::file_name).collect();
    names.sort();
    let wanted = [
        "New - Room.map",
        "New - gun.weap",
        "New - way.lmp",
        "New Bot.bot",
        "New Me.char",
    ];
    assert_eq!(names, wanted);
    let copy = parse(&draft.files.content, &SCENARIO).expect("it was written now");
    let mut copy = Stored {
        class: &SCENARIO,
        name: "New".to_owned(),
        object: copy,
    };
    let links: Vec<_> = copy.names().iter().map(|(_, it)| it.to_string()).collect();
    assert_eq!(links, ["New Me", "New - Room", "gone", "New Bot"]);
}

/// Settings keep their kinds, and values of another kind are refused.
#[test]
fn settings_change() {
    let changes = [
        set("top", "TimeLimit", "30.5"),
        set("top", "BotNumber", "3"),
        set("way.lmp", "CanJump?", "false"),
    ];
    let draft = change(&changes).expect("the settings are there");
    assert_eq!(value(&draft, "top", "TimeLimit").as_deref(), Some("30.5"));
    assert_eq!(value(&draft, "top", "BotNumber").as_deref(), Some("3"));
    let can_jump = value(&draft, "way.lmp", "CanJump?");
    assert_eq!(can_jump.as_deref(), Some("false"));
    assert_eq!(value(&draft, "top", VERSION), None);
    let wrong = [
        set("top", "BotNumber", "2.5"),
        set("top", "TimeLimit", "long"),
        set("top", "Nothing", "1"),
        set("top", "Bots", "x"),
        set("top", VERSION, "2"),
        set("unused.lmp", "CanJump?", "false"),
    ];
    for wrong in wrong {
        assert!(change(&[wrong]).is_err());
    }
}

/// Another weapon comes into the copy as soon as the player has it, and the old one is gone.
#[test]
fn links_change() {
    let changes = [
        set("Old Me.char", "Weapon", "other"),
        set("other.weap", "FireRate", "90"),
    ];
    let draft = change(&changes).expect("the files are there");
    let rate = value(&draft, "other.weap", "FireRate");
    assert_eq!(rate.as_deref(), Some("90"));
    assert_eq!(value(&draft, "gun.weap", "FireRate"), None);
}

/// Returns the names and the settings of all entries of a list in a group.
fn entries(draft: &Draft, group: &str) -> Vec<(String, Vec<String>)> {
    let mut groups = draft.sheet.groups.iter();
    let group = groups.find(|it| it.id == group).expect("it is there");
    let entries = group.lists[0].entries.iter().map(|entry| {
        let values = entry.fields.iter().map(|field| field.value.clone());
        (entry.name.clone(), values.collect())
    });
    entries.collect()
}

/// Builds the changes that make a list longer, or shorter at a position.
fn resize(group: &str, list: &str, index: Option<usize>) -> Change {
    let [group, list] = [group, list].map(str::to_owned);
    match index {
        Some(index) => Change::Shrink { group, list, index },
        None => Change::Grow { group, list },
    }
}

/// A new bot has a file of its own, and takes its group and weight along when it goes.
#[test]
fn bots_come_and_go() {
    let more = resize("top", "Bots", None);
    let changes = [
        more.clone(),
        set("Old Bot 2.bot", "Health", "7"),
        set("top", "BotsWeight:2", "0.5"),
    ];
    let draft = change(&changes).expect("the bots are there");
    let all = entries(&draft, "top");
    assert_eq!(all[1].1, ["Old Bot", "2", "1"]);
    assert_eq!(all[2].1, ["Old Bot 2", "2", "0.5"]);
    let health = |bot| value(&draft, bot, "Health");
    assert_eq!(health("Old Bot.bot").as_deref(), Some("100"));
    assert_eq!(health("Old Bot 2.bot").as_deref(), Some("7"));
    let names: Vec<_> = draft.files.parts.iter().map(Part::file_name).collect();
    assert!(names.contains(&"New Bot 2.bot".to_owned()));
    let less = |index| resize("top", "Bots", Some(index));
    let draft = change(&[more, less(1), less(0)]).expect("two bots can go");
    assert_eq!(entries(&draft, "top")[0].1, ["Old Bot 2", "2", "1"]);
    for wrong in [vec![less(2)], vec![less(0), less(0)]] {
        assert!(change(&wrong).is_err());
    }
}

/// Settings of events and of their actions change alone, and events cannot be added.
#[test]
fn events_change() {
    let key = "Events:1:EventsTriggered:0:EventTriggered";
    let draft = change(&[set("top", key, "SWITCH WEAPON")]).expect("it is there");
    let events = &draft.sheet.groups[0].lists[1].entries;
    let actions = events.iter().flat_map(|event| &event.lists[0].entries);
    let actions: Vec<_> = actions
        .map(|action| action.fields[0].value.as_str())
        .collect();
    let [old, new, points] = ["CYCLE BOTS", "SWITCH WEAPON", "POINTS BONUS"];
    assert_eq!(actions, [old, points, new, points]);
    assert_eq!(events[1].lists[0].entries[0].fields[0].key, key);
    for wrong in [
        resize("top", "Events", None),
        resize("top", "Events", Some(0)),
        set("top", "Events:2:EventsTriggered:0:EventTriggered", "x"),
        set("top", "Events:0:EventsTriggered", "x"),
        set("top", "Events:0", "x"),
    ] {
        assert!(change(&[wrong]).is_err());
    }
}

/// A recoil pattern grows by points that are numbers.
#[test]
fn patterns_change() {
    let more = || resize("gun.weap", "RecoilPattern", None);
    let less = resize("gun.weap", "RecoilPattern", Some(0));
    let key = "RecoilPattern:0:1";
    let changes = [more(), set("gun.weap", key, "-40"), more(), less.clone()];
    let draft = change(&changes).expect("the list is there");
    let expected = ["0", "-40"].map(str::to_owned).to_vec();
    assert_eq!(
        entries(&draft, "gun.weap"),
        [("Point 1".to_owned(), expected)]
    );
    assert!(change(&[less]).is_err());
    assert!(change(&[more(), set("gun.weap", key, "up")]).is_err());
    assert!(change(&[more(), set("gun.weap", "RecoilPattern:0:2", "1")]).is_err());
}

/// Something new is where it is wanted, in the list of its kind.
#[test]
fn items_are_added() {
    let add = |kind: &str| Change::Add {
        kind: kind.to_owned(),
        middle: [10.0, 20.0, 30.0],
    };
    let draft = change(&[add("cube"), add("ramp"), add("bots")]).expect("the lists are there");
    let new = draft.sheet.items.iter();
    let new: Vec<_> = new
        .filter(|item| item.middle == [10.0, 20.0, 30.0])
        .collect();
    let names: Vec<_> = new.iter().map(|item| item.name.as_str()).collect();
    assert_eq!(names, ["SM_Cube_1x1", "SM_Angle_1x1_B", "Bots of group 1"]);
    assert_eq!(new[0].size, [100.0; 3]);
    assert_eq!(draft.sheet.kinds.len(), 7);
    for wrong in ["player", "wall", "tree"] {
        assert!(change(&[add(wrong)]).is_err(), "{wrong}");
    }
}

/// Spawn points of a shape are for the group of the first bot, and can replace the old ones of that group.
#[test]
fn spawn_points_replace_the_old_ones() {
    let count = |is_only| {
        let places = vec![[10.0, 20.0, 30.0], [10.0, 80.0, 30.0]];
        let draft = change(&[Change::Spawns { places, is_only }]).expect("the lists are there");
        let items = draft.sheet.items.iter();
        items.filter(|item| item.name == "Bots of group 1").count()
    };
    assert!(count(false) > 2);
    assert_eq!(count(true), 2);
}

/// Spawn points of a shape know which change made them, and bring the old ones back when they go.
#[test]
fn spawn_points_can_be_taken_back() {
    let spawns = |y: f64, is_only| Change::Spawns {
        places: vec![[10.0, y, 30.0], [10.0, 80.0, 30.0]],
        is_only,
    };
    let copy = Change::Copy {
        item: "AISpawnPoints:0".to_owned(),
    };
    let drop = |change| Change::Drop { change };
    let hosts = |changes: &[Change]| {
        let draft = change(changes).expect("the lists are there");
        let items = draft.sheet.items.into_iter();
        let hosts = items.filter(|item| item.name.starts_with("Bots of"));
        hosts
            .map(|item| (item.name, item.middle, item.change))
            .collect::<Vec<_>>()
    };
    let old = hosts(&[]);
    let new = hosts(&[spawns(20.0, true), spawns(40.0, false)]);
    let made: Vec<_> = new.iter().filter_map(|(.., change)| *change).collect();
    assert_eq!(made, [0, 0, 1, 1]);
    let sorted = |mut hosts: Vec<(String, [f64; 3], Option<usize>)>| {
        hosts.sort_by(|a, b| a.0.cmp(&b.0).then(a.1[0].total_cmp(&b.1[0])));
        hosts
    };
    let both = [spawns(20.0, true), spawns(40.0, false)];
    let gone = hosts(&[&both[..], &[drop(1), drop(0)]].concat());
    assert_eq!(sorted(gone), sorted(old.clone()));
    let late = hosts(&[&both[..1], &[copy, drop(0)]].concat());
    assert_eq!(late.len(), old.len() + 1);
    let again = hosts(&[&both[..1], &[drop(0), spawns(50.0, true)]].concat());
    assert_eq!(
        again.iter().filter_map(|it| it.2).collect::<Vec<_>>(),
        [2, 2]
    );
    assert_eq!(again.len(), old.len() - replaced(&old) + 2);
}

/// Counts the spawn points of the first group.
fn replaced(hosts: &[(String, [f64; 3], Option<usize>)]) -> usize {
    let hosts = hosts.iter();
    hosts.filter(|(name, ..)| name == "Bots of group 1").count()
}

/// Spawn points keep their groups when others are copied or removed. Teleporters cannot be removed.
#[test]
fn items_change() {
    let item = "AISpawnPoints:0".to_owned();
    let changes = [
        Change::Copy { item: item.clone() },
        Change::Remove { item: item.clone() },
        Change::Place {
            item,
            middle: [250.0, 0.0, 0.0],
            size: [1.0; 3],
            turn: [0.0; 3],
        },
    ];
    let draft = change(&changes).expect("the items are there");
    let found = items(&draft);
    assert_eq!(found[0], ("Bots of group 2".to_owned(), 250.0));
    assert_eq!(found[1].0, "Bots of group 1");
    assert_eq!(found[2], ("Player".to_owned(), 0.0));
    let item = "Teleporters:0".to_owned();
    assert!(change(&[Change::Copy { item: item.clone() }]).is_ok());
    assert!(change(&[Change::Remove { item }]).is_err());
    let item = "AISpawnPoints:2".to_owned();
    assert!(change(&[Change::Remove { item }]).is_err());
}

/// Copies of an item stand where they are wanted, know their change, and go away with it. A later change copies the same.
#[test]
fn items_are_copied_into_a_shape() {
    let places: Vec<_> = [0.0, 300.0, 600.0]
        .map(|y| [[10.0, y, 50.0], [100.0, 100.0, 200.0], [0.0, 0.0, 30.0]])
        .to_vec();
    let copies = |of| Change::Copies {
        of,
        places: places.clone(),
    };
    let made = |changes: &[Change]| {
        let draft = change(changes).expect("the lists are there");
        let items = draft.sheet.items.into_iter();
        let made = items.filter(|item| item.change.is_some());
        let made = made.map(|item| (item.name, item.middle[1].round(), item.change));
        made.collect::<Vec<_>>()
    };
    let cubes = |by| {
        [0.0, 300.0, 600.0]
            .map(|y| ("SM_Cube_1x1".to_owned(), y, Some(by)))
            .to_vec()
    };
    let kind = || copies(Model::Kind("cube".to_owned()));
    assert_eq!(made(&[kind()]), cubes(0));
    let drop = |change| Change::Drop { change };
    assert_eq!(made(&[kind(), drop(0)]), []);
    assert_eq!(made(&[kind(), drop(0), copies(Model::Change(0))]), cubes(2));
    let host = copies(Model::Item("AISpawnPoints:0".to_owned()));
    assert_eq!(made(&[host]).len(), 3);
    assert!(change(&[copies(Model::Change(0))]).is_err());
    assert!(change(&[copies(Model::Item("StaticMeshes:999".to_owned()))]).is_err());
}

/// Only "Invisible walls" shows what kills the player or ends the run, so nothing else lets somebody select it.
#[test]
fn deadly_blocks_are_hidden() {
    let classes = [
        "/Game/SM_Cube_1x1.SM_Cube_1x1_C",
        "/Game/Kill_Block.Kill_Block_C",
        "/Game/End_Game_Block.End_Game_Block_C",
    ];
    let records = vec![
        ("Objects", Value::Strs(classes.map(Into::into).to_vec())),
        things("ObjectsTransform", &[0.0, 100.0, 200.0]),
    ];
    let map = encode(&schema::MAP, records).expect("the records are small");
    let mut map = parse(&map, &schema::MAP).expect("it is a map");
    let items = Items(&mut map.records, &mut Marks::default()).all();
    let hidden: Vec<_> = items.iter().map(|item| item.is_hidden).collect();
    assert_eq!(hidden, [false, true, true]);
}
