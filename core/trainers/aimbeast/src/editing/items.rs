//! Changes the lists of a map file (docs/builder.md).

use crate::common::meshes::parts;
use crate::common::pads::TrackPad;
use crate::common::places::{find_tag, kind, placement};
use crate::file::format::{FString, Record, Tag, TagValue, Value};
use crate::spawn::write::marker;
use crate::zone::things::{PAD, PAD_FIELDS, PADS, PORTAL, PORTAL_FIELDS, PORTALS};
use crate::zone::write::Things;
use contracts::draft::{Item, Kind};
use contracts::scenario::map::Spawn;
use geometry::mesh::Placement;
use support::draft::{Body, fresh};
use support::settings::shorten;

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

/// The records of a map.
pub(crate) struct Items<'a>(pub &'a mut Vec<Record>);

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
                    is_hidden: list == LISTS[1].0,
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
        let places = structs_mut(self.0, &places(list)).ok_or(NOTHING)?;
        let count = places.len();
        let mut tags = places[index].clone();
        write(&mut tags, &body.beside(), body.can_size);
        places.push(tags);
        if let Some(Value::Strs(classes)) = find_mut(self.0, list) {
            classes.truncate(count);
            classes.push(classes[index].clone());
        }
        if let Some(Value::Ints(groups)) = self.groups(list) {
            groups.resize(count, 1);
            groups.push(groups[index]);
        }
        Ok(())
    }

    /// Lists what can be added.
    pub fn kinds() -> Vec<Kind> {
        KINDS.iter().map(|(kind, ..)| *kind).collect()
    }

    /// Puts something new around a place, behind all others of its list.
    pub fn add(&mut self, kind: &str, middle: [f64; 3]) -> Result<(), String> {
        let mut kinds = KINDS.iter();
        let found = kinds.find(|(known, ..)| known.id == kind);
        let (_, list, class) = *found.ok_or("nothing like this can be added")?;
        let places = structs_mut(self.0, &places(list)).ok_or(NO_LIST)?;
        let index = places.len();
        places.push(crate::common::places::transform(&marker(
            class,
            &Spawn::default(),
        )));
        let Some(Value::Strs(classes)) = find_mut(self.0, list) else {
            return Err(NO_LIST.to_owned());
        };
        classes.truncate(index);
        classes.push(crate::common::places::class(class));
        if let Some(Value::Ints(groups)) = self.groups(list) {
            groups.resize(index + 1, 1);
        }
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
        Ok(())
    }

    /// Takes away the spawn points for the bots of a group, or of all of them.
    pub fn clear(&mut self, group: Option<i32>) {
        let list = LISTS[2].0;
        let groups = match self.groups(list) {
            Some(Value::Ints(groups)) => groups.clone(),
            _ => Vec::new(),
        };
        let count = structs_mut(self.0, &places(list)).map_or(0, |places| places.len());
        for index in (0..count).rev() {
            let own = groups.get(index).copied().unwrap_or(1);
            if group.is_none_or(|group| group == own) {
                let _ = self.remove(&format!("{list}:{index}"));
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

    /// Adds the launch pads of a track behind all others, and returns their fields.
    pub fn lay(&mut self, gates: &[TrackPad]) -> Vec<Vec<Tag>> {
        let mut things = Things::default();
        things.add_tracks(gates);
        let [(name, value), _] = things.records();
        let Value::Structs(new) = &value else {
            return Vec::new();
        };
        let pads = new.elements.clone();
        match structs_mut(self.0, name) {
            Some(old) => old.extend(pads.clone()),
            None => self.0.push(Record {
                name: name.into(),
                value,
            }),
        }
        pads
    }

    /// Takes launch pads with these fields away. Those that somebody has moved stay.
    pub fn unlay(&mut self, pads: &[Vec<Tag>]) {
        if let Some(all) = structs_mut(self.0, PADS.name) {
            all.retain(|pad| !pads.contains(pad));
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
        Ok(())
    }

    /// Returns the groups of the items in a list, if they have any.
    fn groups(&mut self, list: &str) -> Option<&mut Value> {
        (list == LISTS[2].0)
            .then(|| find_mut(self.0, GROUPS))
            .flatten()
    }
}
