//! Changes the objects of a JSON map.

use crate::KOVAAKS;
use crate::file::json::{placement, property, vector};
use crate::file::value::Value;
use crate::map::colours::Colours;

use crate::map::meshes::parts;
use crate::map::pieces::{Shown, span};
use crate::map::props;
use crate::map::write::{new_brush, new_spawn};
use contracts::draft::Mesh;
use geometry::mesh::Placement;
use geometry::solid::Surface;
use geometry::space::{Point, bounds};
use serde::Deserialize;
use serde_json::value::RawValue;
use support::draft::Body;

/// The text between two objects.
pub(crate) const GAP: &str = ",\n        ";

/// The property with the names of the characters that a spawn point takes.
const CHARACTERS: &str = "PermittedCharacterProfiles";

/// The property of a spawn point with the bits of the teams that it is for.
const TEAM_MASK: &str = "TeamMask";

/// The texts that say where an object is.
#[derive(Deserialize)]
struct Texts<'a> {
    /// Its place.
    #[serde(borrow)]
    location: &'a RawValue,
    /// Its turn, with the roll first.
    #[serde(borrow)]
    rotation: &'a RawValue,
    /// How it is stretched.
    #[serde(borrow)]
    scale: &'a RawValue,
}

/// The text of the name of an object.
#[derive(Deserialize)]
struct Named<'a> {
    /// Its name.
    #[serde(borrow)]
    name: &'a RawValue,
}

/// The text of the properties of an object.
#[derive(Deserialize)]
struct Outline<'a> {
    /// Its properties, if it has any.
    #[serde(borrow, default)]
    properties: Option<&'a RawValue>,
}

/// A property as text.
#[derive(Deserialize)]
struct Property<'a> {
    /// Its name.
    name: String,
    /// Its value.
    #[serde(borrow)]
    value: &'a RawValue,
}

/// Returns where the place of a zone is in it, as a share of its size from its middle, for the version of a map.
pub(crate) fn origin(version: &str) -> f64 {
    if version.starts_with("0.") { 0.0 } else { -0.5 }
}

/// Reads an object of a map with this origin and scale.
pub(crate) fn read(object: &Value, origin: f64, scale: f64) -> Option<Shown> {
    let place = placement(object)?;
    let name = object["name"].as_str()?;
    let cube = |low: f64, high: f64| {
        let ends = [low, high].map(|end| Point::new(end, end, end));
        Body::new(place, &ends)
    };
    let (kind, body) = match (object["type"].as_str()?, name) {
        ("brush", _) => ("block", brush(object, place, scale)),
        ("prop", _) => ("block", prop(name, place)),
        (_, "Water") => (
            "block",
            cube(-KOVAAKS.map_json.water, KOVAAKS.map_json.water),
        ),
        (_, "SpawnPoint") => ("spawn", Body::mark(place)),
        (_, "SpawnVolume") => ("spawn", cube(0.0, KOVAAKS.file_json.length)),
        (_, "Hurt" | "Teleporter" | "JumpPad") => {
            let [low, high] = [-0.5, 0.5].map(|end| (end - origin) * KOVAAKS.file_json.length);
            ("zone", cube(low, high))
        }
        _ => ("mark", Body::mark(place)),
    };
    Some(Shown {
        body,
        kind,
        name: title(object, name),
        is_hidden: ["Clip", "WeaponClip"].contains(&name),
    })
}

/// Returns what somebody should read about an object.
fn title(object: &Value, name: &str) -> String {
    let users = property(object, "PermittedCharacterProfiles").as_str();
    let users = users.filter(|users| !users.is_empty());
    match (object["mesh"].as_str(), users) {
        (Some(mesh), _) => format!("{mesh} ({name})"),
        (None, Some(users)) => format!("{name} for {users}"),
        (None, None) => name.to_owned(),
    }
}

/// Describes a prop. One with an unknown shape has no size.
fn prop(name: &str, place: Placement) -> Body {
    match props::parts(name) {
        Some(parts) => Body::of_parts(place, &parts, 1.0),
        None => Body::mark(place),
    }
}

