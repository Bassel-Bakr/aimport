//! Changes a copy of a scenario and of the files that it names (docs/builder.md).

use std::error::Error;

use super::format::{Container, FString, SaveObject, Value};
use super::map::items::Items;
use super::parse;
use super::schema::{BOT, CHARACTER, Class, MAP, MOVEMENT, RECORDING, SCENARIO, WEAPON};
use crate::contracts::draft::{Change, Draft, Group, Order, Sheet};
use crate::contracts::trainer::{FileName, FindFile};
use crate::contracts::{NewScenario, Part};
use crate::draft::{Usual, choice, setting, sort, usual};

mod lists;

/// Names the settings of the scenario itself in a change.
const TOP: &str = "top";

/// The setting with the version of the game that wrote a file.
const VERSION: &str = "GameVersion";

/// Most files that a scenario may need.
const MOST_FILES: usize = 1000;

/// The usual settings of a scenario.
const SCENARIO_USUAL: &[Usual] = &[
    usual("TimeLimit", "Time", "s"),
    usual("TimeScale", "Speed of the game", "×"),
    usual("BotNumber", "Bots at once", ""),
    usual("CharacterProfile", "Character of the player", ""),
    usual("Map", "Map", ""),
    usual("ScorePerKill", "Points for a kill", ""),
    usual("ScorePerBodyHit", "Points for a hit", ""),
    usual("ScorePerHeadshot", "Points for a hit of the head", ""),
    usual("CustomSpawnDelay", "Shortest time until a bot is back", "s"),
    usual(
        "CustomSpawnDelayMax",
        "Longest time until a bot is back",
        "s",
    ),
    usual("KillLimit?", "Ends after some kills", ""),
    usual("KillLimit", "That many kills", ""),
    usual("HFOVRangeMin", "Smallest field of view", "°"),
    usual("HFOVRangeMax", "Largest field of view", "°"),
];

/// The usual settings of a character.
const CHARACTER_USUAL: &[Usual] = &[
    usual("Health", "Health", "HP"),
    usual("Invincible?", "Cannot die", ""),
    usual("MovSpeed", "Speed", "cm/s"),
    usual("MovAcceleration", "Acceleration", "cm/s²"),
    usual("GroundFriction", "Friction", ""),
    usual("JumpVelocity", "Speed of a jump", "cm/s"),
    usual("GravityScale", "Gravity", "×"),
    usual("Weapon", "Weapon", ""),
];

/// The usual settings of a weapon.
const WEAPON_USUAL: &[Usual] = &[
    usual("BodyDamage", "Damage", "HP"),
    usual("HeadDamage", "Damage at the head", "HP"),
    usual("FireRate", "Shots", "per min"),
    choice("WeaponCategory", "Trigger", &["FULL AUTO", "SEMI AUTO"]),
    choice("WeaponType", "Kind", &["HITSCAN", "PROJECTILE"]),
    usual("BulletsPerShot", "Bullets of a shot", ""),
    usual("Spread", "Spread", "°"),
    usual("InfiniteAmmo?", "Never reloads", ""),
    usual("AmmoCount", "Shots until it reloads", ""),
    usual("ReloadTime", "Time to reload", "s"),
    usual("ProjectileVelocity", "Speed of a projectile", "cm/s"),
];

/// The usual settings of a bot.
const BOT_USUAL: &[Usual] = &[
    usual("Health", "Health", "HP"),
    usual("Invincible?", "Cannot die", ""),
    choice("BotType", "Shape", &["SPHERE", "CAPSULE", "BOX", "HUMAN"]),
    usual("SphereRadiusMin", "Smallest size of a ball", "×"),
    usual("SphereRadiusMax", "Largest size of a ball", "×"),
    usual("CapsuleRadiusMin", "Smallest width of a capsule", "×"),
    usual("CapsuleRadiusMax", "Largest width of a capsule", "×"),
    usual("CapsuleHeightMin", "Smallest height of a capsule", "×"),
    usual("CapsuleHeightMax", "Largest height of a capsule", "×"),
    usual("EnableBotMovement?", "Moves", ""),
    usual("MovementSpeed", "Speed", "cm/s"),
    usual("MovementAcceleration", "Acceleration", "cm/s²"),
    usual("MovementProfile01", "Movement", ""),
    usual("LifeTime?", "Vanishes after some time", ""),
    usual("LifeTime", "That time", "s"),
    usual("GravityScale", "Gravity", "×"),
    usual("JumpVelocity", "Speed of a jump", "cm/s"),
];

