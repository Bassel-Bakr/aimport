//! The surfaces of a map that can be painted (docs/builder.md).

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};

use crate::file::value::Value;
use crate::map::colours::{Colours, FLAT, GLOW, TINT};
use crate::map::pieces::{Form, Pieces, span};
use crate::map::write::object_text;
use serde_json::json;
use serde_json::value::RawValue;

/// Groups of materials that a brush may name. More of them make the game crash.
const GROUPS: usize = 2;

/// The surfaces of a group, in the order in which they get painted. The floor comes last, because players look for one.
const SURFACES: [&str; 4] = ["ramp", "ceiling", "wall", "ground"];

/// Reason for a colour that has no place.
const FULL: &str = "this map has no surface left for another colour, so choose fewer";

/// A surface of a group of materials.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Paint {
    /// The number of the group.
    pub group: usize,
    /// Its name.
    pub surface: String,
}

/// The groups of materials of a map, each with the text of its surfaces.
type Groups<'a> = Vec<BTreeMap<String, &'a RawValue>>;

impl Pieces<'_> {
    /// Returns how many colours can still get a surface of their own, if the map can have meshes.
    pub(crate) fn free_colours(&self) -> Option<usize> {
        let used = self.used();
        let all = self.paints();
        let free = all.iter().filter(|paint| !used.contains(paint)).count();
        (self.is_open && matches!(self.form, Form::Json { .. })).then_some(free)
    }

    /// Returns a surface for each colour, such as `ff8800`: one that has it already, or a free one, which gets it. The light
    /// changes a colour if that is said beside it.
    pub(crate) fn paint(&mut self, colours: &[(&str, bool)]) -> Result<Vec<Paint>, &'static str> {
        let mut used = self.used();
        let paints = colours.iter().map(|(colour, is_lit)| {
            let paint = self.paint_one(&object_text(&flat(colour, *is_lit)), &used)?;
            used.insert(paint.clone());
            Ok(paint)
        });
        paints.collect()
    }

    /// Returns a surface for a material. Others use some already.
    fn paint_one(&mut self, text: &str, used: &BTreeSet<Paint>) -> Result<Paint, &'static str> {
        if let Some(paint) = self.painted(text) {
            return Ok(paint);
        }
        let mut all = self.paints().into_iter();
        let paint = all.find(|paint| !used.contains(paint)).ok_or(FULL)?;
        self.repaint(&paint, text).ok_or(FULL)?;
        Ok(paint)
    }

    /// Reads which surfaces have a flat colour.
    pub(super) fn colours(&self) -> Colours {
        let sets = &self.start[self.sets.clone()];
        let sets = if sets.is_empty() { "[]" } else { sets };
        let map = format!("{{\"materialSets\":{sets}}}");
        serde_json::from_str(&map).map_or_else(|_| Colours::default(), |map| Colours::of(&map))
    }

    /// Reads the groups of materials.
    fn groups(&self) -> Groups<'_> {
        serde_json::from_str(&self.start[self.sets.clone()]).unwrap_or_default()
    }

    /// Lists all surfaces that a brush may name.
    fn paints(&self) -> Vec<Paint> {
        let groups = self.groups();
        let groups = groups.iter().take(GROUPS).enumerate();
        let paints = groups.flat_map(|(group, surfaces)| {
            let names = SURFACES.iter().filter(|name| surfaces.contains_key(**name));
            names.map(move |name| Paint {
                group,
                surface: (*name).to_owned(),
            })
        });
        paints.collect()
    }

    /// Returns the surfaces that visible brushes use.
    fn used(&self) -> BTreeSet<Paint> {
        let mut used = BTreeSet::new();
        for piece in &self.all {
            let Ok(object) = serde_json::from_str::<Value>(&piece.text) else {
                continue;
            };
            if object["name"]
                .as_str()
                .is_none_or(|name| name.ends_with("Clip"))
            {
                continue;
            }
            used.extend(object["materialSets"].items().iter().filter_map(paint));
        }
        used
    }

    /// Finds a surface that has a material already.
    fn painted(&self, material: &str) -> Option<Paint> {
        let wanted: serde_json::Value = serde_json::from_str(material).ok()?;
        let groups = self.groups();
        let has = |paint: &Paint| {
            let text = groups.get(paint.group)?.get(&paint.surface)?.get();
            let own: serde_json::Value = serde_json::from_str(text).ok()?;
            (own == wanted).then_some(())
        };
        self.paints().into_iter().find(|paint| has(paint).is_some())
    }

    /// Gives a surface another material.
    fn repaint(&mut self, paint: &Paint, material: &str) -> Option<()> {
        let sets = &self.start[self.sets.clone()];
        let groups = self.groups();
        let old = span(sets, groups.get(paint.group)?.get(&paint.surface)?.get());
        let old = self.sets.start + old.start..self.sets.start + old.end;
        let end = self.sets.end - old.len() + material.len();
        self.start.to_mut().replace_range(old, material);
        self.sets.end = end;
        Some(())
    }
}

/// Reads which surface a side of a brush has.
fn paint(side: &Value) -> Option<Paint> {
    Some(Paint {
        group: usize::try_from(side["group"].as_u64()?).ok()?,
        surface: side["surface"].as_str()?.to_owned(),
    })
}

/// Returns the material of a flat colour, which the light can change.
fn flat(colour: &str, is_lit: bool) -> serde_json::Value {
    json!({"material": FLAT, "pack": "Default", "properties": [
        {"name": TINT, "value": format!("{colour}ff")},
        {"name": "Scale", "value": 1.0},
        {"name": "Roughness", "value": 1.0},
        {"name": "Metallic", "value": 0.0},
        {"name": GLOW, "value": if is_lit { 0.0 } else { 1.0 }},
    ]})
}
