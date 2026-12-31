//! Changes the lists of a map file (docs/builder.md).

use crate::common::meshes::parts;
use crate::common::pads::TrackPad;
use crate::common::places::{find_tag, kind, placement};
use crate::common::portals::PORTAL;
use crate::common::rides::Ride;
use crate::editing::marks::{Copied, Host, Marks};
use crate::file::format::{FString, Record, Tag, TagValue, Value};
use crate::spawn::write::marker;
use crate::zone::things::{PAD, PAD_FIELDS, PADS, PORTAL_FIELDS, PORTALS};
use crate::zone::trapdoors::CONTAINERS;
use crate::zone::write::{Things, is_deadly};
use contracts::draft::{Item, Kind, Model};
use contracts::scenario::map::Spawn;
use geometry::mesh::Placement;
use support::draft::{Body, fresh};
use support::settings::shorten;

/// A launch pad or a block that a path has laid: its list and its fields.
pub(super) type Laid = (&'static str, Vec<Tag>);

/// The lists of classes, each with what its items are. Another list has their places.
const LISTS: [(&str, &str); 4] = [
    ("Objects", "block"),
    ("InvisibleWalls", "block"),
    ("AISpawnPoints", "spawn"),
    ("PSpawnPoints", "spawn"),
];

/// The list with the group of each spawn point for bots.
const GROUPS: &str = "AISpawnPointsGroups";

/// Names spawn points for bots in a change.
const BOTS: &str = "bots";

/// What can be added, each with its list and the name of its class.
const KINDS: [(Kind, &str, &str); 7] = [
    (kind_of("cube", "Cube"), LISTS[0].0, "SM_Cube_1x1"),
    (kind_of("ball", "Ball"), LISTS[0].0, "SM_Sphere_2x2"),
    (
        kind_of("cylinder", "Cylinder"),
        LISTS[0].0,
        "SM_Cylinder_2x2",
    ),
    (kind_of("ramp", "Ramp"), LISTS[0].0, "SM_Angle_1x1_B"),
    (
        kind_of("wall", "Invisible wall"),
        LISTS[1].0,
        "Invisible_Block",
    ),
    (
        kind_of(BOTS, "Spawn point for bots"),
        LISTS[2].0,
        "AI_Spawn",
    ),
    (
        kind_of("player", "Spawn point for the player"),
        LISTS[3].0,
        "P_Spawn",
    ),
];

/// Describes something that can be added.
const fn kind_of(id: &'static str, name: &'static str) -> Kind {
    Kind { id, name }
}

/// Reason for items that the map does not have.
const NOTHING: &str = "the map has no such item";

/// Reason for maps without one of the usual lists.
const NO_LIST: &str = "the map has no list for this";

/// Reason to keep teleporters.
const COUNTED: &str = "a teleporter cannot be deleted, because others count on its number";

/// Reason to have no copies of teleporters in shapes, which could not go away again.
const NO_COPIES: &str =
    "teleporters cannot be copied into a shape, because others count on their numbers";

/// The records of a map, and what the changes have done with it.
pub(crate) struct Items<'a>(pub &'a mut Vec<Record>, pub &'a mut Marks);

/// Finds the value of a record.
fn find<'a>(records: &'a [Record], name: &str) -> Option<&'a Value> {
    let mut records = records.iter();
    let record = records.find(|record| record.name.to_string() == name)?;
    Some(&record.value)
}

/// Finds the value of a record to change it.
fn find_mut<'a>(records: &'a mut [Record], name: &str) -> Option<&'a mut Value> {
    let mut records = records.iter_mut();
    let record = records.find(|record| record.name.to_string() == name)?;
    Some(&mut record.value)
}

/// Returns the structs in a list.
fn structs<'a>(records: &'a [Record], name: &str) -> &'a [Vec<Tag>] {
    match find(records, name) {
        Some(Value::Structs(found)) => &found.elements,
        _ => &[],
    }
}

/// Returns the structs in a list to change them.
fn structs_mut<'a>(records: &'a mut [Record], name: &str) -> Option<&'a mut Vec<Vec<Tag>>> {
    match find_mut(records, name) {
        Some(Value::Structs(found)) => Some(&mut found.elements),
        _ => None,
    }
}

/// Returns the name of the list with the places of the items in another one.
fn places(list: &str) -> String {
    if [PADS.name, PORTALS.name].contains(&list) {
        list.to_owned()
    } else {
        format!("{list}Transform")
    }
}

/// Returns the fields of a struct that say where its item is.
fn transform(tags: &[Tag]) -> &[Tag] {
    let mut fields = [PAD_FIELDS[0], PORTAL_FIELDS[0]].into_iter();
    let own = fields.find_map(|name| find_tag(tags, name));
    match own {
        Some(TagValue::Transform(own)) => own,
        _ => tags,
    }
}

