//! Pictures that are made of text labels, which are one item together (docs/builder.md).

#[cfg(test)]
mod tests;

use crate::file::objects::game_object;
use crate::file::value::Value;
use crate::map::labels::{LABEL, Label, dimmed, parse, read as read_label};
use crate::map::pieces::objects::{self, GAP, with_property};
use crate::map::pieces::{Form, Piece, Pieces, Shown, span};
use crate::map::write::object_text;
use contracts::draft::{Mesh, Writing};
use geometry::mesh::Placement;
use geometry::space::{Point, Rotation};
use serde::Deserialize;
use serde_json::value::RawValue;
use serde_json::{Deserializer, json};
use support::draft::Body;

/// Reason for labels in a map that cannot have any.
const NO_LABELS: &str = "this map is in the old format of Reflex, which has no text labels";

/// Reason for labels without a text, a size or a place.
const EMPTY: &str = "these labels have no text or no place";

/// The property with the size of the letters.
const SIZE: &str = "FontSize";

/// The text of the number of a group.
#[derive(Deserialize)]
struct Grouped<'a> {
    /// The number.
    #[serde(borrow)]
    group: &'a RawValue,
}

/// Returns the number of the group of the first object in a text.
fn group(text: &str) -> Option<u64> {
    let mut objects = Deserializer::from_str(text).into_iter::<Value>();
    objects.next()?.ok()?["group"].as_u64()
}

/// Returns the number of the group of a text if labels are in it.
fn group_of_labels(text: &str) -> Option<u64> {
    let is_label = |text: &str| objects::says(text, "name", LABEL);
    let first = text.contains(LABEL).then(|| split(text))??;
    first.first().filter(|text| is_label(text))?;
    group(text)
}

/// Returns the texts of the objects in a text.
fn split(text: &str) -> Option<Vec<String>> {
    let list = format!("[{text}]");
    let objects: Vec<&RawValue> = serde_json::from_str(&list).ok()?;
    Some(objects.iter().map(|it| it.get().to_owned()).collect())
}

/// Reads the labels of a group.
fn labels(text: &str) -> Option<Vec<Label>> {
    group_of_labels(text)?;
    let labels = split(text)?;
    let labels = labels
        .iter()
        .map(|text| read_label(&serde_json::from_str(text).ok()?));
    labels.collect()
}

/// Joins labels that follow each other and have the same group.
pub(super) fn joined(all: impl Iterator<Item = Piece>) -> Vec<Piece> {
    let mut joined: Vec<Piece> = Vec::new();
    let mut last = None;
    for piece in all {
        let group = group_of_labels(&piece.text);
        match joined.last_mut() {
            Some(before) if group.is_some() && group == last => {
                before.text.push_str(&piece.gap);
                before.text.push_str(&piece.text);
            }
            _ => joined.push(piece),
        }
        last = group;
    }
    joined
}

/// Reads the labels of a group as one item.
pub(super) fn read(text: &str) -> Option<Shown> {
    let labels = labels(text)?;
    let place = Placement {
        scale: Point::new(1.0, 1.0, 1.0),
        ..labels.first()?.place
    };
    let corners = labels.iter().flat_map(|label| label.corners(&place));
    Some(Shown {
        body: Body::new(place, &corners.collect::<Vec<_>>()),
        kind: "block",
        name: "Text labels".to_owned(),
        is_hidden: false,
    })
}

/// Describes the labels of a group for the list of shapes. They need no surface of the map.
pub(super) fn mesh(text: &str) -> Option<Mesh> {
    Some(Mesh {
        corners: 0,
        labels: labels(text)?.len(),
        colours: Vec::new(),
        note: None,
    })
}

/// Returns the text of the labels of a group that are somewhere else. All of them go together, and their letters grow.
pub(super) fn put(text: &str, body: &Body, place: &Placement) -> Option<String> {
    let labels = labels(text)?;
    let Placement {
        position,
        rotation,
        scale,
    } = *place;
    let texts = split(text)?.into_iter().zip(&labels);
    let texts = texts.map(|(text, label)| {
        let way = label.seen_from(&body.place).scaled(scale);
        let own = label.place.scale;
        let place = Placement {
            position: position + rotation.apply(way),
            rotation,
            scale: Point::new(own.x, own.y, own.z * scale.z / scale.y),
        };
        let size = format!("{:.6}", label.size() * scale.y);
        with_property(&objects::put(&text, body, &place)?, SIZE, &size)
    });
    Some(texts.collect::<Option<Vec<_>>>()?.join(GAP))
}

/// Returns the text of the labels of a group with another number.
fn regrouped(text: &str, number: u64) -> Option<String> {
    group_of_labels(text)?;
    let texts = split(text)?.into_iter().map(|text| {
        let old: Grouped = serde_json::from_str(&text).ok()?;
        let old = span(&text, old.group.get());
        Some([&text[..old.start], &number.to_string(), &text[old.end..]].concat())
    });
    Some(texts.collect::<Option<Vec<_>>>()?.join(GAP))
}

impl Pieces<'_> {
    /// Returns a number that no group of the map has.
    fn free_group(&self) -> u64 {
        let groups = self.all.iter().filter_map(|piece| group(&piece.text));
        groups.max().map_or(0, |last| last + 1)
    }

    /// Returns the text of a copy, whose labels are in a group of their own.
    pub(super) fn apart(&self, text: String) -> String {
        regrouped(&text, self.free_group()).unwrap_or(text)
    }

    /// Puts labels that belong together behind all other objects. They keep the settings that they were made with.
    pub(crate) fn write(&mut self, writing: &Writing, note: Option<&str>) -> Result<(), String> {
        if !self.is_open || matches!(self.form, Form::Reflex) {
            return Err(NO_LABELS.to_owned());
        }
        let group = self.free_group();
        let texts = writing.labels.iter().map(|label| {
            let numbers = [writing.size, writing.tall].into_iter();
            let mut numbers = numbers.chain(label.middle).chain(writing.turn);
            let is_usable = numbers.all(f64::is_finite) && writing.size > 0.0 && writing.tall > 0.0;
            let [red, green, blue] = parse(&label.colour)?.map(dimmed);
            let [roll, pitch, yaw] = writing.turn;
            let mut object = game_object(
                LABEL,
                Point::from(label.middle) * (1.0 / self.scale),
                Rotation::from_degrees(roll, pitch, yaw),
                Point::new(1.0, 1.0, writing.tall),
                &json!([
                    {"name": "Text", "value": label.text},
                    {"name": "TextColor", "value": format!("{red:02x}{green:02x}{blue:02x}ff")},
                    {"name": SIZE, "value": writing.size / self.scale},
                ]),
            );
            object["group"] = json!(group);
            (is_usable && !label.text.trim().is_empty()).then(|| object_text(&object))
        });
        let texts = texts.collect::<Option<Vec<_>>>();
        let texts = texts.filter(|texts| !texts.is_empty()).ok_or(EMPTY)?;
        let index = self.push(texts.join(GAP));
        self.all[index].note = note.map(str::to_owned);
        Ok(())
    }
}
