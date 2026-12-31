//! Tests for the files without which the game does not start a scenario.

use std::future::ready;

use crate::Aimbeast;
use crate::file::format::{Container, StructArray, Tag, TagValue, Value};
use crate::file::parts::{NamedValue, encode, number, text};
use crate::file::schema::{BOT, CHARACTER, Class, MAP, MOVEMENT, RECORDING, SCENARIO, WEAPON};
use contracts::run::Later;
use contracts::scene::{Show, Wish};
use contracts::trainer::{FileName, Trainer};
use simulation::session::finish;

/// The files of a scenario, with the scenario itself at the start.
struct Set(Vec<(&'static str, Vec<u8>)>);

/// Writes a file.
fn file(class: &Class, records: Vec<NamedValue>) -> Vec<u8> {
    encode(class, records).expect("the records are small")
}

impl Set {
    /// Returns a scenario in which a bot walks and shoots, with all files that it needs.
    fn new() -> Self {
        let bot = vec![
            ("CanShoot?", Value::Bool(true)),
            ("Weapon", text("gun")),
            ("EnableBotMovement?", Value::Bool(true)),
            ("MovementProfilesType", text("LEGACY")),
            ("MovementProfilesCount", number(1.0)),
            ("MovementProfile01", text("Go")),
        ];
        Self(vec![
            ("Duel.scen", file(&SCENARIO, scenario(vec![]))),
            ("Room.map", file(&MAP, vec![])),
            ("Me.char", file(&CHARACTER, vec![("Weapon", text("own"))])),
            ("own.weap", file(&WEAPON, vec![])),
            ("Foe.bot", file(&BOT, bot)),
            ("gun.weap", file(&WEAPON, vec![])),
            ("Go.lmp", file(&MOVEMENT, vec![])),
        ])
    }

    /// Returns it with other files, which take the place of those with the same names.
    fn with(mut self, files: Vec<(&'static str, Vec<u8>)>) -> Self {
        for (name, _) in &files {
            self.0.retain(|(other, _)| other != name);
        }
        self.0.extend(files);
        self
    }

    /// Returns it without some files.
    fn without(mut self, names: &[&str]) -> Self {
        self.0.retain(|(name, _)| !names.contains(name));
        self
    }

    /// Finds a file.
    fn find(&self, wanted: &str) -> Option<Vec<u8>> {
        let mut files = self.0.iter();
        let found = files.find(|(name, _)| *name == wanted);
        found.map(|(_, content)| content.clone())
    }

    /// Returns why nobody can watch it, or play it without a wish, if so.
    fn problem(&self, wish: Option<Wish>) -> Option<String> {
        let file = self.find("Duel.scen").expect("it is there");
        let find = |name: &FileName| self.find(&name.to_string());
        let mut talk = |_| -> Later<_> { Box::pin(ready(None)) };
        let play = Show::Play {
            seed: 1,
            talk: &mut talk,
        };
        let show = wish.map_or(play, Show::Watch);
        let scene = finish(Aimbeast.play(&file, "Duel", &find, show));
        let scene = scene.expect("no turn has to wait");
        scene.err().map(|error| error.to_string())
    }

    /// Returns which files its run lacks.
    fn lacks(&self) -> Option<String> {
        let problem = self.problem(None)?;
        let files = problem.strip_prefix("Files of this scenario are missing or damaged: ");
        let end = ". Aimbeast does not start it without them either.";
        let files = files.and_then(|files| files.strip_suffix(end));
        Some(files.expect("only files are missing").to_owned())
    }
}

/// Returns the records of the scenario with some others.
fn scenario(others: Vec<NamedValue>) -> Vec<NamedValue> {
    let own = vec![
        ("CharacterProfile", text("Me")),
        ("Map", text("Room")),
        ("Bots", Value::Strs(vec!["Foe".into()])),
        ("BotsGroups", Value::Ints(vec![1])),
        ("BotsWeight", Value::Floats(vec![1.0])),
        ("BotNumber", Value::Int(1)),
        ("TimeLimit", number(60.0)),
        ("TimeScale", number(1.0)),
    ];
    let is_kept = |(name, _): &NamedValue| !others.iter().any(|(other, _)| other == name);
    let own: Vec<_> = own.into_iter().filter(is_kept).collect();
    [own, others].concat()
}

/// Builds a list of structs with these fields.
fn list(name: &'static str, elements: Vec<Vec<(&'static str, TagValue)>>) -> StructArray {
    let tags = |fields: Vec<(&'static str, TagValue)>| {
        let tags = fields.into_iter().map(|(name, value)| Tag {
            name: name.into(),
            array_index: 0,
            value,
        });
        tags.collect()
    };
    StructArray {
        name: name.into(),
        array_index: 0,
        struct_name: name.into(),
        guid: [0; 16],
        elements: elements.into_iter().map(tags).collect(),
    }
}

/// Returns a scenario whose only event gives the player a weapon, after one that does something else.
fn armed(is_on: bool, count: i32, deed: &'static str, deeds: i32) -> Vec<u8> {
    let deed = vec![
        ("EventTriggered", TagValue::Str(deed.into())),
        ("Weapon", TagValue::Str("prize".into())),
    ];
    let deeds = vec![
        ("EventTriggeredAmount", TagValue::Int(deeds)),
        (
            "EventsTriggered",
            TagValue::Structs(list("EventsTriggered", vec![deed])),
        ),
    ];
    let records = vec![
        ("Enable Events?", Value::Bool(is_on)),
        ("Events Amount", Value::Int(count)),
        ("Events", Value::Structs(list("Events", vec![deeds]))),
    ];
    file(&SCENARIO, scenario(records))
}

/// Without any of its files, the scenario does not start, and with all of them it does (`Load Scenario Data From Custom` 1398 to 3097 and 9049 to 11438). A file that only a missing one names is not
/// missed, and the game does not look for the profiles of a bot without its weapon.
#[test]
fn runs_need_all_files() {
    assert_eq!(Set::new().lacks(), None);
    let cases: [(&[&str], &str); 8] = [
        (&["Room.map"], "Room.map"),
        (&["Me.char", "own.weap"], "Me.char"),
        (&["own.weap"], "own.weap (for Me.char)"),
        (&["Foe.bot", "gun.weap", "Go.lmp"], "Foe.bot"),
        (&["gun.weap"], "gun.weap (for Foe.bot)"),
        (&["gun.weap", "Go.lmp"], "gun.weap (for Foe.bot)"),
        (&["Go.lmp"], "Go.lmp (for Foe.bot)"),
        (
            &["Go.lmp", "own.weap", "Room.map"],
            "Room.map, own.weap (for Me.char), Go.lmp (for Foe.bot)",
        ),
    ];
    for (files, expected) in cases {
        let lacks = Set::new().without(files).lacks();
        assert_eq!(lacks.as_deref(), Some(expected));
    }
}

/// Whoever only watches a scenario, also beside its conversion, sees new files instead, and so do conversions and the runs on which they depend.
#[test]
fn only_players_need_files() {
    let set = Set::new().without(&["Room.map", "own.weap", "Foe.bot"]);
    let wish = |is_plain| Wish {
        time: 1.0,
        life: None,
        seed: 1,
        frames: None,
        is_plain,
        is_uneven: false,
    };
    assert_eq!(
        [true, false].map(|is_plain| set.problem(Some(wish(is_plain)))),
        [None, None]
    );
    assert!(set.problem(None).is_some());
    let file = set.find("Duel.scen").expect("it is there");
    assert!(Aimbeast.read(&file, "Duel", &|_| None).is_ok());
}

/// A bot only needs a weapon if it shoots, and profiles if it moves, as many as it counts after rounding, in the folder of their kind (`Aimbeast_Functions_Lib` 9082, 9449 to 11438). With a kind
/// that the game does not know, it still needs both here, and there is no name for an eleventh profile.
#[test]
fn bots_need_what_they_use() {
    let bot = |shoots: bool, kind: &'static str, count: f64| {
        let records = vec![
            ("CanShoot?", Value::Bool(shoots)),
            ("Weapon", text("gone")),
            ("EnableBotMovement?", Value::Bool(count > 0.0)),
            ("MovementProfilesType", text(kind)),
            ("MovementProfilesCount", number(count.max(1.0))),
            ("MovementProfile01", text("Go")),
            ("MovementProfile02", text("On")),
        ];
        Set::new().with(vec![("Foe.bot", file(&BOT, records))])
    };
    let lacks = |shoots, kind, count| bot(shoots, kind, count).lacks();
    let lacking = |files: &str| Some(format!("{files} (for Foe.bot)"));
    assert_eq!(lacks(false, "LEGACY", 0.0), None);
    assert_eq!(lacks(true, "LEGACY", 0.0), lacking("gone.weap"));
    assert_eq!(lacks(true, "OTHER", 0.0), lacking("gone.weap"));
    assert_eq!(lacks(false, "LEGACY", 1.4), None);
    assert_eq!(lacks(false, "LEGACY", 1.6), lacking("On.lmp"));
    assert_eq!(lacks(false, "tds", 1.0), lacking("Go.tds"));
    assert_eq!(lacks(false, "OTHER", 1.0), None);
    assert_eq!(lacks(false, "OTHER", 2.0), lacking("On.lmp"));
    let names = [
        "MovementProfile01",
        "MovementProfile02",
        "MovementProfile03",
        "MovementProfile04",
        "MovementProfile05",
        "MovementProfile06",
        "MovementProfile07",
        "MovementProfile08",
        "MovementProfile09",
        "MovementProfile10",
    ];
    let many = |count| {
        let mut records = vec![
            ("EnableBotMovement?", Value::Bool(true)),
            ("MovementProfilesCount", number(count)),
        ];
        records.extend(names.map(|name| (name, text("Go"))));
        Set::new()
            .with(vec![("Foe.bot", file(&BOT, records))])
            .lacks()
    };
    assert_eq!(many(10.0), None);
    assert_eq!(many(11.0), lacking("a .lmp file without a name"));
}

/// Bots that never appear are needed too, and each file is named once with all that name it.
#[test]
fn all_bots_are_needed() {
    let records = scenario(vec![
        (
            "Bots",
            Value::Strs(["Foe", "Two", "Foe", "Three"].map(Into::into).to_vec()),
        ),
        ("BotsGroups", Value::Ints(vec![1; 4])),
        ("BotsWeight", Value::Floats(vec![1.0, 0.0, 1.0, 0.0])),
    ]);
    let two = vec![("CanShoot?", Value::Bool(true)), ("Weapon", text("GUN"))];
    let set = Set::new().without(&["gun.weap"]).with(vec![
        ("Duel.scen", file(&SCENARIO, records)),
        ("Two.bot", file(&BOT, two)),
    ]);
    let expected = "gun.weap (for Foe.bot, Two.bot), Three.bot";
    assert_eq!(set.lacks().as_deref(), Some(expected));
}

/// Events only need their weapons if they are on, if they and what they do count, and if their name is written like in the game (`Aimbeast_Functions_Lib` 5887 to 7170).
#[test]
fn events_need_their_weapons() {
    let lacks = |scenario| Set::new().with(vec![("Duel.scen", scenario)]).lacks();
    let found = lacks(armed(true, 1, "SWITCH WEAPON", 1));
    assert_eq!(found.as_deref(), Some("prize.weap"));
    let others = [
        armed(false, 1, "SWITCH WEAPON", 1),
        armed(true, 0, "SWITCH WEAPON", 1),
        armed(true, 1, "SWITCH WEAPON", 0),
        armed(true, 1, "Switch Weapon", 1),
        armed(true, 1, "DESTROY BOTS", 1),
    ];
    assert_eq!(others.map(lacks), [const { None }; 5]);
}

/// The player only needs a recording if one moves it, and only after its weapon was found (`Aimbeast_Functions_Lib` 2734 to 3097).
#[test]
fn players_need_their_recording() {
    let lacks = |moves: bool, weapon: &'static str| {
        let records = vec![
            ("Weapon", text(weapon)),
            ("EnablePossession?", Value::Bool(moves)),
            ("PossessionMovProfile", text("Way")),
        ];
        Set::new()
            .with(vec![("Me.char", file(&CHARACTER, records))])
            .lacks()
    };
    assert_eq!(lacks(false, "own"), None);
    let expected = [
        ("own", "Way.tds (for Me.char)"),
        ("", "a .weap file without a name (for Me.char)"),
    ];
    for (weapon, files) in expected {
        assert_eq!(lacks(true, weapon).as_deref(), Some(files));
    }
    let set = Set::new().with(vec![
        ("Way.tds", file(&RECORDING, vec![])),
        (
            "Me.char",
            file(
                &CHARACTER,
                vec![
                    ("Weapon", text("own")),
                    ("EnablePossession?", Value::Bool(true)),
                    ("PossessionMovProfile", text("Way")),
                ],
            ),
        ),
    ]);
    assert_eq!(set.lacks(), None);
}

