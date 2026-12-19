//! Reads the JSON maps of KovaaKs (docs/kovaaks-sce-format.md, section 5).

use serde_json::Value;

use super::meshes::{LENGTH, is_simplified, parts};
use super::{Layout, Place, Teams};
use crate::model::map::{Area, Surface};
use crate::model::mesh::{Part, Placement};
use crate::model::space::{Point, Rotation, bounds};
use crate::settings::parse_signed;

/// Most corners of a convex body. Finding its sides takes too long if it has
/// more, and real ones have at most eight.
pub(super) const MOST_CORNERS: usize = 32;

/// Reason for objects without a place or size.
const UNUSABLE: &str = "it has no usable position, rotation or size";

/// Reason for objects whose shape or effect is not known.
pub(super) const UNKNOWN: &str = "aimport does not know what this object looks like or does";

/// Reason for objects that only look good.
pub(super) const DECORATION: &str = "it is only for decoration";

/// Reason for what moves characters.
pub(super) const TRANSPORT: &str = "teleporters and jump pads are not converted yet";

/// Length in centimetres of a spawn volume in each direction.
pub(in crate::games::kovaaks) const VOLUME: f64 = 200.0;

/// Reads the objects of a map.
pub(super) fn read(text: &str) -> Layout {
    let mut layout = Layout::default();
    let Ok(map) = serde_json::from_str::<Value>(text) else {
        layout.add_caveat("the map cannot be read, so nothing of it is kept");
        return layout;
    };
    for object in items(&map["objects"]) {
        let name = object["name"].as_str().unwrap_or("object without a name");
        let result = match object["type"].as_str() {
            Some("brush") => add_brush(object, name, &mut layout),
            Some("gameObject") => add_game_object(object, name, &mut layout),
            Some("prop") if stops_something(object) => Err(UNKNOWN),
            Some("prop") => Err(DECORATION),
            _ => Err(UNKNOWN),
        };
        if let Err(reason) = result {
            let mesh = object["mesh"].as_str();
            let mesh = mesh.map(|mesh| format!("{name} {mesh}"));
            layout.leave_out(mesh.as_deref().unwrap_or(name), reason);
        }
    }
    layout
}

/// Returns the items of a list, or none if it is something else.
fn items(list: &Value) -> impl Iterator<Item = &Value> {
    list.as_array().into_iter().flatten()
}

/// Tells whether an object for decoration stops something.
fn stops_something(object: &Value) -> bool {
    let key = "EnableCollision";
    object[key] == true || *property(object, key) == true
}

/// Returns the value of a property, or null if there is none.
fn property<'a>(object: &'a Value, name: &str) -> &'a Value {
    let property = items(&object["properties"]).find(|property| property["name"] == name);
    property.map_or(&Value::Null, |property| &property["value"])
}

/// Reads three numbers such as `1.0, 2.0, 3.0`.
fn vector(text: &Value) -> Option<Point> {
    let mut numbers = text.as_str()?.split(',').map(parse_signed);
    let mut next = || numbers.next().flatten();
    Some(Point::new(next()?, next()?, next()?))
}

/// Reads where an object is. Its rotation has the roll first.
fn placement(object: &Value) -> Option<Placement> {
    let angles = vector(&object["rotation"])?;
    let scale = vector(&object["scale"])?;
    let is_usable = scale.axes().iter().all(|length| *length >= 0.0);
    is_usable.then_some(Placement {
        position: vector(&object["location"])?,
        rotation: Rotation::from_degrees(angles.x, angles.y, angles.z),
        scale,
    })
}

/// Adds a brush. Its name says what it stops.
fn add_brush(object: &Value, name: &str, layout: &mut Layout) -> Result<(), &'static str> {
    let surface = match name {
        "Default" => Surface::Wall,
        "FullClip" => Surface::Glass,
        "Clip" => Surface::CharacterClip,
        "WeaponClip" => Surface::ShotClip,
        "DefaultNoCollision" => Surface::Scenery,
        _ => return Err(UNKNOWN),
    };
    let mut placement = placement(object).ok_or(UNUSABLE)?;
    placement.scale = placement.scale * LENGTH;
    let mesh = object["mesh"].as_str().unwrap_or_default();
    let parts = match &object["procedural"] {
        Value::Null => parts(mesh).ok_or(UNKNOWN)?,
        sections => vec![cut_cube(sections)?],
    };
    if is_simplified(mesh) {
        layout.add_caveat("some round shapes are built from simpler ones that differ a little");
    }
    let solids = parts.iter().map(|part| part.place(&placement, surface));
    layout.solids.extend(solids);
    Ok(())
}

