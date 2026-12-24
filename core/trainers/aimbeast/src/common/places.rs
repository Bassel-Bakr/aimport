//! The things in a map file: where each of them is, and the lists of them.

use crate::common::blocks::Block;
use crate::file::format::StructArray;
use crate::file::format::Tag;
use crate::file::format::TagValue;
use crate::file::format::Value;
use crate::file::parts::NamedValue;
use geometry::mesh::Placement;
use geometry::space::Point;
use geometry::space::Rotation;

/// A list of things in a map.
pub(crate) struct List {
    /// Name of its record.
    pub name: &'static str,
    /// Name of the struct of each thing.
    pub struct_name: &'static str,
    /// Identifier of that struct.
    pub guid: u128,
}

/// Returns the value of a tag with a name.
pub(crate) fn find_tag<'a>(tags: &'a [Tag], name: &str) -> Option<&'a TagValue> {
    let mut tags = tags.iter();
    let tag = tags.find(|tag| tag.name.to_string() == name);
    tag.map(|tag| &tag.value)
}

/// Reads a transform. Numbers that are missing or not usable are those of a
/// block that is not moved, turned or stretched.
pub(crate) fn placement(transform: &[Tag]) -> Placement {
    let vector = |name: &str, default: f64| {
        let axes = match find_tag(transform, name) {
            Some(TagValue::Vector(axes)) if axes.iter().all(|axis| axis.is_finite()) => {
                axes.map(f64::from)
            }
            _ => [default; 3],
        };
        Point::from(axes)
    };
    Placement {
        position: vector("Translation", 0.0),
        rotation: match find_tag(transform, "Rotation") {
            Some(TagValue::Quat(parts)) => rotation(parts.map(f64::from)),
            _ => Rotation::default(),
        },
        scale: vector("Scale3D", 1.0),
    }
}

/// Builds a turn from a quaternion of any length.
fn rotation(parts: [f64; 4]) -> Rotation {
    let length = parts.iter().map(|part| part * part).sum::<f64>().sqrt();
    if !(length.is_finite() && length > 1e-6) {
        return Rotation::default();
    }
    let [x, y, z, w] = parts.map(|part| part / length);
    Rotation { x, y, z, w }
}

/// Builds a field of a transform.
pub(crate) fn field(name: &'static str, value: TagValue) -> Tag {
    Tag {
        name: name.into(),
        array_index: 0,
        value,
    }
}

/// Returns three distances as the file has them.
fn vector(point: Point) -> TagValue {
    let largest = f64::from(f32::MAX);
    TagValue::Vector(
        point
            .axes()
            .map(|axis| axis.clamp(-largest, largest) as f32),
    )
}

/// Returns where a block is.
pub(crate) fn transform(block: &Block) -> Vec<Tag> {
    let Rotation { x, y, z, w } = block.rotation;
    let rotation = TagValue::Quat([x, y, z, w].map(|part| part as f32));
    vec![
        field("Rotation", rotation),
        field("Translation", vector(block.position)),
        field("Scale3D", vector(block.scale)),
    ]
}

/// Builds a list of things from their fields.
pub(crate) fn structs(list: &List, elements: Vec<Vec<Tag>>) -> NamedValue {
    let things = StructArray {
        name: list.name.into(),
        array_index: 0,
        struct_name: list.struct_name.into(),
        guid: list.guid.to_be_bytes(),
        elements,
    };
    (list.name, Value::Structs(things))
}
