//! Gives an old Reflex map the format of now, as KovaaKs does when it loads one (docs/porting-followup.md, C-093).

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use crate::file::objects::waypoint;
use crate::map::pieces::objects::{origin, with_property};
use crate::map::pieces::{Form, Piece, Pieces, reflex};
use crate::map::reflex::{Block, Entity, MARKER, MOVERS, SPAWN};
use crate::map::write::{Mesh, brushes, frame, object_text, old_meshes, old_side, open_spawn};
use contracts::scenario::map::Spawn;
use geometry::solid::{Shape, Solid};
use geometry::space::{Point, Rotation};

/// Reason for a map with something that would get lost.
const MOVES: &str = "AimPort cannot update a map with jump pads or teleporters";

/// The text before an object of a new map.
const INDENT: &str = "        ";

/// The text between two objects of a new map.
const GAP: &str = ",\r\n        ";

/// The version that the new map has.
const VERSION: &str = "1.0.0";

/// Count of the corners of a box.
const CORNERS: usize = 8;

impl Pieces<'_> {
    /// Writes an old map anew with everything that KovaaKs reads of it. What earlier changes have put there or taken out can
    /// still be taken back. A map in the format of now stays as it is.
    pub(crate) fn update(&mut self) -> Result<(), &'static str> {
        if !self.is_old() {
            return Ok(());
        }
        if self.all.iter().any(|piece| moves(&piece.text)) {
            return Err(MOVES);
        }
        let meshes = old_meshes();
        let ground = (self.unplaced, self.scale);
        let all = std::mem::take(&mut self.all).into_iter();
        self.all = all
            .flat_map(|piece| updated(piece, &meshes, ground))
            .collect();
        for list in [&mut self.old, &mut self.models] {
            let old = std::mem::take(list).into_iter();
            let new =
                old.flat_map(|(by, piece)| updated(piece, &meshes, ground).map(move |it| (by, it)));
            *list = new.collect();
        }
        let [start, end] = frame();
        let start = start + INDENT;
        let sets = start.find('[').zip(start.rfind(']').map(|end| end + 1));
        self.sets = sets.map_or(0..0, |(from, to)| from..to);
        self.start = start.into();
        self.end = end.into();
        self.form = Form::Json {
            origin: origin(VERSION),
        };
        Ok(())
    }
}

/// Tells whether a block of an old map moves characters.
fn moves(text: &str) -> bool {
    match reflex::block(text) {
        Some(Block::Entity(entity)) => MOVERS.contains(&entity.kind.as_str()),
        _ => false,
    }
}

/// Returns the objects that a block of an old map becomes, which has this place for objects without one, and this scale.
fn updated(
    piece: Piece,
    meshes: &[Mesh],
    (unplaced, scale): (Point, f64),
) -> impl Iterator<Item = Piece> {
    let texts = match reflex::block(&piece.text) {
        Some(Block::Brush(brush)) => {
            let solids = brush.solids().into_iter().flatten();
            let brushes = solids.flat_map(|solid| brushes(&boxed(solid), meshes, old_side, scale));
            brushes.map(|brush| object_text(&brush)).collect()
        }
        Some(Block::Entity(entity)) => object(&entity, unplaced).into_iter().collect(),
        Some(Block::Hidden) | None => Vec::new(),
    };
    texts.into_iter().map(move |text| Piece {
        gap: GAP.to_owned(),
        text,
        ..piece.clone()
    })
}

/// Tells whether the corners of a shape are those of its box.
fn is_cube(shape: &Shape) -> bool {
    match shape {
        Shape::Convex(corners) => corners.len() == CORNERS && ends().all(|end| is_in(end, corners)),
        _ => false,
    }
}

/// Returns the solid as a box if its corners are those of one.
fn boxed(solid: Solid) -> Solid {
    let shape = if is_cube(&solid.shape) {
        Shape::Box
    } else {
        solid.shape
    };
    Solid { shape, ..solid }
}

/// Returns the corners of a box that is 1 long around the origin.
fn ends() -> impl Iterator<Item = Point> {
    (0..CORNERS).map(|corner| {
        let end = |bit: usize| if corner >> bit & 1 == 0 { -0.5 } else { 0.5 };
        Point::new(end(0), end(1), end(2))
    })
}

/// Tells whether a point is one of some corners.
fn is_in(point: Point, corners: &[Point]) -> bool {
    corners
        .iter()
        .any(|corner| (*corner - point).length() < KOVAAKS.map_pieces_update.near)
}

/// Returns the text of the object that one of an old map becomes, if KovaaKs reads it.
fn object(entity: &Entity, unplaced: Point) -> Option<String> {
    let place = Spawn {
        position: entity.place(unplaced),
        rotation: Rotation::from_degrees(0.0, entity.pitch, entity.yaw),
    };
    match entity.kind.as_str() {
        MARKER => {
            let marker = waypoint(&entity.name, place.position, place.rotation);
            Some(object_text(&marker))
        }
        SPAWN => {
            let text = object_text(&open_spawn(entity.teams.0, &place));
            let path = serde_json::to_string(&entity.path).ok()?;
            let text = with_property(&text, "Path", &path)?;
            with_property(&text, "LoopingPath", &entity.looping.to_string())
        }
        _ => None,
    }
}
