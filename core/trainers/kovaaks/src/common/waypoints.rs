//! Reads the waypoints of a map, to which zones move characters and along which bots go.

use crate::file::json::{any_placement, property};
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

/// A waypoint where a bot may wait.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Stop {
    /// Where it is.
    pub(crate) place: Point,
    /// The least and the most time that a bot waits there.
    pub(crate) wait: [f64; 2],
}

/// The way along waypoints as the game follows it.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Route {
    /// Its waypoints in their order.
    pub(crate) stops: Vec<Stop>,
    /// Whether it leads back to the first one after the last one.
    pub(crate) loops: bool,
    /// Whether any names were written for it.
    pub(crate) is_named: bool,
}

impl Route {
    /// Returns the way along waypoints with these names, which have commas between them. It takes the first waypoint that has a name,
    /// with no regard to case, and leaves out names that none has and those without a letter (0x1410367b0 and 0x14149c9c0).
    pub(crate) fn along<N: AsRef<str>>(names: &str, loops: bool, all: &[(N, Stop)]) -> Self {
        let stops = names
            .split(',')
            .filter(|name| !name.is_empty())
            .filter_map(|name| {
                let mut all = all.iter();
                all.find(|(own, _)| own.as_ref().eq_ignore_ascii_case(name))
                    .map(|(_, stop)| *stop)
            });
        Self {
            stops: stops.collect(),
            loops,
            is_named: !names.is_empty(),
        }
    }
}

/// The waypoints of a map.
pub(crate) struct Waypoints<'a> {
    /// Where they are, with their names and in the order of the map. Other objects can move characters there.
    places: Vec<(&'a str, Placement)>,
    /// The names of those that other objects use.
    targets: Vec<&'a str>,
    /// All of them with their names, in the order of the map.
    stops: Vec<(&'a str, Stop)>,
}

impl<'a> Waypoints<'a> {
    /// Reads those of a map.
    pub(crate) fn of(map: &'a Value<'a>) -> Self {
        let mut waypoints = Self {
            places: Vec::new(),
            targets: Vec::new(),
            stops: Vec::new(),
        };
        for object in map["objects"].items() {
            if let Some(target) = property(object, "Target").as_str() {
                waypoints.targets.push(target);
            }
            if let Some((name, place)) = waypoint(object).zip(any_placement(object)) {
                waypoints.places.push((name, place));
                let wait = ["BotPauseTimeMin", "BotPauseTimeMax"]
                    .map(|key| property(object, key).as_f64().unwrap_or_default());
                let place = place.position;
                waypoints.stops.push((name, Stop { place, wait }));
            }
        }
        waypoints
    }

    /// Returns where the first waypoint with a name is, with no regard to case.
    pub(crate) fn place(&self, name: &str) -> Option<&Placement> {
        let mut places = self.places.iter();
        let found = places.find(|(own, _)| own.eq_ignore_ascii_case(name));
        found.map(|(_, place)| place)
    }

    /// Returns the target of an object. One without a name is the first waypoint that has none either. The game looks for it when all objects
    /// are there, so their order has no effect (0x141115c10, 0x14111d550 and 0x1409d2670, docs/porting-followup.md, C-041).
    pub(crate) fn target(&self, object: &Value) -> Result<&Placement, &'static str> {
        let name = property(object, "Target").as_str().unwrap_or_default();
        self.place(name).ok_or(NO_TARGET)
    }

    /// Returns the way that starts at an object, as the game follows it.
    pub(crate) fn route(&self, object: &Value) -> Route {
        let names = property(object, "Path").as_str().unwrap_or_default();
        let loops = property(object, "LoopingPath")
            .as_bool()
            .unwrap_or_default();
        Route::along(names, loops, &self.stops)
    }

    /// Tells whether an object is a waypoint to which others move characters.
    pub(crate) fn is_used(&self, object: &Value) -> bool {
        waypoint(object).is_some_and(|name| {
            let mut targets = self.targets.iter();
            targets.any(|target| target.eq_ignore_ascii_case(name))
        })
    }
}

/// Returns the name of a waypoint.
fn waypoint<'a>(object: &'a Value<'a>) -> Option<&'a str> {
    let is_waypoint = object["name"].as_str() == Some("Waypoint");
    is_waypoint
        .then(|| property(object, "Name").as_str())
        .flatten()
}
