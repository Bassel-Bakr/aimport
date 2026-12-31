//! The text of a map in pieces, so that one object can change while everything else stays as it is
//! (docs/builder.md).

mod copies;
mod labels;
pub(crate) mod marks;
pub(crate) mod objects;
mod paints;
pub(crate) mod reflex;
mod shapes;
#[cfg(test)]
mod tests;
pub(crate) mod update;

use std::borrow::Cow;
use std::iter;
use std::ops::Range;

use crate::common::teams::Teams;
use crate::file::format::Map;
use crate::file::value::Value;
use crate::map::write::object_text;
use contracts::draft::{Item, Kind, Mesh};
use geometry::mesh::Placement;
use geometry::space::Point;
use serde::Deserialize;
use serde_json::value::RawValue;
use support::draft::{Body, fresh};

/// Reason for items that the map does not have.
const NOTHING: &str = "the map has no such item";

/// What can be added to a map. A Reflex map only takes those that are marked.
const KINDS: [(Kind, bool); 7] = [
    (kind_of("cube", "Cube"), true),
    (kind_of("ball", "Ball"), false),
    (kind_of("cylinder", "Cylinder"), false),
    (kind_of("ramp", "Ramp"), false),
    (kind_of("wall", "Invisible wall"), true),
    (kind_of("bots", "Spawn point for bots"), true),
    (kind_of("player", "Spawn point for the player"), true),
];

/// Returns the bits of the teams of the player and of a bot from their numbers. Without a team, they have the usual ones.
fn masks(teams: [&str; 2]) -> [u32; 2] {
    let [player, bots] = teams.map(|team| Teams::of(team).0);
    let or = |team, usual| if team == 0 { usual } else { team };
    [or(player, 0b01), or(bots, 0b10)]
}

/// Describes something that can be added.
const fn kind_of(id: &'static str, name: &'static str) -> Kind {
    Kind { id, name }
}

/// Reason for waypoints in a map that cannot have any.
const OLD: &str = "this map is in the old format of Reflex, which has no waypoints. Update the map first, or export places";

/// Reason for items whose text is too unusual.
const UNUSUAL: &str = "this item cannot be moved";

/// The text of a map.
pub(crate) struct Pieces<'a> {
    /// The text before the first object.
    start: Cow<'a, str>,
    /// Where the groups of materials are in that.
    sets: Range<usize>,
    /// The objects, and in a Reflex map also all other blocks.
    all: Vec<Piece>,
    /// The text after the last object.
    end: Cow<'a, str>,
    /// Whether something new has a place between both.
    is_open: bool,
    /// How the objects are written.
    form: Form,
    /// The scale of the map.
    pub(crate) scale: f64,
    /// Where the objects of an old map are that have no position, before the scale.
    pub(crate) unplaced: Point,
    /// The position of the change that is being made, if it can be taken back later.
    pub(crate) change: Option<usize>,
    /// What changes have taken out of the map, and the position of each of these changes.
    old: Vec<(Option<usize>, Piece)>,
    /// What changes have copied, and the position of each of these changes.
    models: Vec<(Option<usize>, Piece)>,
}

/// An object of a map.
#[derive(Debug, Clone, Default)]
pub(crate) struct Piece {
    /// The text between it and the one before it.
    gap: String,
    /// Its own text. Labels of one group are one piece.
    text: String,
    /// The position of the change that made it, or that made what it is a copy of.
    change: Option<usize>,
    /// Whether it is a copy.
    is_copy: bool,
    /// The settings of its mesh.
    note: Option<String>,
}

/// How the objects of a map are written.
#[derive(Debug, Clone, Copy)]
enum Form {
    /// As JSON.
    Json {
        /// Where the place of a zone is in it, as a share of its size from its middle.
        origin: f64,
    },
    /// As blocks of lines.
    Reflex,
}

/// What an object is, if somebody can change it.
pub(crate) struct Shown {
    /// Where it is.
    body: Body,
    /// What an item can be.
    kind: &'static str,
    /// Its name.
    name: String,
    /// Whether it is only in the picture with "Invisible walls".
    is_hidden: bool,
}

/// The objects of a JSON map as text.
#[derive(Deserialize)]
struct Outline<'a> {
    /// The version of the map.
    #[serde(default)]
    version: String,
    /// The text of each object.
    #[serde(borrow, default)]
    objects: Option<&'a RawValue>,
    /// The text of the groups of materials.
    #[serde(borrow, default, rename = "materialSets")]
    materials: Option<&'a RawValue>,
}

/// Returns where a part of a text is in it.
fn span(text: &str, part: &str) -> Range<usize> {
    let start = part.as_ptr() as usize - text.as_ptr() as usize;
    start..start + part.len()
}