/// Describes a brush in a map with this scale. One with an unknown shape counts as a cube.
fn brush(object: &Value, place: Placement, scale: f64) -> Body {
    let corners = corners(&object["procedural"], scale);
    if !corners.is_empty() {
        return Body::new(place, &corners);
    }
    let mesh = object["mesh"].as_str().unwrap_or_default();
    match parts(mesh).or_else(|| parts("Cube")) {
        Some(parts) => Body::of_parts(place, &parts, KOVAAKS.file_json.length),
        None => Body::mark(place),
    }
}

/// Returns the corners of a mesh in the unit of the map. Those of a cut cube are as long as a cube again.
fn corners(sections: &Value, scale: f64) -> Vec<Point> {
    let vertices = sections.items().iter();
    let vertices = vertices.flat_map(|section| section["vertices"].items());
    let corners: Vec<_> = vertices
        .filter_map(|vertex| vector(&vertex["location"]))
        .collect();
    let (_, high) = bounds(&corners);
    let longest = high.axes().into_iter().fold(0.0, f64::max);
    let is_cube = longest > 0.0 && !has_many(&corners);
    let unit = if is_cube {
        KOVAAKS.file_json.length / longest
    } else {
        scale
    };
    corners.into_iter().map(|corner| corner * unit).collect()
}

/// Tells whether a mesh has more corners than a cut cube may have.
fn has_many(corners: &[Point]) -> bool {
    let mut found: Vec<Point> = Vec::new();
    for corner in corners {
        if !found
            .iter()
            .any(|it| (*it - *corner).length() < KOVAAKS.map_pieces_objects.same)
        {
            found.push(*corner);
        }
        if found.len() > KOVAAKS.map_json.most_corners {
            return true;
        }
    }
    false
}

/// Returns the mesh of an object if it has one of its own, and whether that has more corners than a cut cube may have.
pub(crate) fn mesh(text: &str, colours: &Colours) -> Option<(Mesh, bool)> {
    let object: Value = serde_json::from_str(text).ok()?;
    let sections = object["procedural"].items();
    let count = sections.iter().map(|it| it["vertices"].items().len()).sum();
    let paints = (0..sections.len()).filter_map(|at| colours.find(&object["materialSets"], at));
    let paints = paints.map(|tint| tint.colour.map(|value| format!("{value:02x}")).concat());
    let mesh = Mesh {
        corners: count,
        labels: 0,
        colours: paints.collect(),
        note: None,
    };
    (count > 0).then(|| (mesh, has_many(&corners(&object["procedural"], 1.0))))
}

/// Tells whether an object has a value.
pub(crate) fn says(text: &str, key: &str, value: &str) -> bool {
    serde_json::from_str::<Value>(text).is_ok_and(|object| object[key].as_str() == Some(value))
}

/// Returns the text of an object with another name.
pub(crate) fn rename(text: &str, name: &str) -> Option<String> {
    let old: Named = serde_json::from_str(text).ok()?;
    let old = span(text, old.name.get());
    Some([&text[..old.start], "\"", name, "\"", &text[old.end..]].concat())
}

/// Returns the text of a new object of a kind, with the teams of the player and of the bots.
pub(crate) fn new(kind: &str, [player, bots]: [u32; 2]) -> Option<String> {
    let (mesh, surface) = match kind {
        "cube" => ("Cube", Surface::Wall),
        "ball" => ("Sphere", Surface::Wall),
        "cylinder" => ("Cylinder", Surface::Wall),
        "ramp" => ("Ramp", Surface::Wall),
        "wall" => ("Cube", Surface::CharacterClip),
        "bots" => return Some(new_spawn(bots)),
        "player" => return Some(new_spawn(player)),
        _ => return None,
    };
    new_brush(mesh, surface)
}

