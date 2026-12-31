//! Tests for paths in copies, which play the copy.

use crate::editing::edit;
use crate::editing::tests::things;
use crate::file::files::parse;
use crate::file::format::Value;
use crate::file::parts::{NamedValue, encode, fill, number, text};
use crate::file::presets::{BOT_RECORDS, CHARACTER_RECORDS, WEAPON_RECORDS};
use crate::file::schema::{BOT, CHARACTER, Class, MAP, SCENARIO, WEAPON};
use crate::{AIMBEAST, Aimbeast};
use contracts::draft::{Change, Draft, Order};
use contracts::scene::{Show, Wish};
use contracts::trainer::{FileName, Trainer};
use geometry::space::Point;
use simulation::session::finish;

/// Corners of a square in front of the player.
const SQUARE: [[f64; 3]; 4] = [
    [2000.0, -400.0, 300.0],
    [2000.0, -400.0, 1100.0],
    [2000.0, 400.0, 1100.0],
    [2000.0, 400.0, 300.0],
];

/// Count of numbers for each moment of a bot.
const PARTS: usize = 6;

/// Returns the damage of the weapon of the player, which kills a new bot with one shot.
fn deadly() -> Vec<NamedValue> {
    let damage = number(AIMBEAST.weapon_read.plain_damage);
    vec![("BodyDamage", damage.clone()), ("HeadDamage", damage)]
}

/// Returns the content of a file that the scenario names, with all records of a new one.
fn part(name: &FileName) -> Option<Vec<u8>> {
    let (class, records): (&Class, Vec<NamedValue>) = match name.to_string().as_str() {
        "Me.char" => (
            &CHARACTER,
            fill(&CHARACTER_RECORDS, vec![("MovSpeed", number(500.0))]),
        ),
        "One.bot" | "Two.bot" => (
            &BOT,
            fill(
                &BOT_RECORDS,
                vec![
                    ("Health", number(100.0)),
                    ("GravityScale", number(1.0)),
                    ("LifeTime?", Value::Bool(true)),
                    ("LifeTime", number(0.5)),
                    ("EventTriggered_1", text("FLY UP/DOWN")),
                    ("EventChance_1", number(1.0)),
                    ("EventTriggered_2", text("TIME BONUS")),
                    ("EventChance_2", number(1.0)),
                ],
            ),
        ),
        "LG.weap" => (&WEAPON, fill(&WEAPON_RECORDS, deadly())),
        "Room.map" => (
            &MAP,
            vec![
                ("Objects", Value::Strs(Vec::new())),
                things("ObjectsTransform", &[]),
                ("AISpawnPoints", Value::Strs(vec!["a".into(), "a".into()])),
                things("AISpawnPointsTransform", &[5000.0, 6000.0]),
                ("PSpawnPoints", Value::Strs(vec!["p".into()])),
                things("PSpawnPointsTransform", &[0.0]),
            ],
        ),
        _ => return None,
    };
    Some(encode(class, records).expect("the records are small"))
}

/// Changes a copy of a scenario with some bots and more settings.
fn change(
    bots: &[&'static str],
    settings: &[NamedValue],
    changes: &[Change],
) -> Result<Draft, String> {
    let bots = bots.iter().map(|name| (*name).into());
    let mut records = vec![
        ("CharacterProfile", text("Me")),
        ("Map", text("Room")),
        ("Bots", Value::Strs(bots.collect())),
        ("BotNumber", Value::Int(1)),
        ("SpawningSystem", text("NORMAL")),
        ("TimeLimit", number(60.0)),
        ("TimeScale", number(1.0)),
    ];
    records.extend_from_slice(settings);
    let scenario = encode(&SCENARIO, records).expect("the records are small");
    let scenario = parse(&scenario, &SCENARIO).expect("it was written now");
    let name = "New";
    edit(scenario, "Old", &part, Order { name, changes }).map_err(|error| error.to_string())
}

/// Builds a path of a bot along a square that is moved to the side.
fn path(bot: &str, aside: f64) -> Change {
    Change::Path {
        bot: bot.to_owned(),
        points: SQUARE.map(|[x, y, z]| [x, y + aside, z]).into(),
        speed: 800.0,
    }
}

/// The setting of a player who cannot move.
fn fixed() -> NamedValue {
    ("DisablePlayerMovement?", Value::Bool(true))
}

/// Counts the items of a kind.
fn count(draft: &Draft, kind: &str) -> usize {
    let items = draft.sheet.items.iter();
    items.filter(|item| item.kind == kind).count()
}

/// Returns the value of a setting in a sheet.
fn value<'a>(draft: &'a Draft, group: &str, key: &str) -> &'a str {
    let mut groups = draft.sheet.groups.iter();
    let group = groups.find(|it| it.id == group).expect("it is there");
    let mut fields = group.fields.iter();
    &fields.find(|it| it.key == key).expect("it is there").value
}

