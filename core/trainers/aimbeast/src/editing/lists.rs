//! The lists of a file whose entries somebody can change (docs/builder.md).
//!
//! A setting in a list has the name of the list, its position and its own name, with colons between them.

use crate::file::format::FString;
use crate::file::format::Record;
use crate::file::format::StructArray;
use crate::file::format::Tag;
use crate::file::format::TagValue;
use crate::file::format::Value;
use contracts::draft::Entry;
use contracts::draft::Field;
use contracts::draft::List;
use support::draft::Usual;
use support::draft::check;
use support::draft::choice;
use support::draft::setting;
use support::draft::usual;

/// The list with the bots of a scenario.
pub(crate) const BOTS: &str = "Bots";

/// The list with their groups of spawn points.
const GROUPS: &str = "BotsGroups";

/// The list with their weights.
const WEIGHTS: &str = "BotsWeight";

/// The list with the events of a scenario.
const EVENTS: &str = "Events";

/// The list with the actions of an event.
const ACTIONS: &str = "EventsTriggered";

/// The list with the points of a recoil pattern.
const PATTERN: &str = "RecoilPattern";

/// Reason for lists that cannot grow.
const FIXED: &str = "there is no such list that can grow or shrink";

/// Reason for entries that a list does not have.
const NOTHING: &str = "the list has no such entry";

/// The settings of a bot in the list.
const BOT_USUAL: &[Usual] = &[
    usual(BOTS, "File", ""),
    usual(GROUPS, "Group of spawn points", ""),
    usual(WEIGHTS, "Weight", ""),
];

/// The settings of an event.
const EVENT_USUAL: &[Usual] = &[
    choice(
        "EventTrigger",
        "When",
        &[
            "ON START",
            "TIMER",
            "SESSION TIME",
            "KILL COUNT",
            "ON KILL",
            "BOT COUNT",
            "ON MISS",
        ],
    ),
    usual("EventChance", "Chance", ""),
    usual("SessionTime", "Time for SESSION TIME", "s"),
    usual("BotsCount", "Bots for BOT COUNT", ""),
    usual("KillsRequired", "Kills for KILL COUNT", ""),
    usual("IntervalMin", "Shortest time for TIMER", "s"),
    usual("IntervalMax", "Longest time for TIMER", "s"),
    usual("EventTriggeredAmount", "Actions that happen", ""),
];

/// The settings of an action.
const ACTION_USUAL: &[Usual] = &[
    choice(
        "EventTriggered",
        "What",
        &[
            "SWITCH WEAPON",
            "DESTROY BOTS",
            "CYCLE BOTS",
            "UPDATE BOT AMOUNT",
            "POINTS BONUS",
            "POINTS PENALTY",
        ],
    ),
    usual("Weapon", "Weapon for SWITCH WEAPON", ""),
    usual("WhitelistedBots", "Bots that stay for DESTROY BOTS", ""),
    choice(
        "BotsCycleBehaviour",
        "Next bot for CYCLE BOTS",
        &["FORWARD", "BACK", "RANDOM", "INDEX"],
    ),
    usual("BotsCycleIndex", "Its number for INDEX", ""),
    usual("NewBotAmount", "Bots for UPDATE BOT AMOUNT", ""),
    usual("PointsBonusAmount", "Points for POINTS BONUS", ""),
    usual("PointsPenaltyAmount", "Points for POINTS PENALTY", ""),
];

/// The settings of a point of a recoil pattern.
const POINT_USUAL: &[Usual] = &[usual("0", "To the right", ""), usual("1", "Down", "")];

