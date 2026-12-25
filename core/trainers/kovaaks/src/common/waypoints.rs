//! Reads the waypoints of a map, to which zones move characters and along which bots go.

use std::collections::{BTreeMap, BTreeSet};

use crate::file::json::{placement, property};
use crate::file::value::Value;
use geometry::mesh::Placement;
use geometry::space::Point;

/// Reason for what should move characters to a place that the map does not have.
const NO_TARGET: &str = "it does nothing, because the map does not have its target";

/// A way along waypoints.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Path {
    /// Where the waypoints are, in their order.
    pub(crate) points: Vec<Point>,
    /// Whether the bots go back to the first waypoint after the last one, again and again.
    pub(crate) looping: bool,
}

impl Path {
    /// Returns the way along waypoints with these names, which have commas between them, if all of them are there.
    pub(crate) fn along(
        names: &str,
        looping: bool,
        place: impl Fn(&str) -> Option<Point>,
    ) -> Option<Self> {
        let names = names.split(',').map(str::trim);
        let points: Option<Vec<_>> = names.filter(|name| !name.is_empty()).map(place).collect();
        let points = points.filter(|points| !points.is_empty())?;
        Some(Self { points, looping })
    }
}

/// The waypoints of a map.
pub(crate) struct Waypoints<'a> {
    /// Where they are, by their names. Other objects can move characters there.
    pub(crate) places: BTreeMap<&'a str, Placement>,
    /// The names of those that other objects use.
    targets: BTreeSet<&'a str>,
}

impl<'a> Waypoints<'a> {
    /// Reads those of a map. The first waypoint with a name counts.
    pub(crate) fn of(map: &'a Value<'a>) -> Self {
        let mut waypoints = Self {
            places: BTreeMap::new(),
            targets: BTreeSet::new(),
        };
        for object in map["objects"].items() {
            if let Some(target) = property(object, "Target").as_str() {
                waypoints.targets.insert(target);
            }
            if let Some((name, place)) = waypoint(object).zip(placement(object)) {
                waypoints.places.entry(name).or_insert(place);
            }
        }
        waypoints
    }

    /// Returns the target of an object.
    pub(crate) fn target(&self, object: &Value) -> Result<&Placement, &'static str> {
        let name = property(object, "Target").as_str().unwrap_or_default();
        self.places.get(name).ok_or(NO_TARGET)
    }

    /// Tells whether an object is a waypoint to which others move characters.
    pub(crate) fn is_used(&self, object: &Value) -> bool {
        waypoint(object).is_some_and(|name| self.targets.contains(name))
    }
}

/// Returns the name of a waypoint.
fn waypoint<'a>(object: &'a Value<'a>) -> Option<&'a str> {
    let is_waypoint = object["name"].as_str() == Some("Waypoint");
    is_waypoint
        .then(|| property(object, "Name").as_str())
        .flatten()
}
