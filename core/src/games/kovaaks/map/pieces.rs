//! The text of a map in pieces, so that one object can change while everything else stays as it is
//! (docs/builder.md).

use std::ops::Range;

use super::Teams;
use super::value::Value;
use crate::contracts::draft::{Item, Kind};
use crate::draft::{Body, fresh};
use crate::games::kovaaks::format::Map;
use crate::model::mesh::Placement;
use serde::Deserialize;
use serde_json::value::RawValue;

mod objects;
mod reflex;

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

/// Describes something that can be added.
const fn kind_of(id: &'static str, name: &'static str) -> Kind {
    Kind { id, name }
}

/// Reason for items whose text is too unusual.
const UNUSUAL: &str = "this item cannot be moved";

/// The text of a map.
pub struct Pieces<'a> {
    /// The text before the first object.
    start: &'a str,
    /// The objects, and in a Reflex map also all other blocks.
    all: Vec<Piece>,
    /// The text after the last object.
    end: &'a str,
    /// Whether something new has a place between both.
    is_open: bool,
    /// How the objects are written.
    form: Form,
    /// The scale of the map.
    pub scale: f64,
}

/// An object of a map.
#[derive(Debug, Clone)]
struct Piece {
    /// The text between it and the one before it.
    gap: String,
    /// Its own text.
    text: String,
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
struct Shown {
    /// Where it is.
    body: Body,
    /// What an item can be.
    kind: &'static str,
    /// Its name.
    name: String,
    /// Whether nobody sees it in the game.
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
}

/// Returns where a part of a text is in it.
fn span(text: &str, part: &str) -> Range<usize> {
    let start = part.as_ptr() as usize - text.as_ptr() as usize;
    start..start + part.len()
}

impl Form {
    /// Reads an object of a map with this scale, unless nobody can change it.
    fn read(self, text: &str, scale: f64) -> Option<Shown> {
        match self {
            Self::Json { origin } => {
                let object: Value = serde_json::from_str(text).ok()?;
                objects::read(&object, origin, scale)
            }
            Self::Reflex => reflex::read(text),
        }
    }

    /// Returns the text of an object that is somewhere else.
    fn put(self, text: &str, body: &Body, place: &Placement) -> Option<String> {
        match self {
            Self::Json { .. } => objects::put(text, body, place),
            Self::Reflex => reflex::put(text, place),
        }
    }
}

impl<'a> Pieces<'a> {
    /// Reads a map with this scale. One that is damaged has no objects.
    pub fn read(map: &'a Map, scale: f64) -> Self {
        match map {
            Map::Json(text) => Self::read_json(text, scale),
            Map::Reflex(text) => Self {
                start: "",
                all: reflex::split(text),
                end: "",
                is_open: true,
                form: Form::Reflex,
                scale,
            },
        }
    }

    /// Reads a JSON map.
    fn read_json(text: &'a str, scale: f64) -> Self {
        let outline = serde_json::from_str(text).unwrap_or(Outline {
            version: String::new(),
            objects: None,
        });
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
        let before = [start..start].into_iter().chain(spans.iter().cloned());
        let all = spans.iter().zip(before).map(|(span, before)| Piece {
            gap: text[before.end..span.start].to_owned(),
            text: text[span.clone()].to_owned(),
        });
        Self {
            start: &text[..start],
            all: all.collect(),
            end: &text[end..],
            is_open,
            form: Form::Json {
                origin: objects::origin(&outline.version),
            },
            scale,
        }
    }

    /// Lists everything that somebody can change.
    pub fn items(&self) -> Vec<Item> {
        let pieces = self.all.iter().enumerate();
        let items = pieces.filter_map(|(index, piece)| {
            let shown = self.form.read(&piece.text, self.scale)?;
            let Shown {
                body, kind, name, ..
            } = shown;
            Some(Item {
                is_hidden: shown.is_hidden,
                ..body.item(index.to_string(), kind, name, self.scale)
            })
        });
        items.collect()
    }

    /// Finds an item.
    fn find(&self, id: &str) -> Result<(usize, Shown), &'static str> {
        let index: usize = id.parse().map_err(|_| NOTHING)?;
        let piece = self.all.get(index).ok_or(NOTHING)?;
        let shown = self.form.read(&piece.text, self.scale);
        Ok((index, shown.ok_or(NOTHING)?))
    }

    /// Puts the middle of an item somewhere, and gives it a size and a turn.
    pub fn place(&mut self, id: &str, wanted: [[f64; 3]; 3]) -> Result<(), String> {
        let (index, Shown { body, .. }) = self.find(id)?;
        let place = body.put(wanted, self.scale)?;
        let piece = &mut self.all[index];
        piece.text = self.form.put(&piece.text, &body, &place).ok_or(UNUSUAL)?;
        Ok(())
    }