/// The place of a value in a file, to change it.
pub(crate) enum Cell<'a> {
    /// True or false.
    Switch(&'a mut bool),
    /// A whole number.
    Whole(&'a mut i32),
    /// A decimal number.
    Decimal(&'a mut f32),
    /// A text.
    Text(&'a mut FString),
}

impl Cell<'_> {
    /// Says what it takes.
    fn kind(&self) -> &'static str {
        match self {
            Self::Switch(_) => "switch",
            Self::Whole(_) | Self::Decimal(_) => "number",
            Self::Text(_) => "text",
        }
    }

    /// Gives it another value.
    pub fn set(self, value: &str) -> Result<(), String> {
        check(self.kind(), value)?;
        let number = value.trim().parse::<f64>().unwrap_or_default();
        match self {
            Self::Switch(old) => *old = value == "true",
            Self::Whole(_) if number.fract() != 0.0 => {
                return Err("it takes only whole numbers".to_owned());
            }
            Self::Whole(old) => *old = number as i32,
            Self::Decimal(old) => *old = number as f32,
            Self::Text(old) => *old = FString::new(value),
        }
        Ok(())
    }
}

/// Says what a setting with this value takes, and writes its value, unless it is a list.
pub(crate) fn describe(value: &Value) -> Option<(&'static str, String)> {
    Some(match value {
        Value::Bool(value) => ("switch", value.to_string()),
        Value::Int(value) => ("number", value.to_string()),
        Value::Float(value) => ("number", value.to_string()),
        Value::Str(value) => ("text", value.to_string()),
        _ => return None,
    })
}

/// Says the same about a setting in a struct.
fn describe_tag(value: &TagValue) -> Option<(&'static str, String)> {
    Some(match value {
        TagValue::Bool(value) => ("switch", value.to_string()),
        TagValue::Int(value) => ("number", value.to_string()),
        TagValue::Float(value) => ("number", value.to_string()),
        TagValue::Str(value) => ("text", value.to_string()),
        _ => return None,
    })
}

/// Returns the name of a tag without the number and the letters that the engine puts behind it.
fn name(tag: &Tag) -> String {
    let name = tag.name.to_string();
    name.split('_').next().unwrap_or_default().to_owned()
}

/// Finds the value of a record.
fn value<'a>(records: &'a [Record], wanted: &str) -> Option<&'a Value> {
    let mut records = records.iter();
    let record = records.find(|record| record.name.to_string() == wanted)?;
    Some(&record.value)
}

/// Finds the value of a record to change it.
fn value_mut<'a>(records: &'a mut [Record], wanted: &str) -> Option<&'a mut Value> {
    let mut records = records.iter_mut();
    let record = records.find(|record| record.name.to_string() == wanted)?;
    Some(&mut record.value)
}

/// Finds a setting to change it, also in a list.
pub(crate) fn find<'a>(records: &'a mut [Record], key: &str) -> Option<Cell<'a>> {
    let path: Vec<_> = key.split(':').collect();
    let (first, rest) = path.split_first()?;
    let value = value_mut(records, first)?;
    let (index, rest) = match rest.split_first() {
        Some((index, rest)) => (index.parse::<usize>().ok()?, rest),
        None => return own(value),
    };
    match value {
        Value::Structs(list) => in_struct(list.elements.get_mut(index)?, rest),
        _ if !rest.is_empty() => None,
        Value::Strs(list) => list.get_mut(index).map(Cell::Text),
        Value::Ints(list) => list.get_mut(index).map(Cell::Whole),
        Value::Floats(list) => list.get_mut(index).map(Cell::Decimal),
        _ => None,
    }
}

/// Returns the place of a value that is no list.
fn own(value: &mut Value) -> Option<Cell<'_>> {
    match value {
        Value::Bool(value) => Some(Cell::Switch(value)),
        Value::Int(value) => Some(Cell::Whole(value)),
        Value::Float(value) => Some(Cell::Decimal(value)),
        Value::Str(value) => Some(Cell::Text(value)),
        _ => None,
    }
}