/// Plays a copy for a round, and returns how far from each corner of the square its bots are when they come closest.
fn nearest(draft: &Draft) -> [f64; 4] {
    nearest_after(draft, [0.0, 5.0], 60.0)
}

/// Plays a copy whose bots live for some seconds, and returns the same for the time between two moments.
fn nearest_after(draft: &Draft, [from, to]: [f64; 2], life: f64) -> [f64; 4] {
    let parts = &draft.files.parts;
    let find = |wanted: &FileName| {
        let found = parts
            .iter()
            .find(|it| it.file_name() == wanted.to_string())?;
        Some(found.content.clone())
    };
    let wish = Wish {
        time: to,
        life: Some(life),
        seed: 1,
        frames: None,
        is_plain: false,
        is_uneven: false,
    };
    let scene = finish(Aimbeast.play(&draft.files.content, "New", &find, Show::Watch(wish)));
    let scene = scene.expect("it ends").expect("it plays");
    SQUARE.map(|corner| {
        let tracks = scene.tracks.iter();
        let first = (from * scene.rate) as usize;
        let moments = tracks.flat_map(|track| track.as_chunks::<PARTS>().0.iter().skip(first));
        let places = moments.map(|&[_, x, y, z, ..]| Point::from([x, y, z].map(f64::from)));
        let distances = places.map(|place| (place - Point::from(corner)).length());
        distances.fold(f64::INFINITY, f64::min)
    })
}

/// A bot gets to each corner along launch pads if the player cannot move. It does nothing else, but still gives time.
#[test]
fn bots_follow_launch_pads() {
    let draft = change(&["One"], &[fixed()], &[path("One", 0.0)]).expect("there is room");
    assert!(count(&draft, "zone") >= SQUARE.len());
    assert_eq!(value(&draft, "One.bot", "LifeTime?"), "false");
    assert_eq!(value(&draft, "One.bot", "EventChance_1"), "0");
    assert_eq!(value(&draft, "One.bot", "EventChance_2"), "1");
    let nearest = nearest(&draft);
    assert!(nearest.iter().all(|it| *it < 40.0), "{nearest:?}");
}

/// A bot stands on an invisible block that goes round if the player could get into the way of launch pads.
#[test]
fn bots_ride() {
    let draft = change(&["One"], &[], &[path("One", 0.0)]).expect("it is alone");
    assert_eq!(count(&draft, "zone"), 0);
    assert_eq!(value(&draft, "top", "SpawnInOrderID?"), "false");
    assert_eq!(value(&draft, "One.bot", "GravityScale"), "1");
    let nearest = nearest(&draft);
    assert!(nearest.iter().all(|it| *it < 40.0), "{nearest:?}");
}

/// A round takes 4 s here. A bot that dies in the middle of the second one comes back at the start, waits there until the block has come round, and stands on it for the whole third one.
#[test]
fn bots_ride_again_after_a_kill() {
    let draft = change(&["One"], &[], &[path("One", 0.0)]).expect("it is alone");
    let nearest = nearest_after(&draft, [6.5, 12.0], 6.0);
    assert!(nearest.iter().all(|it| *it < 40.0), "{nearest:?}");
}

/// A track passes corners that are too close together for its pads, so a block carries the bot there if it is alone. If it is not,
/// the path is refused.
#[test]
fn small_shapes_need_blocks() {
    let points = SQUARE.map(|[x, y, z]| [x, y / 20.0, 700.0 + (z - 700.0) / 20.0]);
    let small = Change::Path {
        bot: "One".to_owned(),
        points: points.into(),
        speed: 800.0,
    };
    let alone = change(&["One"], &[fixed()], std::slice::from_ref(&small)).expect("it is alone");
    assert_eq!(count(&alone, "zone"), 0);
    let two = [
        fixed(),
        ("BotsGroups", Value::Ints(vec![1, 1])),
        ("BotsWeight", Value::Floats(vec![1.0, 1.0])),
    ];
    assert!(change(&["One", "Two"], &two, &[small]).is_err());
}