    /// Puts a copy of an item next to it, behind all others.
    pub fn copy(&mut self, id: &str) -> Result<(), String> {
        let (index, Shown { body, .. }) = self.find(id)?;
        let text = self
            .form
            .put(&self.all[index].text, &body, &body.beside())
            .ok_or(UNUSUAL)?;
        self.push(text);
        Ok(())
    }

    /// Puts the text of an object behind all others, and returns its position.
    fn push(&mut self, text: String) -> usize {
        let (place, gap) = match self.form {
            Form::Json { .. } => (self.all.len(), objects::GAP),
            Form::Reflex => (reflex::end(self.all.iter().map(|it| it.text.as_str())), ""),
        };
        let gap = gap.to_owned();
        self.all.insert(place, Piece { gap, text });
        place
    }

    /// Lists what can be added.
    pub fn kinds(&self) -> Vec<Kind> {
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
    pub fn add(&mut self, kind: &str, middle: [f64; 3], teams: [&str; 2]) -> Result<(), String> {
        let mut teams = teams.map(|team| Teams::of(team).0);
        for (team, usual) in teams.iter_mut().zip([0b01, 0b10]) {
            *team = if *team == 0 { usual } else { *team };
        }
        let text = match self.form {
            Form::Json { .. } => objects::new(kind, teams),
            Form::Reflex => reflex::new(kind, teams),
        };
        let text = text.filter(|_| self.is_open);
        let index = self.push(text.ok_or("nothing like this can be added")?);
        self.place(&index.to_string(), fresh(middle))
    }

    /// Takes an item away.
    pub fn remove(&mut self, id: &str) -> Result<(), String> {
        let (index, _) = self.find(id)?;
        self.all.remove(index);
        Ok(())
    }

    /// Returns the whole text.
    pub fn text(&self) -> String {
        let mut text = self.start.to_owned();
        for (index, piece) in self.all.iter().enumerate() {
            text.push_str(if index > 0 { &piece.gap } else { "" });
            text.push_str(&piece.text);
        }
        text + self.end
    }
}

/// Tests for the pieces.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::kovaaks::map::Layout;
    use crate::model::space::Point;

