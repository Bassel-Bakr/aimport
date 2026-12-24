//! What somebody can change about a copy of a scenario (docs/builder.md).
//!
//! Lengths are in centimetres as a scene has them, x leads ahead, y to the right and z up.

use serde::{Deserialize, Serialize};

use crate::contracts::NewScenario;
use crate::model::mesh::{Part, Placement};
use crate::model::space::{Point, Rotation, bounds};

/// Longest text of a setting.
const LONGEST: usize = 20_000;

/// Smallest length that somebody can give an item.
const SMALLEST: f64 = 0.1;

/// Farthest place of an item from the middle of the map.
const FARTHEST: f64 = 1e7;

/// Half the length of the box that stands for something without a size.
const MARK: f64 = 30.0;

/// Gap between something and its copy.
const GAP: f64 = 20.0;

/// How long something new is in each direction.
const NEW: f64 = 100.0;

/// What somebody wants of a copy.
#[derive(Debug, Clone, Copy)]
pub struct Order<'a> {
    /// The name of the copy.
    pub name: &'a str,
    /// The changes in their order.
    pub changes: &'a [Change],
}

/// A changed copy of a scenario.
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    /// What somebody can change about it.
    pub sheet: Sheet,
    /// Its files.
    pub files: NewScenario,
}

/// Everything that somebody can change about a scenario.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Sheet {
    /// Its settings.
    pub groups: Vec<Group>,
    /// What is in its map.
    pub items: Vec<Item>,
    /// What can be added to its map.
    pub kinds: Vec<Kind>,
}

/// Something that can be added to a map.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Kind {
    /// Names it in a change.
    pub id: &'static str,
    /// What it is.
    pub name: &'static str,
}

/// Settings that belong together.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Group {
    /// Names it in a change.
    pub id: String,
    /// What it is about: `scenario`, `player`, `weapon`, `bot`, `movement` or `other`.
    pub kind: &'static str,
    /// Its name in the file.
    pub name: String,
    /// Whether the scenario uses it.
    pub is_used: bool,
    /// Its settings.
    pub fields: Vec<Field>,
    /// Its lists.
    pub lists: Vec<List>,
}

/// A list of things that have settings.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct List {
    /// Names it in a change.
    pub key: &'static str,
    /// Its plain name.
    pub label: &'static str,
    /// Whether things can be added to it and taken away.
    pub can_grow: bool,
    /// What is in it.
    pub entries: Vec<Entry>,
}

/// Something in a list.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Entry {
    /// What it is.
    pub name: String,
    /// Its settings. Each has a name that only it has in the whole group.
    pub fields: Vec<Field>,
    /// Its own lists.
    pub lists: Vec<List>,
}

/// A setting.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Field {
    /// Its name in the file.
    pub key: String,
    /// Its value as text.
    pub value: String,
    /// What it takes: `number`, `switch` or `text`.
    pub kind: &'static str,
    /// Its plain name, if it is one of the usual settings.
    pub label: Option<&'static str>,
    /// The unit of its number, if it has any.
    pub unit: &'static str,
    /// The values that the game knows, if it has only some.
    pub options: &'static [&'static str],
}

/// Something in the map.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Item {
    /// Names it in a change.
    pub id: String,
    /// What it is: `block`, `spawn` or `zone`.
    pub kind: &'static str,
    /// Its name.
    pub name: String,
    /// The middle of the box around it.
    pub middle: [f64; 3],
    /// How long that is in its own directions.
    pub size: [f64; 3],
    /// Its roll, pitch and yaw in degrees.
    pub turn: [f64; 3],
    /// Its own directions.
    pub axes: [[f64; 3]; 3],
    /// Whether its size can change.
    pub can_size: bool,
    /// Whether nobody sees it in the game.
    pub is_hidden: bool,
}

/// A change of a scenario.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "do", rename_all = "lowercase", deny_unknown_fields)]
pub enum Change {
    /// Gives a setting another value.
    Set {
        /// Its group.
        group: String,
        /// Its name in the file.
        key: String,
        /// Its new value.
        value: String,
    },
    /// Puts an item somewhere.
    Place {
        /// Its name.
        item: String,
        /// The new middle of the box around it.
        middle: [f64; 3],
        /// How long that is then.
        size: [f64; 3],
        /// Its new roll, pitch and yaw in degrees.
        turn: [f64; 3],
    },
    /// Puts a copy of an item next to it, at the end of its list.
    Copy {
        /// Its name.
        item: String,
    },
    /// Takes an item away.
    Remove {
        /// Its name.
        item: String,
    },
    /// Puts something new into the map, at the end of its list.
    Add {
        /// The name of its kind.
        kind: String,
        /// The middle of the box around it.
        middle: [f64; 3],
    },
    /// Puts something like the last one at the end of a list.
    Grow {
        /// The group with the list.
        group: String,
        /// Its name.
        list: String,
    },
    /// Takes something out of a list.
    Shrink {
        /// The group with the list.
        group: String,
        /// Its name.
        list: String,
        /// The position in it.
        index: usize,
    },
}