/// Reads a cube of which corners are cut off. Its corners are divided by the
/// scale of the map, so the longest side must become 1 again.
fn cut_cube(sections: &Value) -> Result<Part, &'static str> {
    let vertices = items(sections).flat_map(|section| items(&section["vertices"]));
    let mut corners: Vec<Point> = Vec::new();
    for vertex in vertices {
        let corner = vector(&vertex["location"]).ok_or(UNUSABLE)?;
        let is_near = |other: &Point| (*other - corner).length() < 0.01;
        if !corners.iter().any(is_near) {
            corners.push(corner);
        }
        if corners.len() > MOST_CORNERS {
            return Err("its shape has too many corners");
        }
    }
    let (_, high) = bounds(&corners);
    let longest = high.axes().into_iter().fold(0.0, f64::max);
    if longest <= 0.0 {
        return Err(UNUSABLE);
    }
    let corners = corners.iter().map(|corner| *corner * (1.0 / longest));
    Ok(Part::convex(&corners.collect::<Vec<_>>()))
}

/// Adds an object that does something. Only spawn points are converted.
fn add_game_object(object: &Value, name: &str, layout: &mut Layout) -> Result<(), &'static str> {
    let (size, is_turned) = match name {
        "SpawnPoint" => (0.0, false),
        "SpawnVolume" => (VOLUME, true),
        "Waypoint" => return Err("bots do not follow paths yet"),
        "Hurt" => return Err("zones that hurt or kill are not converted yet"),
        "Teleporter" | "JumpPad" => return Err(TRANSPORT),
        _ => return Err(UNKNOWN),
    };
    let placement = placement(object).ok_or(UNUSABLE)?;
    let teams = property(object, "TeamMask").as_u64().unwrap_or_default();
    let names = property(object, "PermittedCharacterProfiles").as_str();
    let weight = property(object, "Weight").as_f64();
    if weight.is_some_and(|weight| weight != 1.0) {
        layout.add_caveat("every spawn point is equally likely");
    }
    layout.places.push(Place {
        area: Area {
            position: placement.position,
            rotation: placement.rotation,
            turn: if is_turned {
                placement.rotation
            } else {
                Rotation::default()
            },
            size: placement.scale * size,
            ..Area::default()
        },
        teams: Teams(u32::try_from(teams).unwrap_or_default()),
        characters: names.unwrap_or_default().to_owned(),
    });
    Ok(())
}