impl Form {
    /// Reads an object of a map with this scale, unless nobody can change it. One of an old map without a
    /// position is at `unplaced`.
    fn read(self, text: &str, scale: f64, unplaced: Point) -> Option<Shown> {
        match self {
            Self::Json { origin } => {
                if let Some(shown) = labels::read(text) {
                    return Some(shown);
                }
                let object: Value = serde_json::from_str(text).ok()?;
                objects::read(&object, origin, scale)
            }
            Self::Reflex => reflex::read(text, unplaced),
        }
    }

    /// Tells whether an object is a place where some teams appear.
    fn serves(self, text: &str, teams: u32) -> bool {
        match self {
            Self::Json { .. } => objects::serves(text, teams),
            Self::Reflex => reflex::serves(text, teams),
        }
    }

    /// Returns the names of the characters that a place takes where bots of some teams appear, or nothing for others.
    fn guests(self, text: &str, teams: u32) -> Option<String> {
        match self {
            Self::Json { .. } => objects::guests(text, teams),
            Self::Reflex => reflex::serves(text, teams).then(String::new),
        }
    }

    /// Returns the text of a spawn point that is only for the player, if it was for the player and for bots.
    fn spare(self, text: &str, player: u32, bots: u32) -> Option<String> {
        match self {
            Self::Json { .. } => objects::spare(text, player, bots),
            Self::Reflex => reflex::spare(text, player, bots),
        }
    }

    /// Returns the text of an object that is somewhere else.
    fn put(self, text: &str, body: &Body, place: &Placement) -> Option<String> {
        match self {
            Self::Json { .. } => {
                labels::put(text, body, place).or_else(|| objects::put(text, body, place))
            }
            Self::Reflex => reflex::put(text, place),
        }
    }
}

impl<'a> Pieces<'a> {
    /// Reads a map with this scale. One that is damaged has no objects.
    pub(crate) fn read(map: &'a Map, scale: f64) -> Self {
        match map {
            Map::Json(text) => Self::read_json(text, scale),
            Map::Reflex(text) => Self {
                start: "".into(),
                sets: 0..0,
                all: reflex::split(text),
                end: "".into(),
                is_open: true,
                form: Form::Reflex,
                scale,
                unplaced: Point::default(),
                change: None,
                old: Vec::new(),
                models: Vec::new(),
            },
        }
    }

    /// Reads a JSON map.
    fn read_json(text: &'a str, scale: f64) -> Self {
        let outline = serde_json::from_str(text).unwrap_or(Outline {
            version: String::new(),
            objects: None,
            materials: None,
        });
        let sets = outline.materials.map(|sets| span(text, sets.get()));
        let list = outline.objects.map_or("", RawValue::get);
        let objects: Vec<&RawValue> = serde_json::from_str(list).unwrap_or_default();
        let is_open = list.starts_with('[');
        let empty = if is_open {
            span(text, list).start + 1
        } else {
            text.len()
        };
        let spans = objects.iter();
        let spans: Vec<_> = spans.map(|object| span(text, object.get())).collect();
        let ends = spans.first().zip(spans.last());
        let (start, end) = ends.map_or((empty, empty), |(first, last)| (first.start, last.end));
        let before = iter::once(start).chain(spans.iter().map(|span| span.end));
        let all = spans.iter().zip(before).map(|(span, before)| Piece {
            gap: text[before..span.start].to_owned(),
            text: text[span.clone()].to_owned(),
            ..Piece::default()
        });
        Self {
            start: text[..start].into(),
            sets: sets.filter(|sets| sets.end <= start).unwrap_or(0..0),
            all: labels::joined(all),
            end: text[end..].into(),
            is_open,
            form: Form::Json {
                origin: objects::origin(&outline.version),
            },
            scale,
            unplaced: Point::default(),
            change: None,
            old: Vec::new(),
            models: Vec::new(),
        }
    }

    /// Lists everything that somebody can change.
    pub(crate) fn items(&self) -> Vec<Item> {
        let colours = self.colours();
        let is_json = matches!(self.form, Form::Json { .. });
        let pieces = self.all.iter().enumerate();
        let items = pieces.filter_map(|(index, piece)| {
            let shown = self.form.read(&piece.text, self.scale, self.unplaced)?;
            let Shown {
                body, kind, name, ..
            } = shown;
            let labels = labels::mesh(&piece.text).map(|mesh| (mesh, true));
            let mesh = labels.or_else(|| objects::mesh(&piece.text, &colours));
            let mesh = mesh.filter(|(_, is_large)| {
                *is_large || piece.note.is_some() || piece.change.is_some()
            });
            Some(Item {
                is_hidden: shown.is_hidden,
                can_hide: is_json
                    && !shown.is_hidden
                    && mesh.is_none()
                    && objects::says(&piece.text, "type", "brush"),
                change: piece.change,
                mesh: mesh.map(|(mesh, _)| Mesh {
                    note: piece.note.clone(),
                    ..mesh
                }),
                ..body.item(index.to_string(), kind, name, self.scale)
            })
        });
        items.collect()
    }

