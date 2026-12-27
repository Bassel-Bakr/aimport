//! Changes a copy of a scenario and of the files that it names (docs/builder.md).

pub(crate) mod items;
pub(crate) mod lists;
pub(crate) mod marks;
pub(crate) mod path;
#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use std::error::Error;

use crate::editing::items::Items;
use crate::editing::lists::{BOTS, all, describe, grow, last_bot, shrink};
use crate::editing::marks::Marks;
use crate::editing::path::Course;
use crate::file::files::parse;
use crate::file::format::{Container, FString, Record, SaveObject, Value};
use crate::file::parts::NamedValue;
use crate::file::schema::{BOT, CHARACTER, Class, MAP, MOVEMENT, RECORDING, SCENARIO, WEAPON};
use contracts::draft::{
    About, Change, Dial, Draft, Goal, Group, Order, Pick, Sheet, dial, is_fleeting,
};
use contracts::trainer::{FileName, FindFile};
use contracts::{NewScenario, Part};
use support::draft::{Usual, choice, setting, sort, usual};

/// Names the settings of the scenario itself in a change.
const TOP: &str = "top";

/// The setting with the version of the game that wrote a file.
const VERSION: &str = "GameVersion";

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

/// The settings that decide about the points. What a miss costs is an event, which is not among them.
const DIALS: &[Dial] = &[
    dial(Goal::Kill, TOP, "ScorePerKill"),
    dial(Goal::Hit, TOP, "ScorePerBodyHit"),
    Dial {
        states: Some(["NONE", "ACCURACY"]),
        ..dial(Goal::Accuracy, TOP, "PrimaryScoreMultiplier")
    },
];

/// What a scenario says about itself. Its description is only in the workshop.
const ABOUT: About = About {
    group: TOP,
    text: None,
    picks: &[
        Pick {
            key: "ScenarioType",
            label: "Type of aim",
            options: &[("", &["CLICKING", "TRACKING", "SWITCHING"])],
        },
        Pick {
            key: "Difficulty",
            label: "Difficulty",
            options: &[("", &["EASY", "MEDIUM", "HARD", "VERY HARD"])],
        },
    ],
    tags: None,
    can_add: false,
};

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
            Some(Value::Float(count)) => count
                .round()
                .clamp(1.0, AIMBEAST.editing.most_profiles as f32)
                as usize,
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

    /// Gives settings other values, also those that an older file lacks.
    fn put_all(&mut self, settings: impl IntoIterator<Item = NamedValue>) {
        for (name, value) in settings {
            let mut records = self.object.records.iter_mut();
            match records.find(|record| record.name.to_string() == name) {
                Some(record) => record.value = value,
                None => self.object.records.push(Record {
                    name: name.into(),
                    value,
                }),
            }
        }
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
            let (kind, value) = describe(&record.value)?;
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
            lists: all(&self.object.records),
        }
    }
}