/// Bots that wait until none is left all come back together (docs/porting-followup.md, C-062), so none of them is alone.
#[test]
fn bots_that_come_back_together_are_not_alone() {
    let waits = [
        ("Enable Spawn Bots Threshold?", Value::Bool(true)),
        ("Spawn Bots Threshold", number(0.0)),
    ];
    let two = Change::Set {
        group: "top".to_owned(),
        key: "BotNumber".to_owned(),
        value: "2".to_owned(),
    };
    assert!(change(&["One"], &waits, &[two, path("One", 0.0)]).is_err());
    let draft = change(&["One"], &waits, &[path("One", 0.0)]).expect("it is alone");
    assert_eq!(value(&draft, "top", "BotNumber"), "1");
}

/// The next path of a bot takes the place of the last one, whatever that was.
#[test]
fn paths_replace_each_other() {
    for settings in [vec![fixed()], Vec::new()] {
        let once = change(&["One"], &settings, &[path("One", 0.0)]).expect("there is room");
        let changes = [path("One", 300.0), path("One", 0.0)];
        let twice = change(&["One"], &settings, &changes).expect("there is room");
        let kinds = ["zone", "spawn"].map(|kind| [&once, &twice].map(|it| count(it, kind)));
        assert!(kinds.iter().all(|[one, two]| one == two), "{kinds:?}");
        assert!(nearest(&twice).iter().all(|it| *it < 40.0));
    }
}

/// Without its path, a copy is as it was before, except what somebody has changed since. An older path comes back.
#[test]
fn paths_can_be_taken_back() {
    let drop = |change| Change::Drop { change };
    let set = |group: &str, key: &str, value: &str| Change::Set {
        group: group.to_owned(),
        key: key.to_owned(),
        value: value.to_owned(),
    };
    for settings in [vec![fixed()], Vec::new()] {
        let draft = |changes: &[Change]| change(&["One"], &settings, changes).expect("it works");
        let all = |draft: &Draft| {
            let groups = draft.sheet.groups.iter();
            let fields = groups.flat_map(|group| &group.fields);
            let fields = fields.filter(|it| it.key != "BotsGroups");
            let fields = fields.map(|it| (it.key.clone(), it.value.clone()));
            let items = draft.sheet.items.iter();
            let items = items.map(|it| (it.name.clone(), format!("{:?}", it.middle)));
            fields.chain(items).collect::<Vec<_>>()
        };
        let time = || set("top", "TimeLimit", "30");
        let old = draft(&[time()]);
        let gone = draft(&[path("One", 0.0), time(), drop(0)]);
        assert_eq!(all(&gone), all(&old));
        let life = [path("One", 0.0), set("One.bot", "LifeTime", "9"), drop(0)];
        assert_eq!(value(&draft(&life), "One.bot", "LifeTime"), "9");
        assert_eq!(value(&draft(&life), "One.bot", "LifeTime?"), "true");
        let first = [path("One", 0.0), path("One", 300.0), time(), drop(1)];
        let first = draft(&first);
        assert!(nearest(&first).iter().all(|it| *it < 40.0));
        assert_eq!(
            count(&first, "zone"),
            count(&draft(&[path("One", 0.0)]), "zone")
        );
    }
}

/// Another bot keeps its spawn points, but only launch pads can lead one of several bots.
#[test]
fn others_keep_their_places() {
    let still = [
        fixed(),
        ("BotsGroups", Value::Ints(vec![1, 1])),
        ("BotsWeight", Value::Floats(vec![1.0, 1.0])),
    ];
    let bots = ["One", "Two"];
    let draft = change(&bots, &still, &[path("Two", 0.0)]).expect("the other one stands still");
    let items = draft.sheet.items.iter();
    let groups: Vec<_> = items
        .filter(|item| item.kind == "spawn")
        .map(|item| item.name.as_str())
        .collect();
    let old = "Bots of group 1";
    assert_eq!(groups, [old, old, "Bots of group 2", "Player"]);
    assert!(change(&bots, &still[1..], &[path("Two", 0.0)]).is_err());
    let ordered = [still.to_vec(), vec![("SpawnInOrderID?", Value::Bool(true))]].concat();
    assert!(change(&bots, &ordered, &[path("Two", 0.0)]).is_err());
}

/// A path needs a bot, three points and a speed.
#[test]
fn paths_need_something_to_follow() {
    let points = SQUARE[..2].to_vec();
    let short = Change::Path {
        bot: "One".to_owned(),
        points,
        speed: 800.0,
    };
    for wrong in [short, path("Three", 0.0)] {
        assert!(change(&["One"], &[fixed()], &[wrong]).is_err());
    }
}
