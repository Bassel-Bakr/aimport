//! Checks what the builder does with a copy of a scenario (docs/builder.md).

use std::collections::BTreeSet;

use crate::common;
use aimport_core::contracts::draft::{Change, Draft, Entry, Field, Group, Item, Order};
use aimport_core::contracts::trainer::{FileName, FindFile, Trainer};
use aimport_core::model::Scenario;

/// The name of the copies, which is nowhere in a scenario.
const COPY: &str = "Qz Copy";

/// Largest distance in centimetres that numbers in a file may move something.
const NEAR: f64 = 0.02;

/// Most items of a map that are put back to where they are.
const MOST: usize = 60;

/// A scenario and how to change it.
struct Original<'a> {
    /// Its game.
    game: &'a dyn Trainer,
    /// Its file.
    file: &'a [u8],
    /// Its name.
    name: &'a str,
    /// Finds the files that it needs.
    find_file: FindFile<'a>,
}

impl Original<'_> {
    /// Makes a copy with some changes.
    fn copy(&self, changes: &[Change]) -> Result<Draft, String> {
        let order = Order {
            name: COPY,
            changes,
        };
        let draft = self.game.edit(self.file, self.name, self.find_file, order);
        draft.map_err(|error| format!("it cannot be copied: {error}"))
    }

    /// Reads the scenario.
    fn read(&self) -> Result<Scenario, String> {
        let read = self.game.read(self.file, self.name, self.find_file);
        let (scenario, _) = read.map_err(|error| error.to_string())?;
        Ok(scenario)
    }

    /// Reads a copy.
    fn reread(&self, draft: &Draft) -> Result<Scenario, String> {
        let own = common::find_in(&draft.files);
        let find = |name: &FileName| own(name).or_else(|| (self.find_file)(name));
        let read = self.game.read(&draft.files.content, COPY, &find);
        let (scenario, _) = read.map_err(|error| format!("the copy cannot be read: {error}"))?;
        Ok(scenario)
    }
}

/// Leaves out where the values of a scenario come from, because a report shortens long names there.
fn without_sources(text: &str) -> String {
    let mut parts = text.split("sources: [");
    let mut result = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let mut is_quoted = false;
        let mut is_escaped = false;
        let end = part.find(|character| {
            let is_end = character == ']' && !is_quoted;
            is_quoted ^= character == '"' && !is_escaped;
            is_escaped = character == '\\' && !is_escaped;
            is_end
        });
        result.push_str(&part[end.unwrap_or_default()..]);
    }
    result
}

/// Describes everything about a scenario, with the names that the files of a copy had before.
fn describe(scenario: &Scenario, draft: &Draft) -> String {
    let mut text = without_sources(&format!("{scenario:?}"));
    let old = draft.sheet.groups.iter().skip(1);
    let mut names: Vec<_> = draft.files.parts.iter().zip(old).collect();
    names.sort_by_key(|(part, _)| std::cmp::Reverse(part.name.len()));
    for (part, group) in names {
        text = text.replace(&part.name, &group.name);
    }
    text
}

/// Returns the first difference of two texts.
fn difference(one: &str, other: &str) -> Option<String> {
    let mut pairs = one.chars().zip(other.chars());
    let start = pairs.position(|(one, other)| one != other);
    let start = start.or((one.len() != other.len()).then(|| one.len().min(other.len())))?;
    let part = |text: &str| {
        let part = text.chars().skip(start.saturating_sub(60)).take(140);
        part.collect::<String>()
    };
    Some(format!("{} is {}", part(one), part(other)))
}

/// Puts an item where it is already.
fn put_back(item: &Item) -> Change {
    Change::Place {
        item: item.id.clone(),
        middle: item.middle,
        size: item.size,
        turn: item.turn,
    }
}

/// Returns the largest distance between the places of everything in the maps of two scenarios.
fn movement(one: &Scenario, other: &Scenario) -> f64 {
    let places = |scenario: &Scenario| {
        let map = scenario.geometry.iter().map(|map| &map.value);
        let points = map.flat_map(|map| {
            let solids = map.solids.iter().flat_map(|it| [it.position, it.size]);
            let zones = map.zones.iter().flat_map(|it| [it.position, it.size]);
            let spawns = map.player_spawns.iter().map(|it| it.position);
            solids.chain(zones).chain(spawns).collect::<Vec<_>>()
        });
        points.collect::<Vec<_>>()
    };
    let [one, other] = [places(one), places(other)];
    if one.len() != other.len() {
        return f64::INFINITY;
    }
    let pairs = one.iter().zip(&other);
    pairs
        .map(|(one, other)| (*one - *other).length())
        .fold(0.0, f64::max)
}

