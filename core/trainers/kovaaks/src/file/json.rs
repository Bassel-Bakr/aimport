//! Finds what the objects of a JSON map say (docs/kovaaks-sce-format.md, section 5).

use crate::file::value::Value;
use geometry::mesh::Placement;
use geometry::space::{Point, Rotation};
use support::settings::parse_signed;

/// Length in centimetres of most meshes, which the parts are measured in.
pub(crate) const LENGTH: f64 = 100.0;

/// Reason for objects without a place or size.
pub(crate) const UNUSABLE: &str = "it has no usable position, rotation or size";

/// Returns the value of a property, or null if there is none.
pub(crate) fn property<'a>(object: &'a Value, name: &str) -> &'a Value<'a> {
    let mut properties = object["properties"].items().iter();
    let property = properties.find(|property| property["name"].as_str() == Some(name));
    property.map_or(&Value::Null, |property| &property["value"])
}

/// Reads three numbers such as `1.0, 2.0, 3.0`.
pub(crate) fn vector(text: &Value) -> Option<Point> {
    let mut numbers = text.as_str()?.split(',').map(parse_signed);
    let mut next = || numbers.next().flatten();
    Some(Point::new(next()?, next()?, next()?))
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
