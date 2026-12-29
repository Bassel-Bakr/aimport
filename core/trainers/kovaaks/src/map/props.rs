//! The shapes of the props, built from a few simple parts. Their corners are
//! measured in the game's own files in centimetres, which a prop with the scale 1 has
//! (docs/porting-followup.md, C-060).

#[cfg(test)]
mod tests;

use constants::Numbers;
use geometry::forms::{self, Forms};
use geometry::mesh::Part;

/// The parts of all known props. What another prop stops has a name of its own, with `stops` behind the one of the prop.
static PROPS: Numbers<Forms> = Numbers::new("kovaaks/props");

/// Reads the parts of all props.
pub(crate) fn load() {
    PROPS.load();
}

/// Returns the names of all known props.
pub(crate) fn names() -> impl Iterator<Item = &'static str> {
    PROPS.load().keys().map(String::as_str)
}

/// Returns the parts of a prop in centimetres, or nothing if its shape is not known.
pub(crate) fn parts(name: &str) -> Option<Vec<Part>> {
    PROPS.get(name).map(|it| forms::parts(it))
}

/// Returns the parts of a prop that stop something, if they are not the ones that it shows.
pub(crate) fn stopping_parts(name: &str) -> Option<Vec<Part>> {
    parts(&format!("{name} stops"))
}