/// Returns the fields of a struct that say where its item is, to change them.
fn transform_mut(tags: &mut Vec<Tag>) -> &mut Vec<Tag> {
    let own = tags.iter().position(|tag| {
        let name = tag.name.to_string();
        let is_place = name == PAD_FIELDS[0] || name == PORTAL_FIELDS[0];
        is_place && matches!(tag.value, TagValue::Transform(_))
    });
    let Some(own) = own else { return tags };
    match &mut tags[own].value {
        TagValue::Transform(own) => own,
        _ => unreachable!("only transforms are found"),
    }
}

/// Gives a field another value.
fn put(tags: &mut Vec<Tag>, name: &'static str, value: TagValue) {
    let old = tags.iter_mut().find(|tag| tag.name.to_string() == name);
    match old {
        Some(tag) => tag.value = value,
        None => tags.push(Tag {
            name: FString::from(name),
            array_index: 0,
            value,
        }),
    }
}

/// Writes where an item is. One without a size keeps its old one.
fn write(tags: &mut Vec<Tag>, place: &Placement, can_size: bool) {
    let tags = transform_mut(tags);
    let turn = place.rotation;
    let turn = [turn.x, turn.y, turn.z, turn.w].map(|part| part as f32);
    let vector = |point: [f64; 3]| TagValue::Vector(point.map(|axis| axis as f32));
    put(tags, "Rotation", TagValue::Quat(turn));
    put(tags, "Translation", vector(place.position.axes()));
    if can_size {
        put(tags, "Scale3D", vector(place.scale.axes()));
    }
}

/// Describes a block. One with an unknown shape has no size.
fn block(kind: &str, place: Placement) -> Body {
    match parts(kind) {
        Some(parts) => Body::of_parts(place, &parts, 1.0),
        None => Body::mark(place),
    }
}

