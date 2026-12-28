//! Puts the map of a scenario together, with its zones and the paths of its spawn points. It is either a
//! JSON object or a Reflex map (docs/kovaaks-sce-format.md, section 5).

use crate::common::waypoints::Waypoints;
use crate::file::format;
use crate::file::value::Value;
use crate::map::colours::Colours;
use crate::map::json::{UNKNOWN, add_brush, add_game_object, add_prop};
use crate::map::labels;
use crate::map::read::Layout;
use crate::map::reflex;
use crate::path::read as paths;
use crate::zone::read as zones;
use crate::zone::read::effect;

/// Reads a map with this scale, by a file of this version of the game. One that cannot be read is empty.
pub(crate) fn read(map: &format::Map, scale: f64, version: &str) -> Layout {
    match map {
        format::Map::Json(text) => read_json(text, scale),
        format::Map::Reflex(text) => reflex::read(text, reflex::unplaced(version, scale)),
    }
}

/// Reads the objects of a JSON map with this scale.
pub(crate) fn read_json(text: &str, scale: f64) -> Layout {
    let mut layout = Layout::default();
    let Ok(map) = serde_json::from_str::<Value>(text) else {
        layout.add_caveat("the map cannot be read, so nothing of it is kept");
        return layout;
    };
    layout.colours = Colours::of(&map);
    let waypoints = Waypoints::of(&map);
    let origin = zones::origin(&map);
    for object in map["objects"].items() {
        let name = object["name"].as_str().unwrap_or("object without a name");
        let result = match object["type"].as_str() {
            Some("brush") => add_brush(object, name, scale, &mut layout),
            Some("gameObject") if waypoints.is_used(object) => Ok(()),
            Some("gameObject") => add_zone_or_other(object, name, &waypoints, origin, &mut layout),
            Some("prop") => add_prop(object, name, &mut layout),
            _ => Err(UNKNOWN),
        };
        if let Err(reason) = result {
            let mesh = object["mesh"].as_str();
            let mesh = mesh.map(|mesh| format!("{name} {mesh}"));
            layout.leave_out(mesh.as_deref().unwrap_or(name), reason);
        }
    }
    layout.looks.extend(labels::look(&layout.labels));
    layout
}

/// Adds an object that does something: a zone in a map with this origin, or something else.
fn add_zone_or_other(
    object: &Value,
    name: &str,
    waypoints: &Waypoints,
    origin: f64,
    layout: &mut Layout,
) -> Result<(), &'static str> {
    if let Some(effect) = effect(object, name, waypoints)? {
        layout.zones.push(zones::read(object, origin, effect)?);
        return Ok(());
    }
    add_game_object(object, name, paths::read(object, waypoints), layout)
}