/// Tells whether an object is a spawn point of some teams.
pub(crate) fn serves(text: &str, teams: u32) -> bool {
    let Ok(object) = serde_json::from_str::<Value>(text) else {
        return false;
    };
    let mask = property(&object, TEAM_MASK).as_u64();
    object["name"].as_str() == Some("SpawnPoint")
        && mask.is_none_or(|mask| mask & u64::from(teams) != 0)
}

/// Returns the names of the characters that a spawn point or a spawn volume takes, if it is for some teams.
pub(crate) fn guests(text: &str, teams: u32) -> Option<String> {
    let object: Value = serde_json::from_str(text).ok()?;
    let is_spawn = matches!(object["name"].as_str(), Some("SpawnPoint" | "SpawnVolume"));
    let mask = property(&object, TEAM_MASK).as_u64();
    let is_met = mask.is_none_or(|mask| mask & u64::from(teams) != 0);
    let own = property(&object, CHARACTERS).as_str().unwrap_or_default();
    (is_spawn && is_met).then(|| own.trim().to_owned())
}

/// Returns the text of a spawn point without the teams of the bots, if the player uses it too.
pub(crate) fn spare(text: &str, player: u32, bots: u32) -> Option<String> {
    let object: Value = serde_json::from_str(text).ok()?;
    let mask = property(&object, TEAM_MASK).as_u64();
    let mask = mask.map_or(player.into(), |mask| mask & !u64::from(bots));
    (mask & u64::from(player) != 0).then(|| with_property(text, TEAM_MASK, &mask.to_string()))?
}

/// Returns the text of a spawn point for any character of some teams, so that it only takes characters with these names.
/// Returns nothing for other objects.
pub(crate) fn reserve(text: &str, names: &str, teams: u32) -> Option<String> {
    let object: Value = serde_json::from_str(text).ok()?;
    let is_spawn = matches!(object["name"].as_str(), Some("SpawnPoint" | "SpawnVolume"));
    let mask = property(&object, TEAM_MASK).as_u64();
    let is_met = mask.is_none_or(|mask| mask & u64::from(teams) != 0);
    let own = property(&object, CHARACTERS).as_str().unwrap_or_default();
    let names = serde_json::to_string(names).ok()?;
    (is_spawn && is_met && own.trim().is_empty())
        .then(|| with_property(text, CHARACTERS, &names))?
}

/// Gives the text of an object a property with a value that is JSON.
pub(super) fn with_property(text: &str, name: &str, value: &str) -> Option<String> {
    let entry = format!("{{\"name\": \"{name}\", \"value\": {value}}}");
    let outline: Outline = serde_json::from_str(text).ok()?;
    let (place, new) = match outline.properties.map(RawValue::get) {
        None => (text.rfind('}')?, format!(", \"properties\": [{entry}]")),
        Some(list) => {
            let properties: Vec<Property> = serde_json::from_str(list).ok()?;
            let mut own = properties.iter();
            if let Some(old) = own.find(|property| property.name == name) {
                let old = span(text, old.value.get());
                return Some([&text[..old.start], value, &text[old.end..]].concat());
            }
            let gap = if properties.is_empty() { "" } else { ", " };
            (span(text, list).start + 1, entry + gap)
        }
    };
    let mut text = text.to_owned();
    text.insert_str(place, &new);
    Some(text)
}

/// Returns the text of an object that is somewhere else.
pub(crate) fn put(text: &str, body: &Body, place: &Placement) -> Option<String> {
    let texts: Texts = serde_json::from_str(text).ok()?;
    let mut changes = vec![
        (texts.location, place.position.axes()),
        (texts.rotation, place.rotation.degrees()),
    ];
    changes.extend(body.can_size.then(|| (texts.scale, place.scale.axes())));
    let changes = changes.into_iter().map(|(old, [x, y, z])| {
        let new = format!("\"{x:.6}, {y:.6}, {z:.6}\"");
        (span(text, old.get()), new)
    });
    let mut changes: Vec<_> = changes.collect();
    changes.sort_by_key(|(span, _)| span.start);
    let mut text = text.to_owned();
    for (span, new) in changes.into_iter().rev() {
        text.replace_range(span, &new);
    }
    Some(text)
}