/// The usual settings of a movement.
const MOVEMENT_USUAL: &[Usual] = &[
    usual("LeftMinTime", "Shortest time to the left", "s"),
    usual("LeftMaxTime", "Longest time to the left", "s"),
    usual("RightMinTime", "Shortest time to the right", "s"),
    usual("RightMaxTime", "Longest time to the right", "s"),
    usual("ForwardMinTime", "Shortest time ahead", "s"),
    usual("ForwardMaxTime", "Longest time ahead", "s"),
    usual("BackMinTime", "Shortest time back", "s"),
    usual("BackMaxTime", "Longest time back", "s"),
    usual("LR Swap Pause Time", "Shortest pause at a turn", "s"),
    usual("LR Swap Pause Time Max", "Longest pause at a turn", "s"),
    usual("CanJump?", "Jumps", ""),
    usual("JumpTimer", "Time between jumps", "s"),
    usual("JumpChance", "Share of the jumps that happen", ""),
];

/// A file of the copy.
struct Stored {
    /// Its class.
    class: &'static Class,
    /// The name that it had before.
    name: String,
    /// Its content.
    object: SaveObject,
}

impl Stored {
    /// Tells whether this is the file of a class with a name, in any case.
    fn is(&self, class: &Class, name: &str) -> bool {
        self.class.extension == class.extension && self.name.eq_ignore_ascii_case(name)
    }

    /// Returns the name of the file in a change.
    fn id(&self) -> String {
        if self.class.extension == SCENARIO.extension {
            TOP.to_owned()
        } else {
            format!("{}.{}", self.name, self.class.extension)
        }
    }

    /// Finds the value of a setting.
    fn value(&self, key: &str) -> Option<&Value> {
        let mut records = self.object.records.iter();
        let record = records.find(|record| record.name.to_string() == key)?;
        Some(&record.value)
    }

    /// Tells whether a switch is on.
    fn is_on(&self, key: &str) -> bool {
        self.value(key) == Some(&Value::Bool(true))
    }

