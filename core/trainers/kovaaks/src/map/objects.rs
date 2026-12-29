//! Reads the values of the objects of a JSON map as the game does (0x1411141c0, 0x1411145a0, 0x1409db4e0 and 0x1409dc090,
//! docs/porting-followup.md, C-107).
//!
//! It writes down what the game takes from each object, so that everything that reads the map afterwards reads the same: names in their
//! usual case, a place for each object, and all properties that its kind has, with their usual values if the file has none that fit.

#[cfg(test)]
mod tests;

use crate::file::json::vector;
use crate::file::value::Value;
use crate::map::{meshes, props};
use constants::Numbers;
use serde::Deserialize;
use std::collections::BTreeMap;

/// The properties of a kind of objects, each with its usual value, which also tells what kind of value it takes.
type Properties<'a> = Vec<(String, Value<'a>)>;

/// What the game knows about the objects of maps.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Objects<'a> {
    /// The names of brushes, which say what they stop.
    brushes: Vec<String>,
    /// The objects that do something.
    #[serde(borrow)]
    objects: BTreeMap<String, Properties<'a>>,
    /// The properties of props.
    #[serde(borrow)]
    props: Properties<'a>,
    /// The props that have no properties.
    bare_props: Vec<String>,
}

/// All that the game knows about the objects of maps.
static OBJECTS: Numbers<Objects<'static>> = Numbers::new("kovaaks/objects");

/// Reads what the game knows about them.
pub(crate) fn load() {
    OBJECTS.load();
}

/// Replaces the values of all objects of a map with this scale by what the game takes from them.
pub(crate) fn settle(map: &mut Value, scale: f64) {
    let Some(Value::List(objects)) = map.field_mut("objects") else {
        return;
    };
    for object in objects {
        settle_names(object);
        settle_place(object, scale);
        settle_properties(object);
    }
}

/// Writes a name of an object as the game does, if it is one of the known ones in another case (0x1415d89b0).
fn rename(object: &mut Value, key: &'static str, mut known: impl Iterator<Item = &'static str>) {
    let own = object[key].as_str();
    let found = own.and_then(|own| known.find(|name| name.eq_ignore_ascii_case(own)));
    if let Some(found) = found.filter(|found| own != Some(*found)) {
        object.set(key, Value::Text(found.into()));
    }
}

/// Writes the names of an object and its mesh as the game does.
fn settle_names(object: &mut Value) {
    match object["type"].as_str() {
        Some("brush") => {
            rename(
                object,
                "name",
                OBJECTS.load().brushes.iter().map(String::as_str),
            );
            rename(object, "mesh", meshes::names());
        }
        Some("gameObject") => rename(
            object,
            "name",
            OBJECTS.load().objects.keys().map(String::as_str),
        ),
        Some("prop") => rename(object, "name", props::names()),
        _ => {}
    }
}

/// Gives an object in a map with this scale a place, a turn and a size. Each of them that is not three numbers has its usual value, and the
/// usual size does not depend on the scale of the map (0x1409db4e0 and 0x1409e2c90).
fn settle_place(object: &mut Value, scale: f64) {
    for (key, usual) in [("location", 0.0), ("rotation", 0.0), ("scale", 1.0 / scale)] {
        if vector(&object[key]).is_none() {
            object.set(
                key,
                Value::Text(format!("{usual}, {usual}, {usual}").into()),
            );
        }
    }
}

/// Returns the properties that an object has in the game.
fn table(object: &Value) -> Option<&'static Properties<'static>> {
    let name = object["name"].as_str().unwrap_or_default();
    match object["type"].as_str() {
        Some("gameObject") => OBJECTS.load().objects.get(name),
        Some("prop") if !OBJECTS.bare_props.iter().any(|bare| bare == name) => {
            Some(&OBJECTS.load().props)
        }
        _ => None,
    }
}

/// Tells whether a property with this usual value takes another one. A number with a fraction must be written as one, so it does not take
/// `2`, and a whole one must not be below 0 (0x1409dc090).
fn takes(usual: &Value, value: &Value) -> bool {
    match (usual, value) {
        (Value::Flag(_), Value::Flag(_)) | (Value::Text(_), Value::Text(_)) => true,
        (Value::Number(usual), Value::Number(value)) if usual.is_f64() => value.is_f64(),
        (Value::Number(_), Value::Number(value)) => value.is_u64(),
        _ => false,
    }
}

/// Gives an object all properties of its kind and no others. The last value that fits counts (0x1409b6d60 and 0x1409dc090).
fn settle_properties<'a>(object: &mut Value<'a>) {
    let Some(table) = table(object) else {
        return;
    };
    let own = object["properties"].items();
    let properties = table.iter().map(|(name, usual)| {
        let named = own.iter().filter(|property| {
            let own = property["name"].as_str();
            own.is_some_and(|own| own.eq_ignore_ascii_case(name))
        });
        let mut values = named.map(|property| &property["value"]);
        let value = values.rfind(|value| takes(usual, value)).unwrap_or(usual);
        Value::Object(vec![
            ("name".into(), Value::Text(name.as_str().into())),
            ("value".into(), value.clone()),
        ])
    });
    let properties: Vec<Value<'a>> = properties.collect();
    object.set("properties", Value::List(properties));
}