/// A name that is empty has no file. The game writes a name into the path as it is, so it can have a folder in it (`Load Scenario Data From Custom` 1132 to 1295 in `Aimbeast_Functions_Lib`), but nobody
/// looks for one that leads out of the folder of its kind.
#[test]
fn names_can_lead_nowhere() {
    let lacks = |map: &'static str| {
        let records = scenario(vec![("Map", text(map))]);
        Set::new()
            .with(vec![
                ("Duel.scen", file(&SCENARIO, records)),
                ("more/Hall.map", file(&MAP, vec![])),
            ])
            .lacks()
    };
    assert_eq!(lacks("").as_deref(), Some("a .map file without a name"));
    assert_eq!(lacks("Ro?m").as_deref(), Some("Ro?m.map"));
    assert_eq!(lacks("more/Hall"), None);
    assert_eq!(lacks("more\\Hall"), None);
    assert_eq!(lacks("more/Room").as_deref(), Some("more/Room.map"));
    assert_eq!(lacks("../Room"), None);
}

/// The game takes a file as long as it can read the class of it (0x1408787c0): not one of another class or without anything after the versions, but one that breaks off later or that is not
/// compressed.
#[test]
fn damage_only_counts_at_the_beginning() {
    let lacks = |weapon: Vec<u8>| Set::new().with(vec![("own.weap", weapon)]).lacks();
    let records = (0..200).map(|_| ("FireRate", number(120.0))).collect();
    let good = file(&WEAPON, records);
    let payload = Container::read(&good).expect("it is good").payload;
    let compressed = |payload: Vec<u8>| Container::from(payload).write().expect("it is small");
    let place = payload.windows(4).position(|part| part == b"/Gam");
    let place = place.expect("it has a class");
    let mut empty = payload.clone();
    empty[place - 5] = 0;
    let mut small = payload.clone();
    small[place..place + 5].copy_from_slice(b"/game");
    let ends = payload.len() - 3;
    let usable = [
        good.clone(),
        payload[4..].to_vec(),
        good[..good.len() - 6].to_vec(),
        compressed(payload[..ends].to_vec()),
        compressed(small),
    ];
    assert_eq!(usable.map(lacks), [const { None }; 5]);
    let useless = [
        Vec::new(),
        b"bad".to_vec(),
        good[..20].to_vec(),
        file(&CHARACTER, vec![]),
        compressed(empty),
        payload,
    ];
    for file in useless {
        assert_eq!(lacks(file).as_deref(), Some("own.weap (for Me.char)"));
    }
}
