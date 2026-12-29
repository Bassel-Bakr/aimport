//! Things in the lists of a map, such as launch pads, teleporters and containers.

use crate::common::blocks::Kind;
use crate::common::places::{find_tag, placement, turn};
use crate::file::files::Profile;
use crate::file::format::{Tag, TagValue, Value};
use contracts::scenario::map::{Effect, Zone};
use geometry::mesh::Placement;

/// A thing in a list of a map.
pub(crate) struct Thing<'a> {
    /// Its fields.
    pub fields: &'a [Tag],
    /// Where it is.
    pub place: Placement,
    /// How it is turned, as the file says it.
    pub turn: [f32; 4],
}

impl<'a> Thing<'a> {
    /// Reads a list of a map. The first field of each thing says where it is.
    pub fn all(profile: &'a Profile, list: &str, place: &str) -> Vec<Self> {
        let Some(Value::Structs(found)) = profile.value(list) else {
            return Vec::new();
        };
        let things = found.elements.iter().map(|fields| {
            let transform = match find_tag(fields, place) {
                Some(TagValue::Transform(transform)) => transform.as_slice(),
                _ => &[],
            };
            Thing {
                fields,
                place: placement(transform),
                turn: turn(transform),
            }
        });
        things.collect()
    }

    /// Reads a number, which is 0 if it is missing.
    pub fn number(&self, name: &str) -> f64 {
        match find_tag(self.fields, name) {
            Some(TagValue::Float(number)) if number.is_finite() => f64::from(*number),
            _ => 0.0,
        }
    }

    /// Tells whether something is on.
    pub fn is_on(&self, name: &str) -> bool {
        matches!(find_tag(self.fields, name), Some(TagValue::Bool(true)))
    }

    /// Returns the first number of a list, and how many there are.
    pub fn first(&self, name: &str) -> Option<(i32, u32)> {
        let Some(TagValue::Opaque { body, .. }) = find_tag(self.fields, name) else {
            return None;
        };
        let (count, rest) = body.split_first_chunk()?;
        let first = rest.first_chunk()?;
        Some((i32::from_le_bytes(*first), u32::from_le_bytes(*count)))
    }

    /// Returns the numbers of a list, which are 4 bytes long.
    pub fn list(&self, name: &str) -> Vec<[u8; 4]> {
        let Some(TagValue::Opaque { body, .. }) = find_tag(self.fields, name) else {
            return Vec::new();
        };
        let (numbers, _) = body.get(4..).unwrap_or_default().as_chunks();
        numbers.to_vec()
    }

    /// Builds a zone in which the box of a block does something.
    pub fn zone(&self, kind: Kind, effect: Effect) -> Zone {
        let (position, size) = kind.filled(&self.place);
        Zone {
            position,
            rotation: self.place.rotation,
            size,
            effect,
        }
    }

    /// Reads a whole number, which is 0 if it is missing.
    pub fn whole(&self, name: &str) -> i32 {
        match find_tag(self.fields, name) {
            Some(TagValue::Int(number)) => *number,
            _ => 0,
        }
    }

    /// Reads a text, which is empty if it is missing.
    pub fn text(&self, name: &str) -> String {
        match find_tag(self.fields, name) {
            Some(TagValue::Str(text)) => text.to_string(),
            _ => String::new(),
        }
    }

    /// Reads one of the names that the engine has for a choice, without that of the choice itself. It is empty if it is missing.
    pub fn choice(&self, name: &str) -> String {
        let Some(TagValue::Opaque { body, .. }) = find_tag(self.fields, name) else {
            return String::new();
        };
        let text = body.get(4..).unwrap_or_default().split(|byte| *byte == 0);
        let text = String::from_utf8_lossy(text.into_iter().next().unwrap_or_default());
        text.rsplit("::").next().unwrap_or_default().to_owned()
    }

    /// Reads a list of places, sizes or turns.
    pub fn triples(&self, name: &str) -> Vec<[f64; 3]> {
        let Some(TagValue::Structs(list)) = find_tag(self.fields, name) else {
            return Vec::new();
        };
        let triples =
            list.elements
                .iter()
                .map(|element| match element.first().map(|tag| &tag.value) {
                    Some(TagValue::Vector(parts) | TagValue::Rotator(parts)) => {
                        parts.map(f64::from)
                    }
                    _ => [0.0; 3],
                });
        triples.collect()
    }
}