/// Finds a setting in a struct, whose name has these parts. A point has its two numbers.
fn in_struct<'a>(tags: &'a mut [Tag], path: &[&str]) -> Option<Cell<'a>> {
    let (first, rest) = path.split_first()?;
    let is_wanted = |tag: &&mut Tag| matches!(tag.value, TagValue::Point(_)) || name(tag) == *first;
    let tag = tags.iter_mut().find(is_wanted)?;
    match (&mut tag.value, rest) {
        (TagValue::Point(axes), []) => axes
            .get_mut(first.parse::<usize>().ok()?)
            .map(Cell::Decimal),
        (TagValue::Structs(list), [index, rest @ ..]) => {
            in_struct(list.elements.get_mut(index.parse::<usize>().ok()?)?, rest)
        }
        (TagValue::Bool(value), []) => Some(Cell::Switch(value)),
        (TagValue::Int(value), []) => Some(Cell::Whole(value)),
        (TagValue::Float(value), []) => Some(Cell::Decimal(value)),
        (TagValue::Str(value), []) => Some(Cell::Text(value)),
        _ => None,
    }
}

/// Describes a setting in a list, whose whole name starts with this.
fn field(start: &str, key: &str, (kind, value): (&'static str, String), usual: &[Usual]) -> Field {
    Field {
        key: format!("{start}{key}"),
        ..setting(key, value, kind, usual)
    }
}

/// Lists all lists of a file.
pub(crate) fn all(records: &[Record]) -> Vec<List> {
    let lists = records.iter().filter_map(|record| {
        let key = record.name.to_string();
        match (key.as_str(), &record.value) {
            (BOTS, Value::Strs(names)) => Some(bots(records, names)),
            (EVENTS, Value::Structs(events)) => Some(events_of(events)),
            (PATTERN, Value::Structs(points)) => Some(pattern(points)),
            _ => None,
        }
    });
    lists.collect()
}

/// Lists the bots of a scenario.
fn bots(records: &[Record], names: &[FString]) -> List {
    let entry = |(index, name): (usize, &FString)| {
        let group = match value(records, GROUPS) {
            Some(Value::Ints(groups)) => groups.get(index).map(ToString::to_string),
            _ => None,
        };
        let weight = match value(records, WEIGHTS) {
            Some(Value::Floats(weights)) => weights.get(index).map(ToString::to_string),
            _ => None,
        };
        let values = [
            (BOTS, "text", Some(name.to_string())),
            (GROUPS, "number", group),
            (WEIGHTS, "number", weight),
        ];
        let fields = values.into_iter().filter_map(|(list, kind, value)| {
            Some(Field {
                key: format!("{list}:{index}"),
                ..setting(list, value?, kind, BOT_USUAL)
            })
        });
        Entry {
            name: format!("{}. {name}", index + 1),
            fields: fields.collect(),
            lists: Vec::new(),
        }
    };
    List {
        key: BOTS,
        label: "Bots",
        can_grow: true,
        entries: names.iter().enumerate().map(entry).collect(),
    }
}

/// Lists the settings of a struct, whose names start with this.
fn fields(start: &str, tags: &[Tag], usual: &[Usual]) -> Vec<Field> {
    let fields = tags.iter().filter_map(|tag| {
        let value = describe_tag(&tag.value)?;
        Some(field(start, &name(tag), value, usual))
    });
    fields.collect()
}

/// Returns the text of a setting in some of them.
fn text<'a>(fields: &'a [Field], label: &str) -> &'a str {
    let mut fields = fields.iter();
    let field = fields.find(|field| field.label == Some(label));
    field.map_or("", |field| &field.value)
}

/// Lists the events of a scenario.
fn events_of(events: &StructArray) -> List {
    let entry = |(index, tags): (usize, &Vec<Tag>)| {
        let start = format!("{EVENTS}:{index}:");
        let fields = fields(&start, tags, EVENT_USUAL);
        let actions = tags.iter().filter_map(|tag| match &tag.value {
            TagValue::Structs(list) if name(tag) == ACTIONS => Some(actions(&start, list)),
            _ => None,
        });
        Entry {
            name: format!("{}. {}", index + 1, text(&fields, "When")),
            lists: actions.collect(),
            fields,
        }
    };
    List {
        key: EVENTS,
        label: "Events",
        can_grow: false,
        entries: events.elements.iter().enumerate().map(entry).collect(),
    }
}

