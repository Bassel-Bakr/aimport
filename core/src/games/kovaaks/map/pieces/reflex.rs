//! Changes the blocks of a Reflex map, whose axes are to the right, up and forward.

use super::{Piece, Shown};
use crate::draft::Body;
use crate::games::kovaaks::map::reflex::{Block, Brush, Entity, is_start, point};
use crate::model::map::Surface;
use crate::model::mesh::Placement;
use crate::model::space::{Point, Rotation};

/// Splits a map into its blocks. Everything that is in none is a piece of its own.
pub(super) fn split(text: &str) -> Vec<Piece> {
    let mut is_global = false;
    let mut pieces: Vec<Piece> = Vec::new();
    for line in text.split_inclusive('\n') {
        let is_empty = line.trim().is_empty();
        let depth = line.len() - line.trim_start_matches('\t').len();
        let is_new = !is_empty && (depth == 0 || depth == 1 && is_global);
        if depth == 0 && !is_empty {
            is_global = is_start(line, "global");
        }
        match pieces.last_mut() {
            Some(piece) if !is_new => piece.text.push_str(line),
            _ => pieces.push(Piece {
                gap: String::new(),
                text: line.to_owned(),
            }),
        }
    }
    pieces
}

/// Returns where a new block belongs: behind the last one that counts.
pub(super) fn end<'a>(pieces: impl Iterator<Item = &'a str>) -> usize {
    let pieces = pieces.enumerate();
    let last = pieces.filter(|(_, text)| text.starts_with('\t')).last();
    last.map_or(0, |(index, _)| index + 1)
}

/// Reads a block, if it is a solid or a spawn point.
pub(super) fn read(text: &str) -> Option<Shown> {
    let mut lines = text.lines();
    let first = lines.next().filter(|line| line.starts_with('\t'))?;
    let mut block = Block::new(first);
    for line in lines.filter(|line| !line.trim().is_empty()) {
        block.read(&line.split_whitespace().collect::<Vec<_>>());
    }
    match block {
        Block::Brush(brush) => solid(brush),
        Block::Entity(entity) => spawn(&entity),
        Block::Hidden => None,
    }
}

/// Describes a solid by its corners.
fn solid(brush: Brush) -> Option<Shown> {
    let clips = [Surface::CharacterClip, Surface::ShotClip];
    let is_hidden = brush
        .surface
        .is_some_and(|surface| clips.contains(&surface));
    let corners = brush.corners.into_iter().collect::<Option<Vec<_>>>()?;
    let place = Placement {
        position: Point::default(),
        rotation: Rotation::default(),
        scale: Point::new(1.0, 1.0, 1.0),
    };
    (!corners.is_empty()).then(|| Shown {
        body: Body::new(place, &corners),
        kind: "block",
        name: "brush".to_owned(),
        is_hidden,
    })
}

/// Describes a spawn point.
fn spawn(entity: &Entity) -> Option<Shown> {
    let body = Body::mark(Placement {
        position: entity.position,
        rotation: Rotation::from_degrees(0.0, 0.0, entity.yaw),
        scale: Point::default(),
    });
    (entity.kind == "PlayerSpawn").then(|| Shown {
        body,
        kind: "spawn",
        name: entity.kind.clone(),
        is_hidden: false,
    })
}

/// Returns the text of a block that is somewhere else.
pub(super) fn put(text: &str, place: &Placement) -> Option<String> {
    let mut text = text.to_owned();
    if !text.ends_with('\n') {
        text.push('\n');
    }
    let first = text.lines().next()?;
    match Block::new(first) {
        Block::Brush(_) => put_solid(&text, place),
        Block::Entity(_) => Some(put_spawn(&text, place)),
        Block::Hidden => None,
    }
}

/// Writes a point.
fn write(Point { x, y, z }: Point) -> String {
    format!("{y:.6} {z:.6} {x:.6}")
}

/// Moves, turns and stretches the corners of a solid.
fn put_solid(text: &str, place: &Placement) -> Option<String> {
    let mut is_in_faces = false;
    let mut result = String::with_capacity(text.len());
    for (index, line) in text.split_inclusive('\n').enumerate() {
        let words: Vec<_> = line.split_whitespace().collect();
        match words.as_slice() {
            ["vertices"] => is_in_faces = false,
            ["faces"] => is_in_faces = true,
            [_, ..] if index > 0 && !is_in_faces => {
                let corner = point(&words)?.scaled(place.scale);
                let corner = place.position + place.rotation.apply(corner);
                result.push_str(&format!("\t\t\t{}\n", write(corner)));
                continue;
            }
            _ => {}
        }
        result.push_str(line);
    }
    Some(result)
}

/// Moves and turns a spawn point. A turn can only be about the axis up.
fn put_spawn(text: &str, place: &Placement) -> String {
    let is_old = |line: &&str| {
        let mut words = line.split_whitespace();
        let start = [words.next(), words.next()];
        [["Vector3", "position"], ["Vector3", "angles"]]
            .iter()
            .any(|old| start == old.map(Some))
    };
    let mut lines: Vec<_> = text.split_inclusive('\n').collect();
    lines.retain(|line| !is_old(line));
    let [_, _, yaw] = place.rotation.degrees();
    let new = format!(
        "\t\tVector3 position {}\n\t\tVector3 angles {yaw:.6} 0.000000 0.000000\n",
        write(place.position)
    );
    let start = lines.len().min(2);
    lines.insert(start, &new);
    lines.concat()
}