/// Tests for JSON maps.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::kovaaks::recorded::{Table, compare_equal};
    use crate::model::map::{Map, Shape};

    /// Reads a map with one object, which has these fields.
    fn read_object(fields: &str) -> Layout {
        read(&format!(r#"{{"objects":[{{{fields}}}]}}"#))
    }

    /// Returns the fields of a brush with some more ones.
    fn brush(name: &str, location: &str, scale: &str, more: &str) -> String {
        format!(
            r#""type":"brush","name":"{name}","mesh":"Cube","location":"{location}",
            "rotation":"0.0, 0.0, 0.0","scale":"{scale}"{more}"#
        )
    }

    /// Reads a spawn point with a list of names, which has quotes around it.
    fn spawn_point(names: &str) -> Place {
        let mut layout = read_object(&format!(
            r#""type":"gameObject","name":"SpawnPoint","location":"0.0, 0.0, 0.0",
            "rotation":"0.0, 0.0, 0.0","scale":"1.0, 1.0, 1.0","properties":[
            {{"name":"PermittedCharacterProfiles","value":{names}}}]"#
        ));
        layout.places.remove(0)
    }

    /// A list of names at a spawn point decides who may appear there.
    #[test]
    fn spawn_points_are_for_some_characters() {
        Table::read("spawn_point_names").check(&[], 0, |row| {
            let place = spawn_point(row.text("PermittedCharacterProfiles"));
            let is_for = place.is_for(&row.quoted("Name"));
            compare_equal(is_for, row.text("may spawn there") == "yes")
        });
    }

    /// Nothing of the names at a spawn point is trimmed.
    #[test]
    fn names_at_spawn_points_are_kept() {
        Table::read("spawn_point_text").check(&[], 0, |row| {
            let place = spawn_point(row.text("value"));
            compare_equal(place.characters, row.quoted("text in the point"))
        });
    }

    /// The name of a brush says what it stops, and its place is that of a corner.
    #[test]
    fn brushes_are_read() {
        for (name, surface) in [
            ("Default", Surface::Wall),
            ("FullClip", Surface::Glass),
            ("Clip", Surface::CharacterClip),
            ("WeaponClip", Surface::ShotClip),
            ("DefaultNoCollision", Surface::Scenery),
        ] {
            let layout = read_object(&brush(name, "10.0, 20.0, 30.0", "1.0, 2.0, 4.0", ""));
            assert_eq!(layout.solids.len(), 1, "{:?}", layout.left_out);
            let solid = &layout.solids[0];
            assert_eq!(solid.surface, surface);
            assert_eq!(solid.shape, Shape::Box);
            assert_eq!(solid.position, Point::new(60.0, 120.0, 230.0));
            assert_eq!(solid.size, Point::new(100.0, 200.0, 400.0));
        }
    }

    /// The corners of a cut cube are made as long as a cube again.
    #[test]
    fn cut_cubes_are_read() {
        let outline = ["0.0, 0.0", "25.0, 0.0", "0.0, 25.0"];
        let corners = outline.map(|corner| [0, 25].map(|z| format!("{corner}, {z}.0")));
        let vertices = corners.as_flattened().iter();
        let vertices: Vec<_> = vertices
            .map(|corner| format!(r#"{{"location":"{corner}"}}"#))
            .collect();
        let more = format!(r#","procedural":[{{"vertices":[{}]}}]"#, vertices.join(","));
        let layout = read_object(&brush("Default", "0.0, 0.0, 0.0", "3.0, 1.0, 2.0", &more));
        let map = Map {
            solids: layout.solids,
            ..Map::default()
        };
        let obstacles = map.obstacles();
        let top = |x, y| {
            obstacles
                .column(x, y)
                .first()
                .map(|found| found.max.round())
        };
        assert_eq!(top(190.0, 30.0), Some(200.0));
        assert_eq!(top(220.0, 30.0), None);
        assert_eq!(top(30.0, 190.0), None);
    }

    /// What is not converted is counted with its reason, and nothing in a file
    /// makes the reader fail.
    #[test]
    fn odd_objects_are_left_out() {
        let one = "1.0, 1.0, 1.0";
        for (fields, reason) in [
            (r#""type":"gameObject","name":"Waypoint""#, "paths"),
            (r#""type":"gameObject","name":"Hurt""#, "zones"),
            (r#""type":"gameObject","name":"SpawnPoint""#, "usable"),
            (r#""type":"gameObject","name":"Eye""#, "does not know"),
            (r#""type":"prop","name":"Tree""#, "decoration"),
            (
                r#""type":"prop","name":"Tree","EnableCollision":true"#,
                "does not know",
            ),
            (r#""type":"brush","name":"Water""#, "does not know"),
            (r#""type":"brush","name":"Default","mesh":"Cube""#, "usable"),
            (&brush("Default", "1.0, nan, 1.0", one, ""), "usable"),
            (&brush("Default", one, "1.0, 1.0, -1.0", ""), "usable"),
            (&brush("Default", one, one, r#","procedural":[]"#), "usable"),
            (r#""type":7"#, "does not know"),
        ] {
            let layout = read_object(fields);
            assert_eq!(layout.solids, [], "{fields}");
            assert_eq!(layout.places, [], "{fields}");
            let left_out: Vec<_> = layout.left_out.iter().collect();
            assert_eq!(left_out.len(), 1, "{fields}");
            assert!(left_out[0].0.1.contains(reason), "{fields}: {left_out:?}");
        }
        assert_eq!(read("{}"), Layout::default());
        assert_eq!(read(r#"{"objects":7}"#), Layout::default());
        let nested = format!("{}{}", "[".repeat(10_000), "]".repeat(10_000));
        assert_eq!(read(&nested).caveats.len(), 1);
    }
}