/// Returns the middle, the size and the turn of something new.
pub(crate) fn fresh(middle: [f64; 3]) -> [[f64; 3]; 3] {
    [middle, [NEW; 3], [0.0; 3]]
}

/// A usual setting.
pub(crate) struct Usual {
    /// Its name in the file.
    pub key: &'static str,
    /// Its plain name.
    pub label: &'static str,
    /// The unit of its number, if it has any.
    pub unit: &'static str,
    /// The values that the game knows, if it has only some.
    pub options: &'static [&'static str],
}

/// Describes a usual setting.
pub(crate) const fn usual(key: &'static str, label: &'static str, unit: &'static str) -> Usual {
    Usual {
        key,
        label,
        unit,
        options: &[],
    }
}

/// Describes a usual setting that has one of these values.
pub(crate) const fn choice(
    key: &'static str,
    label: &'static str,
    options: &'static [&'static str],
) -> Usual {
    Usual {
        key,
        label,
        unit: "",
        options,
    }
}

impl Field {
    /// Describes a setting with this value. The usual ones have a plain name.
    pub(crate) fn new(key: &str, value: String, kind: &'static str, usual: &[Usual]) -> Self {
        let mut usual = usual.iter();
        let found = usual.find(|usual| usual.key.eq_ignore_ascii_case(key));
        Self {
            key: key.to_owned(),
            value,
            kind,
            label: found.map(|usual| usual.label),
            unit: found.map_or("", |usual| usual.unit),
            options: found.map_or(&[], |usual| usual.options),
        }
    }
}

/// Puts the usual settings first, in their order.
pub(crate) fn sort(fields: &mut [Field], usual: &[Usual]) {
    fields.sort_by_key(|field| {
        let mut usual = usual.iter();
        let found = usual.position(|usual| usual.key.eq_ignore_ascii_case(&field.key));
        found.unwrap_or(usize::MAX)
    });
}

/// Checks a new value of a setting that takes this.
pub(crate) fn check(kind: &str, value: &str) -> Result<(), String> {
    let is_valid = match kind {
        "number" => value.trim().parse().is_ok_and(f64::is_finite),
        "switch" => ["true", "false"].contains(&value),
        _ => value.len() <= LONGEST && !value.contains(char::is_control),
    };
    is_valid
        .then_some(())
        .ok_or_else(|| format!("{value:?} is no {kind}"))
}

/// Something in a map as its file has it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Body {
    /// Where the file puts it.
    pub place: Placement,
    /// The box around it before it is moved, turned and stretched.
    pub ends: [Point; 2],
    /// Whether the file has a size for it.
    pub can_size: bool,
}

impl Body {
    /// Describes something with corners that the file moves, turns and stretches.
    pub fn new(place: Placement, corners: &[Point]) -> Self {
        let (low, high) = bounds(corners);
        Self {
            place,
            ends: [low, high],
            can_size: true,
        }
    }

    /// Describes something of these parts, whose unit is this long.
    pub fn of_parts(place: Placement, parts: &[Part], unit: f64) -> Self {
        let corners = parts.iter().flat_map(Part::ends);
        let corners: Vec<_> = corners.map(|corner| corner * unit).collect();
        Self::new(place, &corners)
    }

    /// Describes something without a size, for which a small box stands.
    pub fn mark(place: Placement) -> Self {
        let end = Point::new(MARK, MARK, MARK);
        Self {
            place: Placement {
                scale: Point::new(1.0, 1.0, 1.0),
                ..place
            },
            ends: [end * -1.0, end],
            can_size: false,
        }
    }

    /// Returns the size of the box around it in its own directions.
    fn size(&self) -> Point {
        let [low, high] = self.ends;
        (high - low).scaled(self.place.scale)
    }

    /// Returns the way from its place to the middle of the box around it, for a turn and a stretch.
    fn way(&self, rotation: Rotation, scale: Point) -> Point {
        let [low, high] = self.ends;
        rotation.apply(((low + high) * 0.5).scaled(scale))
    }

    /// Describes it for somebody who sees the map at this scale.
    pub fn item(&self, id: String, kind: &'static str, name: String, scale: f64) -> Item {
        let Placement {
            position, rotation, ..
        } = self.place;
        let middle = (position + self.way(rotation, self.place.scale)) * scale;
        Item {
            id,
            kind,
            name,
            middle: middle.axes(),
            size: (self.size() * scale).axes(),
            turn: rotation.degrees(),
            axes: rotation.axes().map(Point::axes),
            can_size: self.can_size,
            is_hidden: false,
        }
    }

