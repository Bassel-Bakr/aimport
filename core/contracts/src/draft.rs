//! What somebody can change about a copy of a scenario (docs/builder.md).
//!
//! Lengths are in centimetres as a scene has them, x leads ahead, y to the right and z up.

use super::NewScenario;
use serde::{Deserialize, Serialize};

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
    /// How many colours of shapes its map still has room for, or nothing if it cannot have shapes.
    pub colours: Option<usize>,
    /// What the light makes of a colour there, if that is known.
    pub light: Option<Light>,
    /// Whether its bots can follow paths.
    pub has_paths: bool,
    /// Whether its map is in an old format that has no room for shapes and paths, so that somebody can update it.
    pub is_old: bool,
    /// The names of the bots that are too high to fly along a path, so that they walk along it.
    pub walkers: Vec<String>,
    /// The settings that decide about the points.
    pub dials: &'static [Dial],
    /// What it says about itself.
    pub about: About,
}

/// What the light of a game makes of a colour. The linear light of a tint is multiplied by a shade, goes through `mix`, and
/// then a sum s becomes top · sᵖ / (sᵖ + 1), where p is the power.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Light {
    /// Degrees from one shade to the next.
    pub step: f64,
    /// Red, green and blue of the light at a corner that faces down, and then further and further up to the sun.
    pub shades: &'static [[f64; 3]],
    /// How much red, green and blue of the light each of the three gets.
    pub mix: [[f64; 3]; 3],
    /// How much stronger differences get.
    pub power: f64,
    /// The brightest value.
    pub top: f64,
}

/// What a scenario says about itself in its file, which changes nothing in the game (docs/builder.md, "Description and
/// tags").
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct About {
    /// The group with all of these settings.
    pub group: &'static str,
    /// The name of the description, and what stands for a new line in it, if the file has one.
    pub text: Option<[&'static str; 2]>,
    /// What somebody can choose.
    pub picks: &'static [Pick],
    /// The name of the tags for a search, which have commas between them, if the file has any.
    pub tags: Option<&'static str>,
    /// Whether a change can add those that a file lacks.
    pub can_add: bool,
}

/// Something that a scenario says about itself by one of a few values.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Pick {
    /// Its name in the file.
    pub key: &'static str,
    /// Its plain name.
    pub label: &'static str,
    /// Its values, for each value of the one before it, or for all of them if that is empty.
    pub options: &'static [(&'static str, &'static [&'static str])],
}

/// A setting that decides about the points (docs/app.md, "Score").
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Dial {
    /// What it is.
    pub what: Goal,
    /// Its group.
    pub group: &'static str,
    /// Its name in the file.
    pub key: &'static str,
    /// Its values while it does nothing and while it does something, if it is no number.
    pub states: Option<[&'static str; 2]>,
}

/// What a setting decides about the points.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Goal {
    /// The points for a kill.
    Kill,
    /// The points for a hit.
    Hit,
    /// The points that a miss costs.
    Miss,
    /// Whether the accuracy multiplies the score.
    Accuracy,
}

/// Returns a setting of the points that is a number.
pub const fn dial(what: Goal, group: &'static str, key: &'static str) -> Dial {
    let states = None;
    Dial {
        what,
        group,
        key,
        states,
    }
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
    /// What it takes: `number`, `whole` for a number without a point, `switch` or `text`.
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
    /// Whether a shape can take its place.
    pub can_hide: bool,
    /// The position of the change that put it into the map, if that was a shape, a path or spawn points. A copy of a shape
    /// has the same one.
    pub change: Option<usize>,
    /// What it is made of, if somebody has made its mesh.
    pub mesh: Option<Mesh>,
}

/// A mesh that is not one of the game, or a picture of text labels.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Mesh {
    /// Count of its corners.
    pub corners: usize,
    /// Count of its text labels, if it is made of them.
    pub labels: usize,
    /// Its flat colours, as red, green and blue with two hexadecimal digits each.
    pub colours: Vec<String>,
    /// The settings that it was made with, as the page has written them.
    pub note: Option<String>,
}

/// The part of a shape with one colour.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Coat {
    /// Its colour, as red, green and blue with two hexadecimal digits each.
    pub colour: String,
    /// Its corners.
    pub corners: Vec<[f64; 3]>,
    /// Its triangles, as the numbers of three corners a, b and c. Everybody whom (c − a) × (b − a) points at sees it.
    pub triangles: Vec<[usize; 3]>,
    /// The angle of the light at each corner in degrees, from 0 where it faces down, if the light makes its shades. The
    /// colour is a tint then, and otherwise the same in any light.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub light: Vec<f64>,
}

/// Text labels that belong together.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Writing {
    /// The labels.
    pub labels: Vec<Label>,
    /// Their roll, pitch and yaw in degrees.
    pub turn: [f64; 3],
}

/// A text in the map.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Label {
    /// Its colour, as red, green and blue with two hexadecimal digits each.
    pub colour: String,
    /// Its text.
    pub text: String,
    /// The size of its letters in centimetres.
    pub size: f64,
    /// How many times as high as usual these are.
    pub tall: f64,
    /// Its middle.
    pub middle: [f64; 3],
}

/// What something is a copy of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Model {
    /// An item of the map with this name.
    Item(String),
    /// Something new of a kind with this name.
    Kind(String),
    /// What an earlier change at this position has copied, as it was then.
    Change(usize),
}

/// Tells whether the next change already takes back what the one at a position puts into the map.
pub fn is_fleeting(changes: &[Change], position: usize) -> bool {
    matches!(changes.get(position + 1), Some(Change::Drop { change }) if *change == position)
}

/// A change of a scenario.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
    /// Puts a coloured shape into the map that everybody sees and nothing touches.
    Shape {
        /// Its parts.
        coats: Vec<Coat>,
        /// The middle of the box around it, its size and its turn, if they are others than those of its corners.
        place: Option<[[f64; 3]; 3]>,
        /// The settings that it was made with, for the page.
        note: Option<String>,
    },
    /// Puts a picture made of text labels into the map.
    Labels {
        /// The labels.
        writing: Writing,
        /// The settings that it was made with, for the page.
        note: Option<String>,
    },
    /// Hides a block, so that a shape can take its place. It still stops what it stopped before.
    Hide {
        /// Its name.
        item: String,
    },
    /// Gives an old map the format of now.
    Update,
    /// Takes away all that an earlier change has put into the map, but no copies of it. What it had replaced is back.
    Drop {
        /// The position of that change.
        change: usize,
    },
    /// Puts spawn points for bots into the map.
    Spawns {
        /// Where they are.
        places: Vec<[f64; 3]>,
        /// Whether the old ones of the same bots go away.
        #[serde(default)]
        is_only: bool,
    },
    /// Puts copies of something into the map, at the end of its list.
    Copies {
        /// What they are copies of.
        of: Model,
        /// The middle of the box around each, its size and its turn.
        places: Vec<[[f64; 3]; 3]>,
    },
    /// Lets all bots with a name follow a closed path again and again, instead of moving by themselves.
    Path {
        /// Their name in the scenario.
        bot: String,
        /// Where the middle of their body turns, at least three places. After the last one comes the first one.
        points: Vec<[f64; 3]>,
        /// Their speed in centimetres in each second of the game.
        speed: f64,
    },
}