    /// Finds an item.
    fn find(&self, id: &str) -> Result<(usize, Shown), &'static str> {
        let index: usize = id.parse().map_err(|_| NOTHING)?;
        let piece = self.all.get(index).ok_or(NOTHING)?;
        let shown = self.form.read(&piece.text, self.scale, self.unplaced);
        Ok((index, shown.ok_or(NOTHING)?))
    }

    /// Puts the middle of an item somewhere, and gives it a size and a turn.
    pub(crate) fn place(&mut self, id: &str, wanted: [[f64; 3]; 3]) -> Result<(), String> {
        let (index, Shown { body, .. }) = self.find(id)?;
        let place = body.put(wanted, self.scale)?;
        let piece = &mut self.all[index];
        piece.text = self.form.put(&piece.text, &body, &place).ok_or(UNUSUAL)?;
        Ok(())
    }

    /// Puts a copy of an item next to it, behind all others.
    pub(crate) fn copy(&mut self, id: &str) -> Result<(), String> {
        let (index, Shown { body, .. }) = self.find(id)?;
        let text = self
            .form
            .put(&self.all[index].text, &body, &body.beside())
            .ok_or(UNUSUAL)?;
        let Piece { change, note, .. } = self.all[index].clone();
        let new = self.push(self.apart(text));
        let new = &mut self.all[new];
        (new.change, new.note, new.is_copy) = (change, note, true);
        Ok(())
    }

    /// Puts the text of an object behind all others, and returns its position.
    fn push(&mut self, text: String) -> usize {
        let piece = Piece {
            text,
            change: self.change,
            ..Piece::default()
        };
        self.append_piece(piece)
    }

    /// Puts an object behind all others, and returns its position.
    fn append_piece(&mut self, piece: Piece) -> usize {
        let (place, gap) = match self.form {
            Form::Json { .. } => (self.all.len(), crate::map::pieces::objects::GAP),
            Form::Reflex => (reflex::end(self.all.iter().map(|it| it.text.as_str())), ""),
        };
        let gap = gap.to_owned();
        self.all.insert(place, Piece { gap, ..piece });
        place
    }

    /// Lists what can be added.
    pub(crate) fn kinds(&self) -> Vec<Kind> {
        let is_reflex = matches!(self.form, Form::Reflex);
        let kinds = KINDS
            .iter()
            .filter(|(_, is_simple)| *is_simple || !is_reflex);
        kinds
            .filter(|_| self.is_open)
            .map(|(kind, _)| *kind)
            .collect()
    }

    /// Puts something new around a place, behind all others. It knows the numbers of the teams of the player and of a bot.
    pub(crate) fn add(
        &mut self,
        kind: &str,
        middle: [f64; 3],
        teams: [&str; 2],
    ) -> Result<(), String> {
        let text = self.novelty(kind, teams)?;
        let index = self.push(text);
        self.place(&index.to_string(), fresh(middle))
    }

    /// Returns the text of something new. It knows the numbers of the teams of the player and of a bot.
    fn novelty(&self, kind: &str, teams: [&str; 2]) -> Result<String, &'static str> {
        let teams = masks(teams);
        let text = match self.form {
            Form::Json { .. } => objects::new(kind, teams),
            Form::Reflex => reflex::new(kind, teams),
        };
        let text = text.filter(|_| self.is_open);
        text.ok_or("nothing like this can be added")
    }

    /// Puts objects behind all others, if the map can have any.
    pub(crate) fn append(&mut self, objects: &[serde_json::Value]) -> Result<(), &'static str> {
        if !self.is_open || matches!(self.form, Form::Reflex) {
            return Err(OLD);
        }
        for object in objects {
            self.push(object_text(object));
        }
        Ok(())
    }

    /// Has every spawn point that any character of some teams can use only take characters with these names, which
    /// have commas between them.
    pub(crate) fn reserve(&mut self, names: &str, teams: u32) {
        for piece in &mut self.all {
            if let Some(text) = objects::reserve(&piece.text, names, teams) {
                piece.text = text;
            }
        }
    }

    /// Tells whether a text is in any object.
    pub(crate) fn has(&self, text: &str) -> bool {
        self.all.iter().any(|piece| piece.text.contains(text))
    }

    /// Takes an item away.
    pub(crate) fn remove(&mut self, id: &str) -> Result<(), String> {
        let (index, _) = self.find(id)?;
        self.all.remove(index);
        Ok(())
    }

    /// Returns the whole text.
    pub(crate) fn text(&self) -> String {
        let mut text = self.start.to_string();
        for (index, piece) in self.all.iter().enumerate() {
            text.push_str(if index > 0 { &piece.gap } else { "" });
            text.push_str(&piece.text);
        }
        text + &self.end
    }

    /// Returns the whole map.
    pub(crate) fn map(&self) -> Map<'static> {
        let text = self.text().into();
        match self.form {
            Form::Json { .. } => Map::Json(text),
            Form::Reflex => Map::Reflex(text),
        }
    }

    /// Tells whether the map is in the old format.
    pub(crate) fn is_old(&self) -> bool {
        matches!(self.form, Form::Reflex)
    }
}