/// Where something new is put.
const PLACE: [f64; 3] = [123.0, -456.0, 789.0];

/// Checks that one of each kind can be added, and is where it was put.
fn check_kinds(original: &Original, old: &Draft) -> Result<(), String> {
    let kinds = old.sheet.kinds.iter();
    let changes = kinds.map(|kind| Change::Add {
        kind: kind.id.to_owned(),
        middle: PLACE,
    });
    let changes: Vec<_> = changes.collect();
    let new = original.copy(&changes)?;
    original.reread(&new)?;
    let items = new.sheet.items.iter();
    let is_near = |item: &&Item| {
        let mut axes = item.middle.iter().zip(PLACE);
        axes.all(|(one, other)| (one - other).abs() < NEAR)
    };
    let found = items.filter(is_near).count();
    if new.sheet.items.len() != old.sheet.items.len() + changes.len() || found < changes.len() {
        return Err(format!(
            "only {found} of {} new items are there",
            changes.len()
        ));
    }
    Ok(())
}

/// Returns all settings in the entries of a list.
fn all_fields(entries: &[Entry]) -> Vec<&Field> {
    let fields = entries.iter().flat_map(|entry| {
        let own = entry.fields.iter();
        let inner = entry
            .lists
            .iter()
            .flat_map(|list| all_fields(&list.entries));
        own.chain(inner)
    });
    fields.collect()
}

/// Returns the changes that give all settings in the lists of a group the values that they have, and that make each of the lists
/// longer and shorter again.
fn list_changes(group: &Group) -> Vec<Change> {
    let mut changes = Vec::new();
    for list in &group.lists {
        changes.extend(
            all_fields(&list.entries)
                .into_iter()
                .map(|field| Change::Set {
                    group: group.id.clone(),
                    key: field.key.clone(),
                    value: field.value.clone(),
                }),
        );
        if list.can_grow {
            let [group, list_name] = [group.id.clone(), list.key.to_owned()];
            changes.push(Change::Grow {
                group: group.clone(),
                list: list_name.clone(),
            });
            changes.push(Change::Shrink {
                group,
                list: list_name,
                index: list.entries.len(),
            });
        }
    }
    changes
}

/// Checks the copies of a scenario: one without changes is the same, items stay where they are put, and one that is
/// copied and removed again leaves nothing.
pub fn check(
    game: &dyn Trainer,
    file: &[u8],
    name: &str,
    find_file: FindFile,
) -> Result<BTreeSet<String>, String> {
    let original = Original {
        game,
        file,
        name,
        find_file,
    };
    let Ok(scenario) = original.read() else {
        return Ok(BTreeSet::from(["it cannot be read".to_owned()]));
    };
    let draft = original.copy(&[])?;
    let mut copy = original.reread(&draft)?;
    copy.name = scenario.name.clone();
    let copy = describe(&copy, &draft);
    if let Some(difference) = difference(&copy, &describe(&scenario, &draft)) {
        return Err(format!("the copy differs: {difference}"));
    }
    let items = &draft.sheet.items;
    let step = items.len().div_ceil(MOST).max(1);
    let changes: Vec<_> = items.iter().step_by(step).map(put_back).collect();
    let same = original.reread(&original.copy(&changes)?)?;
    let distance = movement(&scenario, &same);
    if distance > NEAR {
        return Err(format!("something in the map moves by {distance}"));
    }
    if let Some(item) = items.first() {
        let item = item.id.clone();
        let more = original.copy(&[Change::Copy { item }])?;
        let last = more.sheet.items.iter().find(|item| !items.contains(item));
        let last = last.ok_or("there is no copy of an item")?.id.clone();
        if more.sheet.items.len() != items.len() + 1 {
            return Err("an item is not copied once".to_owned());
        }
        let first = items[0].id.clone();
        let changes = [Change::Copy { item: first }, Change::Remove { item: last }];
        if original.copy(&changes)?.sheet.items != *items {
            return Err("an item is not removed again".to_owned());
        }
    }
    check_kinds(&original, &draft)?;
    let changes: Vec<_> = draft.sheet.groups.iter().flat_map(list_changes).collect();
    if original.copy(&changes)? != draft {
        return Err("a list does not stay the same".to_owned());
    }
    let kinds = items.iter().map(|item| format!("has a {}", item.kind));
    let lists = draft.sheet.groups.iter().flat_map(|group| &group.lists);
    let lists = lists.map(|list| format!("has the list {}", list.key));
    Ok(kinds.chain(lists).collect())
}
