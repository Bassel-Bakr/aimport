//! The things in a map file: where each of them is, and the lists of them.

use crate::AIMBEAST;
use crate::common::blocks::Block;
use crate::file::files::Profile;
use crate::file::format::{FString, StructArray, Tag, TagValue, Value};
use crate::file::parts::NamedValue;
use geometry::mesh::Placement;
use geometry::space::{Point, Rotation};

/// Identifier of the engine's own structs.
const ENGINE: [u8; 16] = [0; 16];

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

/// Returns the turn of a transform as the file has it, which is none if it is missing.
pub(crate) fn turn(transform: &[Tag]) -> [f32; 4] {
    match find_tag(transform, "Rotation") {
        Some(TagValue::Quat(parts)) => *parts,
        _ => [0.0, 0.0, 0.0, 1.0],
    }
}

/// Returns the turns of the blocks in a list as the file has them, in the order of `blocks`.
pub(crate) fn turns(profile: &Profile, name: &str) -> impl Iterator<Item = [f32; 4]> {
    let transforms = match profile.value(&format!("{name}Transform")) {
        Some(Value::Structs(transforms)) => transforms.elements.as_slice(),
        _ => &[],
    };
    transforms.iter().map(|transform| turn(transform))
}

/// Builds a turn from a quaternion of any length.
fn rotation(parts: [f64; 4]) -> Rotation {
    let length = parts.iter().map(|part| part * part).sum::<f64>().sqrt();
    if !(length.is_finite() && length > AIMBEAST.common_places.shortest) {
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

/// Returns the path of a block's class.
pub(crate) fn class(kind: &str) -> FString {
    FString::new(&format!("/Game/Aimbeast/Editor/Blocks/{kind}.{kind}_C"))
}

/// Builds the two lists for some blocks: their classes, and where they are.
pub(crate) fn block_records(names: [&'static str; 2], blocks: &[Block]) -> [NamedValue; 2] {
    let transforms = blocks.iter().map(transform);
    let transforms = StructArray {
        name: names[1].into(),
        array_index: 0,
        struct_name: "Transform".into(),
        guid: ENGINE,
        elements: transforms.collect(),
    };
    let classes = blocks.iter().map(|block| class(block.kind));
    [
        (names[0], Value::Strs(classes.collect())),
        (names[1], Value::Structs(transforms)),
    ]
}

/// Returns the name of a kind from the path of its class.
pub(crate) fn kind(class: &FString) -> String {
    let class = class.to_string();
    let name = class.rsplit('/').next().unwrap_or_default();
    name.split('.').next().unwrap_or_default().to_owned()
}

/// Returns the kind of each block in a list, and where it is. Those without a
/// place are left out.
pub(crate) fn blocks<'a>(
    profile: &'a Profile,
    name: &str,
) -> impl Iterator<Item = (String, Placement)> + use<'a> {
    let classes = match profile.value(name) {
        Some(Value::Strs(classes)) => classes.as_slice(),
        _ => &[],
    };
    let transforms = match profile.value(&format!("{name}Transform")) {
        Some(Value::Structs(transforms)) => transforms.elements.as_slice(),
        _ => &[],
    };
    let blocks = classes.iter().zip(transforms);
    blocks.map(|(class, transform)| (kind(class), placement(transform)))
}