    /// A map with a cube, a volume for bots and a zone.
    const JSON: &str = r#"{ "version": "1.0.0", "objects": [
        {"type":"brush","name":"Default","mesh":"Cube","location":"10.0, 20.0, 30.0",
         "rotation":"0.0, 0.0, 90.0","scale":"1.0, 2.0, 4.0","unknown":[1.50]},
        {"type":"gameObject","name":"SpawnVolume","location":"0.0, 0.0, 0.0",
         "rotation":"0.0, 0.0, 0.0","scale":"1.0, 1.0, 1.0"},
        {"type":"gameObject","name":"Hurt","location":"5.0, 5.0, 5.0",
         "rotation":"0.0, 0.0, 0.0","scale":"1.0, 1.0, 1.0","properties":[{"name":"Damage","value":9}]}
        ], "other": 1.0 }"#;

    /// A map with a block and a spawn point.
    const REFLEX: &str = "reflex map version 8\nglobal\n\tbrush\n\t\tvertices\n\
        \t\t\t0.0 0.0 0.0\n\t\t\t100.0 0.0 0.0\n\t\t\t0.0 50.0 0.0\n\t\t\t0.0 0.0 300.0\n\
        \t\tfaces\n\t\t\t0.0 0.0 1.0 1.0 0.0 0 1 2 0x00000000 \n\
        \tentity\n\t\ttype PlayerSpawn\n\t\tVector3 position 1.0 2.0 3.0\n\t\tBool8 teamB 0\n\
        \tentity\n\t\ttype CameraPath\nprefab a\n\tbrush\n";

    /// Both maps.
    fn maps() -> [Map<'static>; 2] {
        [Map::Json(JSON.into()), Map::Reflex(REFLEX.into())]
    }

    /// A map that nobody changes keeps its text.
    #[test]
    fn untouched_maps_stay_the_same() {
        for map in maps() {
            assert_eq!(Pieces::read(&map, 2.0).text(), map.text());
        }
    }

    /// Every item is where the reader has it.
    #[test]
    fn items_are_where_they_are_read() {
        for map in maps() {
            let layout = Layout::read(&map, 1.0);
            let items = Pieces::read(&map, 1.0).items();
            let of = |kind| items.iter().filter(move |item| item.kind == kind);
            let is_near = |one: Point, other: [f64; 3]| (one - other.into()).length() < 1e-6;
            for (solid, item) in layout.solids.iter().zip(of("block")) {
                assert!(is_near(solid.position, item.middle), "{item:?}");
                assert!(is_near(solid.size, item.size), "{item:?}");
            }
            for (place, item) in layout.places.iter().zip(of("spawn")) {
                assert!(is_near(place.area.position, item.middle), "{item:?}");
            }
            for (zone, item) in layout.zones.iter().zip(of("zone")) {
                assert!(is_near(zone.position, item.middle), "{item:?}");
                assert!(is_near(zone.size, item.size), "{item:?}");
            }
            let counts = [layout.solids.len(), layout.places.len(), layout.zones.len()];
            assert_eq!(
                counts,
                ["block", "spawn", "zone"].map(|kind| of(kind).count())
            );
        }
    }

    /// An item that somebody moves, turns and stretches is there afterwards, and nothing else changes. A Reflex
    /// block that is turned has another box, so that is not here.
    #[test]
    fn items_can_be_moved() {
        let place = |yaw| [[100.0, 200.0, 300.0], [40.0, 50.0, 60.0], [0.0, 0.0, yaw]];
        for (map, wanted) in maps().iter().zip([place(30.0), place(0.0)]) {
            let old = Pieces::read(map, 2.0).items();
            let mut pieces = Pieces::read(map, 2.0);
            pieces.place(&old[0].id, wanted).expect("it is movable");
            let items = pieces.items();
            let middle = Point::from(items[0].middle) - wanted[0].into();
            assert!(middle.length() < 1e-3, "{:?}", items[0]);
            assert_eq!(items[1..], old[1..]);
            assert!(pieces.place("99", wanted).is_err());
        }
        let map = &maps()[0];
        let mut pieces = Pieces::read(map, 1.0);
        pieces.place("0", place(30.0)).expect("it is movable");
        assert!(
            pieces
                .text()
                .contains(r#""scale":"0.400000, 0.500000, 0.600000","unknown":[1.50]}"#)
        );
    }

    /// A copy is next to its original, and can be taken away again.
    #[test]
    fn items_can_be_copied_and_removed() {
        for map in maps() {
            let mut pieces = Pieces::read(&map, 1.0);
            let old = pieces.items();
            pieces.copy(&old[0].id).expect("it can be copied");
            let copied = Map::parse_again(&map, pieces.text());
            let mut pieces = Pieces::read(&copied, 1.0);
            let items = pieces.items();
            assert_eq!(items.len(), old.len() + 1);
            let copy = items.last().expect("there are items");
            assert_eq!(copy.size.map(f64::round), old[0].size.map(f64::round));
            assert_ne!(copy.middle, old[0].middle);
            pieces.remove(&copy.id).expect("it can be removed");
            assert_eq!(pieces.items(), old);
            pieces.remove(&old[0].id).expect("it can be removed");
            let left = Map::parse_again(&map, pieces.text());
            assert_eq!(Pieces::read(&left, 1.0).items().len(), old.len() - 1);
        }
    }

    /// Something new is where it is wanted, and for the team that it is meant for.
    #[test]
    fn items_are_added() {
        let empty = Map::Json(r#"{"objects": [ ], "version": "1.0.0"}"#.into());
        let [json, reflex] = maps();
        for (map, count) in [(json, 7), (reflex, 4), (empty, 7)] {
            let mut pieces = Pieces::read(&map, 2.0);
            let (old, kinds) = (pieces.items().len(), pieces.kinds());
            assert_eq!(kinds.len(), count);
            for kind in &kinds {
                let added = pieces.add(kind.id, [100.0, 200.0, 300.0], ["1", "0"]);
                added.expect("it is one of the kinds");
            }
            assert!(pieces.add("tree", [0.0; 3], ["1", "2"]).is_err());
            let new = Map::parse_again(&map, pieces.text());
            let items = Pieces::read(&new, 2.0).items();
            assert_eq!(items.len(), old + count);
            for item in &items[old..] {
                let away = Point::from(item.middle) - Point::new(100.0, 200.0, 300.0);
                assert!(away.length() < 1e-3, "{item:?}");
                assert!(!item.can_size || item.size.iter().all(|size| (size - 100.0).abs() < 1e-3));
            }
            let layout = Layout::read(&new, 1.0);
            let teams: Vec<_> = layout.places.iter().map(|place| place.teams).collect();
            assert!(teams.ends_with(&[Teams(0b10), Teams(0b01)]), "{teams:?}");
        }
        let damaged = Map::Json("{".into());
        let mut damaged = Pieces::read(&damaged, 1.0);
        assert!(damaged.kinds().is_empty());
        assert!(damaged.add("cube", [0.0; 3], ["1", "2"]).is_err());
    }

    impl Map<'_> {
        /// Builds a map of the same kind with another text.
        fn parse_again(&self, text: String) -> Map<'static> {
            match self {
                Self::Json(_) => Map::Json(text.into()),
                Self::Reflex(_) => Map::Reflex(text.into()),
            }
        }
    }
}