    /// Returns the settings that name other files which the game uses, each with the class of those.
    fn links(&self) -> Vec<(String, &'static Class)> {
        let some = |links: &[(&str, &'static Class)]| {
            let links = links.iter();
            links
                .map(|(key, class)| ((*key).to_owned(), *class))
                .collect()
        };
        match self.class.extension {
            "scen" => some(&[
                ("CharacterProfile", &CHARACTER),
                ("Map", &MAP),
                ("Bots", &BOT),
            ]),
            "char" if self.is_on("EnablePossession?") => {
                some(&[("Weapon", &WEAPON), ("PossessionMovProfile", &RECORDING)])
            }
            "char" => some(&[("Weapon", &WEAPON)]),
            "bot" => self.bot_links(),
            _ => Vec::new(),
        }
    }

    /// Returns the settings of a bot that name its movements and its weapon.
    fn bot_links(&self) -> Vec<(String, &'static Class)> {
        let is_recorded = match self.value("MovementProfilesType") {
            Some(Value::Str(kind)) => kind.to_string().eq_ignore_ascii_case("TDS"),
            _ => false,
        };
        let class = if is_recorded { &RECORDING } else { &MOVEMENT };
        let count = match self.value("MovementProfilesCount") {
            Some(Value::Float(count)) => count.round().clamp(1.0, 10.0) as usize,
            _ => 1,
        };
        let movements = (1..=count).map(|number| (format!("MovementProfile{number:02}"), class));
        let weapon = self.is_on("CanShoot?");
        let weapon = weapon.then(|| ("Weapon".to_owned(), &WEAPON));
        movements.chain(weapon).collect()
    }

    /// Returns the names of the other files, to change them.
    fn names(&mut self) -> Vec<(&'static Class, &mut FString)> {
        let links = self.links();
        let mut names = Vec::new();
        for record in &mut self.object.records {
            let key = record.name.to_string();
            let Some((_, class)) = links.iter().find(|(link, _)| *link == key) else {
                continue;
            };
            match &mut record.value {
                Value::Str(name) => names.push((*class, name)),
                Value::Strs(all) => names.extend(all.iter_mut().map(|name| (*class, name))),
                _ => {}
            }
        }
        names.retain(|(_, name)| !name.to_string().is_empty());
        names
    }

    /// Changes a setting.
    fn set(&mut self, key: &str, value: &str) -> Result<(), String> {
        let cell = lists::find(&mut self.object.records, key).filter(|_| key != VERSION);
        let cell = cell.ok_or_else(|| format!("there is no setting {key}"))?;
        cell.set(value).map_err(|error| format!("{key}: {error}"))
    }

    /// Lists the settings, with the usual ones first.
    fn group(&self) -> Group {
        let (kind, usual): (_, &[Usual]) = match self.class.extension {
            "scen" => ("scenario", SCENARIO_USUAL),
            "char" => ("player", CHARACTER_USUAL),
            "weap" => ("weapon", WEAPON_USUAL),
            "bot" => ("bot", BOT_USUAL),
            "lmp" | "tds" => ("movement", MOVEMENT_USUAL),
            _ => ("other", &[]),
        };
        let fields = self.object.records.iter().filter_map(|record| {
            let (kind, value) = lists::describe(&record.value)?;
            Some(setting(&record.name.to_string(), value, kind, usual))
        });
        let mut fields: Vec<_> = fields.filter(|field| field.key != VERSION).collect();
        sort(&mut fields, usual);
        Group {
            id: self.id(),
            kind,
            name: self.name.clone(),
            is_used: true,
            fields,
            lists: lists::all(&self.object.records),
        }
    }
}

/// Adds all files that the ones in the list use, if they are there.
fn load(files: &mut Vec<Stored>, find_file: FindFile) {
    let mut index = 0;
    while index < files.len() && files.len() < MOST_FILES {
        let names = files[index].names().into_iter();
        let names: Vec<_> = names.map(|(class, it)| (class, it.to_string())).collect();
        for (class, name) in names {
            let is_new = !files.iter().any(|file| file.is(class, &name));
            let found = FileName::new(&name, class.extension).filter(|_| is_new);
            let content = found.and_then(|name| find_file(&name));
            let object = content.and_then(|content| parse(&content, class).ok());
            files.extend(object.map(|object| Stored {
                class,
                name,
                object,
            }));
        }
        index += 1;
    }
}

/// Changes a scenario.
pub(super) fn edit(
    scenario: SaveObject,
    name: &str,
    find_file: FindFile,
    order: Order,
) -> Result<Draft, Box<dyn Error>> {
    let mut files = vec![Stored {
        class: &SCENARIO,
        name: name.to_owned(),
        object: scenario,
    }];
    load(&mut files, find_file);
    for change in order.changes {
        apply(&mut files, change, find_file)?;
        load(&mut files, find_file);
    }
    keep_used(&mut files);
    let map = files.iter_mut().find(|file| file.class.extension == "map");
    let items = map.map(|map| Items(&mut map.object.records).all());
    let sheet = Sheet {
        groups: files.iter().map(Stored::group).collect(),
        kinds: items.as_ref().map_or_else(Vec::new, |_| Items::kinds()),
        items: items.unwrap_or_default(),
    };
    let files = write(files, name, order.name)?;
    Ok(Draft { sheet, files })
}

/// Makes one change.
fn apply(files: &mut Vec<Stored>, change: &Change, find_file: FindFile) -> Result<(), String> {
    match change {
        Change::Set { group, key, value } => file(files, group)?.set(key, value),
        Change::Grow { group, list } => {
            lists::grow(&mut file(files, group)?.object.records, list)?;
            if list == lists::BOTS {
                own_bot(files, find_file);
            }
            Ok(())
        }
        Change::Shrink { group, list, index } => {
            lists::shrink(&mut file(files, group)?.object.records, list, *index)
        }
        _ => change_map(files, change),
    }
}

/// Finds the file that a change names.
fn file<'a>(files: &'a mut [Stored], group: &str) -> Result<&'a mut Stored, String> {
    let file = files.iter_mut().find(|file| file.id() == group);
    file.ok_or_else(|| format!("there is no file {group}"))
}

/// Gives the last bot of the scenario, which is the first file, a copy of its file. A bot whose file is missing has none.
fn own_bot(files: &mut Vec<Stored>, find_file: FindFile) {
    let mut names = files[0].names();
    let mut bots = names.iter_mut().rev();
    let last = bots.find(|(class, _)| class.extension == BOT.extension);
    let Some(old) = last.map(|(_, name)| name.to_string()) else {
        return;
    };
    let Some(file) = files.iter().find(|file| file.is(&BOT, &old)) else {
        return;
    };
    let object = file.object.clone();
    let name = free_name(files, &old, find_file);
    if let Some(cell) = lists::last_bot(&mut files[0].object.records) {
        *cell = FString::new(&name);
    }
    files.push(Stored {
        class: &BOT,
        name,
        object,
    });
}