/// Adds all files that the ones in the list use, if they are there.
fn load(files: &mut Vec<Stored>, find_file: FindFile) {
    let mut index = 0;
    while index < files.len() && files.len() < AIMBEAST.editing.most_files {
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
pub(crate) fn edit(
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
    let mut trails = Vec::new();
    let mut marks = Marks::default();
    let lasts = lasting(order.changes);
    for (now, change) in order
        .changes
        .iter()
        .enumerate()
        .filter(|(now, _)| lasts[*now])
    {
        marks.now = now;
        match change {
            Change::Path { bot, points, speed } => {
                let speed = *speed;
                let course = Course { bot, points, speed };
                let known = (trails.as_slice(), &mut marks);
                let trail = course.apply(&mut files, known, name, find_file)?;
                trails.push(trail);
            }
            Change::Drop { change } => {
                path::take_back(&mut files, &mut trails, &mut marks, *change);
            }
            Change::Copies { of, places } => {
                let places = if is_fleeting(order.changes, now) {
                    &[]
                } else {
                    places.as_slice()
                };
                let map = files.iter().position(|file| is_used_map(&files, file));
                let map = map.ok_or(NO_MAP)?;
                let mut items = Items(&mut files[map].object.records, &mut marks);
                items.learn(of)?;
                items.multiply(places)?;
            }
            _ => apply(&mut files, &mut marks, change, find_file)?,
        }
        load(&mut files, find_file);
    }
    keep_used(&mut files);
    let map = files.iter_mut().find(|file| file.class.extension == "map");
    let items = map.map(|map| Items(&mut map.object.records, &mut marks).all());
    let sheet = Sheet {
        has_paths: items.is_some(),
        is_old: false,
        groups: files.iter().map(Stored::group).collect(),
        kinds: items.as_ref().map_or_else(Vec::new, |_| Items::kinds()),
        items: items.unwrap_or_default(),
        colours: None,
        light: None,
        dials: DIALS,
        about: ABOUT,
    };
    let files = write(files, name, order.name)?;
    Ok(Draft { sheet, files })
}

/// Tells for each change whether it has to be made. Paths and spawn points that go away again before anything else
/// happens leave nothing behind, and the search for a path would take long.
fn lasting(changes: &[Change]) -> Vec<bool> {
    let mut lasts = vec![true; changes.len()];
    let mut made: Vec<usize> = Vec::with_capacity(changes.len());
    for (now, change) in changes.iter().enumerate() {
        let last = made.last().copied();
        let gone = last.filter(|last| {
            let can_go = matches!(changes[*last], Change::Path { .. } | Change::Spawns { .. });
            can_go && matches!(change, Change::Drop { change } if change == last)
        });
        if let Some(gone) = gone {
            made.pop();
            lasts[gone] = false;
            lasts[now] = false;
        } else {
            made.push(now);
        }
    }
    lasts
}

/// Reason for shapes, which would need meshes.
const NO_SHAPES: &str =
    "Aimbeast has no meshes, so a shape can only become a path or spawn points here";

/// Reason for changes of a map that is missing or damaged.
const NO_MAP: &str = "the map cannot be read";

/// Reason for a map that needs no update.
const NO_OLD_MAPS: &str = "maps of Aimbeast have no old format";

/// Makes one change.
fn apply(
    files: &mut Vec<Stored>,
    marks: &mut Marks,
    change: &Change,
    find_file: FindFile,
) -> Result<(), String> {
    match change {
        Change::Set { group, key, value } => file(files, group)?.set(key, value),
        Change::Grow { group, list } => {
            grow(&mut file(files, group)?.object.records, list)?;
            if list == BOTS {
                own_bot(files, find_file);
            }
            Ok(())
        }
        Change::Shrink { group, list, index } => {
            shrink(&mut file(files, group)?.object.records, list, *index)
        }
        _ => change_map(files, marks, change),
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
    if let Some(cell) = last_bot(&mut files[0].object.records) {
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
fn change_map(files: &mut [Stored], marks: &mut Marks, change: &Change) -> Result<(), String> {
    let map = files.iter().position(|file| is_used_map(files, file));
    let map = map.ok_or(NO_MAP)?;
    let is_ordered = matches!(files[0].value("SpawnInOrderID?"), Some(Value::Bool(true)));
    let group = match files[0].value("BotsGroups") {
        Some(Value::Ints(groups)) => groups.first().copied().unwrap_or(1),
        _ => 1,
    };
    let mut items = Items(&mut files[map].object.records, marks);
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
        Change::Shape { .. } | Change::Labels { .. } | Change::Hide { .. } => {
            Err(NO_SHAPES.to_owned())
        }
        Change::Update => Err(NO_OLD_MAPS.to_owned()),
        Change::Spawns { places, is_only } => {
            if *is_only {
                items.clear((!is_ordered).then_some(group));
            }
            places.iter().try_for_each(|it| items.host(*it, group))
        }
        Change::Set { .. }
        | Change::Grow { .. }
        | Change::Shrink { .. }
        | Change::Path { .. }
        | Change::Copies { .. }
        | Change::Drop { .. } => Ok(()),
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