/// Lists the actions of an event, whose settings have names that start with this.
fn actions(start: &str, actions: &StructArray) -> List {
    let entry = |(index, tags): (usize, &Vec<Tag>)| {
        let fields = fields(&format!("{start}{ACTIONS}:{index}:"), tags, ACTION_USUAL);
        Entry {
            name: format!("{}. {}", index + 1, text(&fields, "What")),
            fields,
            lists: Vec::new(),
        }
    };
    List {
        key: ACTIONS,
        label: "Actions",
        can_grow: false,
        entries: actions.elements.iter().enumerate().map(entry).collect(),
    }
}

/// Lists the points of a recoil pattern.
fn pattern(points: &StructArray) -> List {
    let entry = |(index, tags): (usize, &Vec<Tag>)| {
        let axes = tags.iter().find_map(|tag| match tag.value {
            TagValue::Point(axes) => Some(axes),
            _ => None,
        });
        let axes = axes.into_iter().flatten().zip(["0", "1"]);
        let start = format!("{PATTERN}:{index}:");
        let fields = axes
            .map(|(value, axis)| field(&start, axis, ("number", value.to_string()), POINT_USUAL));
        Entry {
            name: format!("Point {}", index + 1),
            fields: fields.collect(),
            lists: Vec::new(),
        }
    };
    List {
        key: PATTERN,
        label: "Recoil pattern",
        can_grow: true,
        entries: points.elements.iter().enumerate().map(entry).collect(),
    }
}

/// Returns the name of the last bot of a scenario to change it.
pub(crate) fn last_bot(records: &mut [Record]) -> Option<&mut FString> {
    match value_mut(records, BOTS)? {
        Value::Strs(names) => names.last_mut(),
        _ => None,
    }
}

/// Repeats the last entry of a list that belongs to another one, which has this many entries. If it lacks some of them, they
/// get this value first.
fn repeat<T: Clone>(list: &mut Vec<T>, count: usize, missing: T) {
    list.resize(count, missing.clone());
    list.push(list.last().cloned().unwrap_or(missing));
}

/// Puts something like the last entry at the end of a list. The first point of a recoil pattern is at the crosshair.
pub(crate) fn grow(records: &mut [Record], list: &str) -> Result<(), String> {
    if list == PATTERN {
        let Some(Value::Structs(points)) = value_mut(records, PATTERN) else {
            return Err(FIXED.to_owned());
        };
        let first = || vec![Tag::point([0.0; 2])];
        let last = points.elements.last().cloned();
        points.elements.push(last.unwrap_or_else(first));
        return Ok(());
    }
    let count = match value_mut(records, list) {
        Some(Value::Strs(names)) if list == BOTS => {
            let count = names.len();
            repeat(names, count, FString::new(""));
            count
        }
        _ => return Err(FIXED.to_owned()),
    };
    if let Some(Value::Ints(groups)) = value_mut(records, GROUPS) {
        repeat(groups, count, 1);
    }
    if let Some(Value::Floats(weights)) = value_mut(records, WEIGHTS) {
        repeat(weights, count, 1.0);
    }
    Ok(())
}

/// Takes an entry out of a list. The last bot stays.
pub(crate) fn shrink(records: &mut [Record], list: &str, index: usize) -> Result<(), String> {
    match value_mut(records, list) {
        Some(Value::Structs(points)) if list == PATTERN => {
            return remove(&mut points.elements, index).ok_or_else(|| NOTHING.to_owned());
        }
        Some(Value::Strs(names)) if list == BOTS => {
            if names.len() == 1 {
                return Err("a scenario needs at least one bot".to_owned());
            }
            remove(names, index).ok_or(NOTHING)?;
        }
        _ => return Err(FIXED.to_owned()),
    }
    if let Some(Value::Ints(groups)) = value_mut(records, GROUPS) {
        remove(groups, index);
    }
    if let Some(Value::Floats(weights)) = value_mut(records, WEIGHTS) {
        remove(weights, index);
    }
    Ok(())
}

/// Takes an entry out of some, if it is there.
fn remove<T>(list: &mut Vec<T>, index: usize) -> Option<()> {
    (index < list.len()).then(|| {
        list.remove(index);
    })
}