/// Returns the name of a bot with the next number at its end that no file has yet.
fn free_name(files: &[Stored], old: &str, find_file: FindFile) -> String {
    let numbered = old.rsplit_once(' ');
    let numbered = numbered.and_then(|(stem, number)| Some((stem, number.parse::<u16>().ok()?)));
    let (stem, number) = numbered.unwrap_or((old, 1));
    let is_free = |name: &String| {
        let is_loaded = files.iter().any(|file| file.is(&BOT, name));
        let found = FileName::new(name, BOT.extension).and_then(|name| find_file(&name));
        !is_loaded && found.is_none()
    };
    let mut names = (u32::from(number) + 1..).map(|number| format!("{stem} {number}"));
    names.find(is_free).unwrap_or_default()
}

/// Makes a change in the map.
fn change_map(files: &mut [Stored], change: &Change) -> Result<(), String> {
    let map = files.iter().position(|file| is_used_map(files, file));
    let map = map.ok_or("the map cannot be read")?;
    let mut items = Items(&mut files[map].object.records);
    match change {
        Change::Place {
            item,
            middle,
            size,
            turn,
        } => items.place(item, [*middle, *size, *turn]),
        Change::Copy { item } => items.copy(item),
        Change::Remove { item } => items.remove(item),
        Change::Add { kind, middle } => items.add(kind, *middle),
        Change::Set { .. } | Change::Grow { .. } | Change::Shrink { .. } => Ok(()),
    }
}

/// Tells whether a file is the map of the scenario, which is the first file.
fn is_used_map(files: &[Stored], file: &Stored) -> bool {
    match files[0].value("Map") {
        Some(Value::Str(name)) => file.is(&MAP, &name.to_string()),
        _ => false,
    }
}

/// Drops the files that no other one uses since a change.
fn keep_used(files: &mut Vec<Stored>) {
    let mut used = vec![false; files.len()];
    let mut open = vec![0];
    while let Some(index) = open.pop() {
        if std::mem::replace(&mut used[index], true) {
            continue;
        }
        let names = files[index].names().into_iter();
        let names: Vec<_> = names.map(|(class, it)| (class, it.to_string())).collect();
        let found = names.iter().filter_map(|(class, name)| {
            let mut files = files.iter();
            files.position(|file| file.is(class, name))
        });
        open.extend(found);
    }
    let mut used = used.into_iter();
    files.retain(|_| used.next() == Some(true));
}

/// Returns the name of a file in the copy. It starts with that of the copy instead of that of the scenario.
fn new_name(old: &str, scenario: &str, copy: &str) -> String {
    match old.strip_prefix(scenario) {
        Some(rest) => format!("{copy}{rest}"),
        None => format!("{copy} - {old}"),
    }
}

/// Writes all files under new names.
fn write(mut files: Vec<Stored>, old: &str, new: &str) -> Result<NewScenario, Box<dyn Error>> {
    let mut names: Vec<(&Class, String, String)> = Vec::new();
    for file in &files[1..] {
        let mut name = new_name(&file.name, old, new);
        while names.iter().any(|(class, _, other)| {
            class.extension == file.class.extension && other.eq_ignore_ascii_case(&name)
        }) {
            name.push_str(" 2");
        }
        names.push((file.class, file.name.clone(), name));
    }
    for (class, link) in files.iter_mut().flat_map(Stored::names) {
        let old = link.to_string();
        let found = names.iter().find(|(other, name, _)| {
            other.extension == class.extension && name.eq_ignore_ascii_case(&old)
        });
        if let Some((_, _, name)) = found {
            *link = FString::new(name);
        }
    }
    let mut contents = Vec::with_capacity(files.len());
    for file in &files {
        contents.push(Container::from(file.object.encode()?).write()?);
    }
    let mut contents = contents.into_iter();
    let content = contents.next().unwrap_or_default();
    let parts = names.into_iter().zip(contents);
    let parts = parts.map(|((class, _, name), content)| Part {
        name,
        extension: class.extension,
        content,
    });
    Ok(NewScenario {
        content,
        parts: parts.collect(),
    })
}

/// Tests for the copies.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::aimbeast::format::{StructArray, Tag, TagValue};
    use crate::games::aimbeast::parts::{NamedValue, encode, number, text};
    use crate::games::aimbeast::schema;

    /// Builds a list of things at some places along the first axis.
    fn things(list: &'static str, places: &[f32]) -> NamedValue {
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
}
