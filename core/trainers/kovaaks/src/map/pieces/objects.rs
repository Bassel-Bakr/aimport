//! Changes the objects of a JSON map.

use crate::map::pieces::Shown;
use crate::map::pieces::span;
use crate::file::json::MOST_CORNERS;
use crate::file::json::VOLUME;
use crate::file::json::WATER;
use crate::file::json::placement;
use crate::file::json::property;
use crate::file::json::vector;
use crate::map::meshes::LENGTH;
use crate::map::meshes::parts;
use crate::map::props;
use crate::file::value::Value;
use crate::map::write::new_brush;
use crate::map::write::new_spawn;
use geometry::mesh::Placement;
use geometry::solid::Surface;
use geometry::space::Point;
use geometry::space::bounds;
use serde::Deserialize;
use serde_json::value::RawValue;
use support::draft::Body;

/// The text between two objects.
pub(crate) const GAP: &str = ",\n        ";

/// Longest distance between two corners of a mesh that count as one.
const SAME: f64 = 0.01;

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
        (_, "Water") => ("block", cube(-WATER, WATER)),
        (_, "SpawnPoint") => ("spawn", Body::mark(place)),
        (_, "SpawnVolume") => ("spawn", cube(-VOLUME / 2.0, VOLUME / 2.0)),
        (_, "Hurt" | "Teleporter" | "JumpPad") => {
            let [low, high] = [-0.5, 0.5].map(|end| (end - origin) * LENGTH);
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
        Some(parts) => Body::of_parts(place, &parts, LENGTH),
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
    let unit = if is_cube { LENGTH / longest } else { scale };
    corners.into_iter().map(|corner| corner * unit).collect()
}

/// Tells whether a mesh has more corners than a cut cube may have.
fn has_many(corners: &[Point]) -> bool {
    let mut found: Vec<Point> = Vec::new();
    for corner in corners {
        if !found.iter().any(|it| (*it - *corner).length() < SAME) {
            found.push(*corner);
        }
        if found.len() > MOST_CORNERS {
            return true;
        }
    }
    false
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