    /// Returns where the file must put it, so that the box around it is there in a map at this scale.
    pub fn put(
        &self,
        [middle, size, turn]: [[f64; 3]; 3],
        scale: f64,
    ) -> Result<Placement, String> {
        let numbers = [middle, size, turn];
        let mut numbers = numbers.as_flattened().iter();
        let is_usable = numbers.all(|number| number.is_finite() && number.abs() <= FARTHEST);
        if !is_usable || scale <= 0.0 {
            return Err("this is no usable place, size or turn".to_owned());
        }
        let [low, high] = self.ends;
        let [whole, old] = [(high - low).axes(), self.place.scale.axes()];
        let stretch = std::array::from_fn(|axis| {
            let is_flat = !self.can_size || whole[axis] <= 0.0;
            if is_flat {
                old[axis]
            } else {
                size[axis].max(SMALLEST) / scale / whole[axis]
            }
        });
        let stretch = Point::from(stretch);
        let [roll, pitch, yaw] = turn;
        let rotation = Rotation::from_degrees(roll, pitch, yaw);
        Ok(Placement {
            position: Point::from(middle) * (1.0 / scale) - self.way(rotation, stretch),
            rotation,
            scale: stretch,
        })
    }

    /// Returns the place of a copy next to it.
    pub fn beside(&self) -> Placement {
        let way = Point::new(0.0, self.size().y + GAP, 0.0);
        Placement {
            position: self.place.position + self.place.rotation.apply(way),
            ..self.place
        }
    }
}

/// Tests for the places of items.
#[cfg(test)]
mod tests {
    use super::*;

    /// Asserts that two lists have nearly the same numbers.
    #[track_caller]
    fn assert_near(found: [f64; 3], expected: [f64; 3]) {
        let mut pairs = found.iter().zip(&expected);
        assert!(
            pairs.all(|(one, other)| (one - other).abs() < 1e-6),
            "{found:?} instead of {expected:?}"
        );
    }

    /// A block whose place is one of its corners, in a map at the scale 2.
    fn block() -> Body {
        let place = Placement {
            position: Point::new(10.0, 20.0, 30.0),
            rotation: Rotation::from_degrees(0.0, 0.0, 90.0),
            scale: Point::new(1.0, 2.0, 4.0),
        };
        Body::new(place, &[Point::default(), Point::new(100.0, 100.0, 100.0)])
    }

    /// A box around a block is where the block is.
    #[test]
    fn items_are_around_blocks() {
        let item = block().item("1".to_owned(), "block", String::new(), 2.0);
        assert_near(item.middle, [-180.0, 140.0, 460.0]);
        assert_near(item.size, [200.0, 400.0, 800.0]);
        assert_near(item.turn, [0.0, 0.0, 90.0]);
        assert_near(item.axes[0], [0.0, 1.0, 0.0]);
    }

    /// Something is where somebody puts it, whatever its pivot is, and stays there without a change.
    #[test]
    fn items_are_where_they_are_put() {
        let same = block().item(String::new(), "block", String::new(), 2.0);
        let other = [[1.0, 2.0, 3.0], [50.0, 60.0, 70.0], [10.0, 20.0, 30.0]];
        for wanted in [[same.middle, same.size, same.turn], other] {
            let place = block().put(wanted, 2.0).expect("the place is usable");
            let found = Body { place, ..block() }.item(String::new(), "block", String::new(), 2.0);
            let [middle, size, turn] = wanted;
            assert_near(found.middle, middle);
            assert_near(found.size, size);
            assert_near(found.turn, turn);
        }
        assert!(block().put([[f64::NAN; 3]; 3], 2.0).is_err());
    }

    /// A mark keeps its size.
    #[test]
    fn marks_have_no_size() {
        let mark = Body::mark(block().place);
        let place = mark.put([[1.0; 3], [500.0; 3], [0.0; 3]], 1.0);
        let place = place.expect("the place is usable");
        assert_eq!(place.position, Point::new(1.0, 1.0, 1.0));
        assert_eq!(place.scale, Point::new(1.0, 1.0, 1.0));
    }

    /// Changes come from a page as JSON.
    #[test]
    fn changes_are_read() {
        let text = r#"[{"do":"set","group":"top","key":"A","value":"1"},{"do":"copy","item":"3"}]"#;
        let changes: Vec<Change> = serde_json::from_str(text).expect("the changes are valid");
        let expected = Change::Copy {
            item: "3".to_owned(),
        };
        assert_eq!(changes[1], expected);
        assert!(serde_json::from_str::<Change>(r#"{"do":"delete all"}"#).is_err());
    }

    /// Values must fit to what a setting takes.
    #[test]
    fn values_are_checked() {
        for (kind, value, is_valid) in [
            ("number", "1.5", true),
            ("number", "inf", false),
            ("number", "x", false),
            ("switch", "true", true),
            ("switch", "yes", false),
            ("text", "a;b", true),
            ("text", "a\nb=c", false),
        ] {
            assert_eq!(check(kind, value).is_ok(), is_valid, "{kind} {value}");
        }
    }
}