/// Returns something new and its list.
fn novelty(kind: &str) -> Result<(&'static str, Host), &'static str> {
    let mut kinds = KINDS.iter();
    let found = kinds.find(|(known, ..)| known.id == kind);
    let (_, list, class) = *found.ok_or("nothing like this can be added")?;
    let host = Host {
        class: Some(crate::common::places::class(class)),
        place: crate::common::places::transform(&marker(class, &Spawn::default())),
        group: 1,
    };
    Ok((list, host))
}

impl Items<'_> {
    /// Returns what an item of a list is, and where.
    fn read(&self, list: &str, index: usize) -> Option<(Body, &'static str, String)> {
        let tags = structs(self.0, &places(list)).get(index)?;
        let place = placement(transform(tags));
        for (name, shape) in [(PADS.name, PAD), (PORTALS.name, PORTAL)] {
            if list == name {
                let name = format!("{} {}", shape.name, index + 1);
                return Some((Body::new(place, &shape.ends()), "zone", name));
            }
        }
        let (_, what) = LISTS.iter().find(|(name, _)| *name == list)?;
        if *what == "spawn" {
            return Some((Body::mark(place), what, self.spawn(list, index)));
        }
        let Some(Value::Strs(classes)) = find(self.0, list) else {
            return None;
        };
        let kind = kind(classes.get(index)?);
        Some((block(&kind, place), what, shorten(&kind)))
    }

    /// Names a spawn point.
    fn spawn(&self, list: &str, index: usize) -> String {
        let group = match find(self.0, GROUPS) {
            Some(Value::Ints(groups)) => groups.get(index).copied(),
            _ => None,
        };
        if list == LISTS[2].0 {
            format!("Bots of group {}", group.unwrap_or(1))
        } else {
            "Player".to_owned()
        }
    }

    /// Lists everything that somebody can change.
    pub fn all(&self) -> Vec<Item> {
        let lists = LISTS.iter().map(|(name, _)| *name);
        let lists = lists.chain([PADS.name, PORTALS.name]);
        let items = lists.flat_map(|list| {
            let count = structs(self.0, &places(list)).len();
            (0..count).filter_map(move |index| {
                let (body, kind, name) = self.read(list, index)?;
                Some(Item {
                    is_hidden: list == LISTS[1].0 || is_deadly(&name),
                    change: self.1.of(list, index),
                    ..body.item(format!("{list}:{index}"), kind, name, 1.0)
                })
            })
        });
        items.collect()
    }

    /// Finds an item by its name.
    fn find<'i>(&self, id: &'i str) -> Result<(&'i str, usize, Body), &'static str> {
        let (list, index) = id.split_once(':').ok_or(NOTHING)?;
        let index = index.parse().map_err(|_| NOTHING)?;
        let (body, ..) = self.read(list, index).ok_or(NOTHING)?;
        Ok((list, index, body))
    }

    /// Puts the middle of an item somewhere, and gives it a size and a turn.
    pub fn place(&mut self, id: &str, wanted: [[f64; 3]; 3]) -> Result<(), String> {
        let (list, index, body) = self.find(id)?;
        let place = body.put(wanted, 1.0)?;
        let places = structs_mut(self.0, &places(list)).ok_or(NOTHING)?;
        write(&mut places[index], &place, body.can_size);
        Ok(())
    }

    /// Puts a copy of an item next to it, behind all others of its list.
    pub fn copy(&mut self, id: &str) -> Result<(), String> {
        let (list, index, body) = self.find(id)?;
        let mut host = self.host_at(list, index).ok_or(NOTHING)?;
        write(&mut host.place, &body.beside(), body.can_size);
        self.bring(list, host, None)?;
        Ok(())
    }

    /// Remembers what the change now copies, so that a later one can copy the same.
    pub fn learn(&mut self, of: &Model) -> Result<(), String> {
        let (list, host) = match of {
            Model::Item(id) => {
                let (list, index, _) = self.find(id)?;
                (list, self.host_at(list, index).ok_or(NOTHING)?)
            }
            Model::Kind(kind) => novelty(kind)?,
            Model::Change(change) => {
                let copied = self.model(*change).ok_or(NOTHING)?;
                (copied.list.as_str(), copied.host.clone())
            }
        };
        if list == PORTALS.name {
            return Err(NO_COPIES.to_owned());
        }
        let list = list.to_owned();
        let by = self.1.now;
        self.1.models.push(Copied { by, list, host });
        Ok(())
    }

    /// Returns what a change has copied.
    fn model(&self, change: usize) -> Option<&Copied> {
        self.1.models.iter().find(|copied| copied.by == change)
    }

    /// Puts copies of what the change now copies behind all others, each with its middle, its size and its turn.
    pub fn multiply(&mut self, places: &[[[f64; 3]; 3]]) -> Result<(), String> {
        let now = self.1.now;
        let Copied { list, host, .. } = self.model(now).ok_or(NOTHING)?.clone();
        for place in places {
            let index = self.bring(&list, host.clone(), Some(now))?;
            self.place(&format!("{list}:{index}"), *place)?;
        }
        Ok(())
    }

    /// Lists what can be added.
    pub fn kinds() -> Vec<Kind> {
        KINDS.iter().map(|(kind, ..)| *kind).collect()
    }

    /// Puts something new around a place, behind all others of its list.
    pub fn add(&mut self, kind: &str, middle: [f64; 3]) -> Result<(), String> {
        let (list, host) = novelty(kind)?;
        let index = self.bring(list, host, None)?;
        self.place(&format!("{list}:{index}"), fresh(middle))
    }

    /// Adds a spawn point for the bots of a group around a place.
    pub fn host(&mut self, middle: [f64; 3], group: i32) -> Result<(), String> {
        self.add(BOTS, middle)?;
        if let Some(Value::Ints(groups)) = self.groups(LISTS[2].0)
            && let Some(last) = groups.last_mut()
        {
            *last = group;
        }
        let now = self.1.now;
        self.1.make(LISTS[2].0, self.hosts() - 1, Some(now));
        Ok(())
    }

    /// Counts the spawn points for bots.
    fn hosts(&self) -> usize {
        structs(self.0, &places(LISTS[2].0)).len()
    }

    /// Returns what an item of a list is.
    fn host_at(&self, list: &str, index: usize) -> Option<Host> {
        let class = match find(self.0, list) {
            Some(Value::Strs(classes)) => classes.get(index).cloned(),
            _ => None,
        };
        let group = match find(self.0, GROUPS) {
            Some(Value::Ints(groups)) if list == LISTS[2].0 => groups.get(index).copied(),
            _ => None,
        };
        Some(Host {
            class,
            place: structs(self.0, &places(list)).get(index)?.clone(),
            group: group.unwrap_or(1),
        })
    }

    /// Takes away what a change has made, and brings the spawn points back that it has replaced.
    pub fn take_back(&mut self, change: usize) {
        for list in LISTS.map(|(name, _)| name).into_iter().chain([PADS.name]) {
            let count = structs(self.0, &places(list)).len();
            for index in (0..count).rev() {
                if self.1.of(list, index) == Some(change) {
                    let _ = self.remove(&format!("{list}:{index}"));
                }
            }
        }
        for (host, made) in self.1.take_back(change) {
            let _ = self.bring(LISTS[2].0, host, made);
        }
    }

    /// Puts an item behind all others of a list, and returns its number. It knows the change that makes it.
    fn bring(
        &mut self,
        list: &str,
        host: Host,
        made: Option<usize>,
    ) -> Result<usize, &'static str> {
        let index = structs(self.0, &places(list)).len();
        if let Some(class) = host.class {
            let Some(Value::Strs(classes)) = find_mut(self.0, list) else {
                return Err(NO_LIST);
            };
            classes.truncate(index);
            classes.push(class);
        }
        let places = structs_mut(self.0, &places(list)).ok_or(NO_LIST)?;
        places.push(host.place);
        if let Some(Value::Ints(groups)) = self.groups(list) {
            groups.resize(index, 1);
            groups.push(host.group);
        }
        self.1.make(list, index, made);
        Ok(index)
    }

    /// Takes away the spawn points for the bots of a group, or of all of them.
    pub fn clear(&mut self, group: Option<i32>) {
        for index in (0..self.hosts()).rev() {
            let host = self.host_at(LISTS[2].0, index);
            let host = host.filter(|host| group.is_none_or(|group| group == host.group));
            if let Some(host) = host {
                self.1.retire(LISTS[2].0, index, host);
                let _ = self.remove(&format!("{}:{index}", LISTS[2].0));
            }
        }
    }

    /// Returns the groups of all spawn points for bots, which an older map gets now.
    pub fn numbers(&mut self) -> Vec<i32> {
        if find(self.0, GROUPS).is_none() {
            let count = structs(self.0, &places(LISTS[2].0)).len();
            self.0.push(Record {
                name: GROUPS.into(),
                value: Value::Ints(vec![1; count]),
            });
        }
        match find(self.0, GROUPS) {
            Some(Value::Ints(groups)) => groups.clone(),
            _ => Vec::new(),
        }
    }

    /// Adds the launch pads of a track or the blocks of rides behind all others, and returns their fields.
    pub fn lay(&mut self, gates: &[TrackPad], rides: Vec<Ride>) -> Vec<Laid> {
        let mut things = Things::default();
        things.rides = rides;
        things.add_tracks(gates);
        let lists = things.records().into_iter().filter_map(|(name, value)| {
            let Value::Structs(new) = &value else {
                return None;
            };
            let laid = new.elements.clone();
            match structs_mut(self.0, name) {
                Some(old) => old.extend(laid.clone()),
                None if laid.is_empty() => {}
                None => self.0.push(Record {
                    name: name.into(),
                    value,
                }),
            }
            Some(laid.into_iter().map(move |thing| (name, thing)))
        });
        lists.flatten().collect()
    }

    /// Takes what a path has laid away, and returns it. What somebody has moved stays.
    pub fn unlay(&mut self, laid: &[Laid]) -> Vec<Laid> {
        let mut gone = Vec::new();
        for list in [PADS.name, CONTAINERS.name] {
            let Some(all) = structs_mut(self.0, list) else {
                continue;
            };
            let is_laid = |thing: &Vec<Tag>| laid.iter().any(|it| it.0 == list && it.1 == *thing);
            let (taken, others): (Vec<_>, Vec<_>) = std::mem::take(all)
                .into_iter()
                .enumerate()
                .partition(|(_, thing)| is_laid(thing));
            *all = others.into_iter().map(|(_, thing)| thing).collect();
            for (index, _) in taken.iter().rev() {
                self.1.forget(list, *index);
            }
            gone.extend(taken.into_iter().map(|(_, thing)| (list, thing)));
        }
        gone
    }

    /// Puts back what a path had taken away.
    pub fn relay(&mut self, laid: Vec<Laid>) {
        for (list, thing) in laid {
            if let Some(all) = structs_mut(self.0, list) {
                all.push(thing);
            }
        }
    }

    /// Takes an item away.
    pub fn remove(&mut self, id: &str) -> Result<(), String> {
        let (list, index, _) = self.find(id)?;
        if list == PORTALS.name {
            return Err(COUNTED.to_owned());
        }
        let places = structs_mut(self.0, &places(list)).ok_or(NOTHING)?;
        places.remove(index);
        if let Some(Value::Strs(classes)) = find_mut(self.0, list) {
            classes.remove(index);
        }
        if let Some(Value::Ints(groups)) = self.groups(list)
            && index < groups.len()
        {
            groups.remove(index);
        }
        self.1.forget(list, index);
        Ok(())
    }

    /// Returns the groups of the items in a list, if they have any.
    fn groups(&mut self, list: &str) -> Option<&mut Value> {
        (list == LISTS[2].0)
            .then(|| find_mut(self.0, GROUPS))
            .flatten()
    }
}
