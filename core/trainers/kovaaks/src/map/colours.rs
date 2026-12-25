//! Reads which surfaces of a map have the same colour everywhere (docs/builder.md).

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use crate::file::json::property;
use crate::file::value::Value;

/// The material of a flat colour.
pub(crate) const FLAT: &str = "MI_WA_PureColor";

/// The property of a material that has its colour.
pub(crate) const TINT: &str = "Tint";

/// The property of a material that says how little the light changes it, from 0 to 1.
pub(crate) const GLOW: &str = "FullBright";

/// A colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Tint {
    /// Its red, green and blue.
    pub colour: [u8; 3],
    /// Whether the light makes it darker and brighter.
    pub is_lit: bool,
}

/// The surfaces with a flat colour, by the number of their group and their name.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Colours(BTreeMap<(u64, String), Tint>);

impl Colours {
    /// Reads the surfaces of a map.
    pub(crate) fn of(map: &Value) -> Self {
        let groups = (0..).zip(map["materialSets"].items());
        let surfaces = groups.flat_map(|(group, surfaces)| {
            let surfaces = surfaces.entries().iter();
            surfaces.filter_map(move |(name, material)| {
                Some(((group, name.to_string()), flat(material)?))
            })
        });
        Self(surfaces.collect())
    }

    /// Returns the colour of a section of a mesh, which has a surface for each section.
    pub(crate) fn find(&self, surfaces: &Value, section: usize) -> Option<Tint> {
        let surface = surfaces.items().get(section)?;
        let name = surface["surface"].as_str()?.to_owned();
        self.0.get(&(surface["group"].as_u64()?, name)).copied()
    }
}

/// Returns the colour of a material if it is flat.
fn flat(material: &Value) -> Option<Tint> {
    if material["material"].as_str() != Some(FLAT) {
        return None;
    }
    let tint = property(material, TINT).as_str()?;
    let part = |start: usize| u8::from_str_radix(tint.get(start..start + 2)?, 16).ok();
    Some(Tint {
        colour: [part(0)?, part(2)?, part(4)?],
        is_lit: property(material, GLOW).as_f64() == Some(0.0),
    })
}
