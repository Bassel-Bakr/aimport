//! Puts the map of a scenario together, with its zones and the paths of its spawn points. It is either a
//! JSON object or a Reflex map (docs/kovaaks-sce-format.md, section 5).

use crate::KOVAAKS;
use crate::common::waypoints::Waypoints;
use crate::file::format;
use crate::file::json::is_loaded;
use crate::file::value::Value;
use crate::map::colours::Colours;
use crate::map::json::{UNKNOWN, add_brush, add_game_object, add_prop, collapse};
use crate::map::labels;
use crate::map::objects;
use crate::map::read::Layout;
use crate::map::reflex;
use crate::path::read as paths;
use crate::zone::read as zones;
use crate::zone::read::effect;
use geometry::space::Point;

/// What a map is about whose version the game does not load.
const OTHER_VERSION: &str =
    "the game does not load a map of this version, so nothing of it is kept";

/// Reason for zones that take nothing away.
const NO_DAMAGE: &str = "it does nothing, because it has no damage";

/// Reads a map with this scale, by a file of this version of the game. One that cannot be read is empty.
pub(crate) fn read(map: &format::Map, scale: f64, version: &str) -> Layout {
    match map {
        format::Map::Json(text) => read_json(text, scale),
        format::Map::Reflex(text) => reflex::read(text, reflex::unplaced(version, scale), scale),
    }
}

/// Reads a map whose scale is 0. All its objects are in one point then and have no size, but what stops something has the least size of a body
/// (0x1409db4e0, 0x142b6fcc0 and 0x141118900). Only the triangles of cut blocks have no size at all then. Those of old maps are left out, because the game
/// divides by the size of such a block, and its corners are no numbers then.
pub(crate) fn read_collapsed(map: &format::Map, version: &str) -> Layout {
    let mut layout = match map {
        format::Map::Json(text) => match serde_json::from_str::<Value>(text) {
            Ok(mut map) if is_loaded(&map) => {
                collapse(&mut map, KOVAAKS.play.least_scale);
                read_objects(map, 1.0)
            }
            _ => Layout::default(),
        },
        format::Map::Reflex(_) => read(map, 0.0, version),
    };
    for place in &mut layout.places {
        (place.area.position, place.area.size) = (Point::default(), Point::default());
        place.extent = Point::default();
        place
            .route
            .stops
            .iter_mut()
            .for_each(|stop| stop.place = Point::default());
    }
    layout.lowest = layout.lowest.map(|_| 0.0);
    layout
}

/// Reads the objects of a JSON map with this scale.
pub(crate) fn read_json(text: &str, scale: f64) -> Layout {
    let mut layout = Layout::default();
    let Ok(map) = serde_json::from_str::<Value>(text) else {
        layout.add_caveat("the map cannot be read, so nothing of it is kept");
        return layout;
    };
    if !is_loaded(&map) {
        layout.add_caveat(OTHER_VERSION);
        return layout;
    }
    read_objects(map, scale)
}

/// Reads the objects of a map with this scale, as the game takes them.
fn read_objects(mut map: Value, scale: f64) -> Layout {
    objects::settle(&mut map, scale);
    let map = &map;
    let mut layout = Layout {
        colours: Colours::of(map),
        ..Layout::default()
    };
    let waypoints = Waypoints::of(map);
    let origin = zones::origin(map);
    for object in map["objects"].items() {
        let name = object["name"].as_str().unwrap_or("object without a name");
        let result = match object["type"].as_str() {
            Some("brush") => add_brush(object, name, scale, &mut layout),
            Some("gameObject") if waypoints.is_used(object) => Ok(()),
            Some("gameObject") => add_zone_or_other(object, name, &waypoints, origin, &mut layout),
            Some("prop") => add_prop(object, name, scale, &mut layout),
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
        let zone = zones::read(object, origin, effect)?;
        layout.add_object(zone.clone(), zones::scale(object));
        if zones::is_idle(&zone) {
            return Err(NO_DAMAGE);
        }
        layout.zones.push(zone);
        return Ok(());
    }
    let first = layout.places.len();
    add_game_object(object, name, paths::read(object, waypoints), layout)?;
    let places = layout.places[first..].iter_mut();
    places.for_each(|place| place.route = waypoints.route(object));
    Ok(())
}
