//! Finds what the objects of a JSON map say (docs/kovaaks-sce-format.md, section 5).

use crate::KOVAAKS;
use crate::file::value::Value;
use geometry::mesh::Placement;
use geometry::space::{Point, Rotation};
use support::settings::parse_signed;

/// Reason for objects without a place or size.
pub(crate) const UNUSABLE: &str = "it has no usable position, rotation or size";

/// Returns the version of a map, if it has one. Each part that is no number is 0, and so are those behind it (0x1409b7d20).
fn version(map: &Value) -> Option<[u8; 3]> {
    let mut rest = map["version"].as_str()?;
    let mut version = [0; 3];
    for part in &mut version {
        rest = rest.trim_start();
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        let Ok(number) = rest[..digits].parse::<u64>() else {
            break;
        };
        *part = number as u8;
        let Some(next) = rest[digits..].strip_prefix('.') else {
            break;
        };
        rest = next;
    }
    Some(version)
}

/// Tells whether the game loads a map. It leaves out all of one without a version that it knows (0x1411141c0).
pub(crate) fn is_loaded(map: &Value) -> bool {
    let [first, last] = KOVAAKS.file_json.versions;
    version(map).is_some_and(|version| (first..=last).contains(&version))
}

/// Tells whether the place of a zone is its middle and not a corner of it, as in older maps (0x141111fe0).
pub(crate) fn has_places_inside(map: &Value) -> bool {
    version(map).is_some_and(|version| version < KOVAAKS.file_json.corner_version)
}

/// Returns the value of a property, or null if there is none.
pub(crate) fn property<'a>(object: &'a Value, name: &str) -> &'a Value<'a> {
    let mut properties = object["properties"].items().iter();
    let property = properties.find(|property| property["name"].as_str() == Some(name));
    property.map_or(&Value::Null, |property| &property["value"])
}

/// Reads three numbers such as `1.0, 2.0, 3.0`. A comma behind the last one adds nothing, but another number makes the text unusable
/// (0x1409e2710 and 0x1409e2c90).
pub(crate) fn vector(text: &Value) -> Option<Point> {
    let text = text.as_str()?;
    let text = text.strip_suffix(',').unwrap_or(text);
    let mut parts = text.split(',');
    let mut next = || parts.next().and_then(parse_signed);
    let point = Point::new(next()?, next()?, next()?);
    parts.next().is_none().then_some(point)
}

/// Reads where an object is that must not be mirrored.
pub(crate) fn placement(object: &Value) -> Option<Placement> {
    let is_usable = |place: &Placement| place.scale.axes().iter().all(|length| *length >= 0.0);
    any_placement(object).filter(is_usable)
}

/// Reads where an object is, whatever its scale. Its rotation has the roll first.
pub(crate) fn any_placement(object: &Value) -> Option<Placement> {
    let angles = vector(&object["rotation"])?;
    Some(Placement {
        position: vector(&object["location"])?,
        rotation: Rotation::from_degrees(angles.x, angles.y, angles.z),
        scale: vector(&object["scale"])?,
    })
}
