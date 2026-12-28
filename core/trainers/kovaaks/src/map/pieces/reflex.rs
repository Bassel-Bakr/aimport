//! Changes the blocks of a Reflex map, whose axes are to the right, up and forward.

use crate::map::pieces::{Piece, Shown};
use crate::map::reflex::{Block, Brush, Entity, is_start, point};
use geometry::mesh::Placement;
use geometry::solid::Surface;
use geometry::space::{Point, Rotation};
use support::draft::Body;

/// The corners of a box as most maps have them, to the right, up and forward.
const CORNERS: [[u8; 3]; 8] = [
    [0, 1, 1],
    [1, 1, 1],
    [1, 1, 0],
    [0, 1, 0],
    [0, 0, 1],
    [1, 0, 1],
    [1, 0, 0],
    [0, 0, 0],
];

/// The corners of each face of that box.
const FACES: [&str; 6] = [
    "0 1 2 3", "6 5 4 7", "2 1 5 6", "0 3 7 4", "3 2 6 7", "1 0 4 5",
];

/// The material of invisible walls.
const CLIP: &str = "internal/editor/textures/editor_clip";

/// The settings that keep a team away from a spawn point if they are 0.
const TEAMS: [(&str, u32); 2] = [("teamA", 0b01), ("teamB", 0b10)];

/// Returns the text of a new block of a kind, with the teams of the player and of the bots.
pub(crate) fn new(kind: &str, [player, bots]: [u32; 2]) -> Option<String> {
    match kind {
        "cube" => Some(new_box("")),
        "wall" => Some(new_box(CLIP)),
        "player" => Some(new_spawn(player)),
        "bots" => Some(new_spawn(bots)),
        _ => None,
    }
}

/// Writes a box with a material.
fn new_box(material: &str) -> String {
    let corners = CORNERS.map(|corner| {
        let [right, up, forward] = corner.map(|end| f64::from(end) * 100.0);
        format!("\t\t\t{right:.6} {up:.6} {forward:.6}\r\n")
    });
    let faces = FACES.map(|corners| {
        let scale = "0.000000 0.000000 1.000000 1.000000 0.000000";
        format!("\t\t\t{scale} {corners} 0x00000000 {material}\r\n")
    });
    let [corners, faces] = [corners.concat(), faces.concat()];
    format!("\tbrush\r\n\t\tvertices\r\n{corners}\t\tfaces\r\n{faces}")
}

/// Tells whether a block is a spawn point of some teams.
pub(crate) fn serves(text: &str, teams: u32) -> bool {
    let lines = || {
        text.lines()
            .map(|line| line.split_whitespace().collect::<Vec<_>>())
    };
    let excluded = TEAMS.into_iter().filter(|(name, _)| {
        let mut lines = lines();
        lines.any(|line| matches!(line[..], ["Bool8", key, "0"] if key.eq_ignore_ascii_case(name)))
    });
    let excluded = excluded.fold(0, |all, (_, team)| all | team);
    lines().any(|line| line == ["type", "PlayerSpawn"]) && teams & !excluded != 0
}

/// Returns the text of a spawn point that keeps the teams of the bots away, if the player uses it too.
pub(crate) fn spare(text: &str, player: u32, bots: u32) -> Option<String> {
    let kept = TEAMS.into_iter().filter(|(_, team)| bots & team != 0);
    let kept = kept.map(|(name, _)| format!("\t\tBool8 {name} 0\r\n"));
    serves(text, player).then(|| text.to_owned() + &kept.collect::<String>())
}

/// Writes a spawn point for some teams. Everybody may use one that excludes nobody.
fn new_spawn(teams: u32) -> String {
    let excluded = TEAMS.into_iter().filter(|(_, team)| teams & team == 0);
    let excluded = excluded.map(|(name, _)| format!("\t\tBool8 {name} 0\r\n"));
    let excluded: String = excluded.collect();
    format!("\tentity\r\n\t\ttype PlayerSpawn\r\n{excluded}")
}

/// Splits a map into its blocks. Everything that is in none is a piece of its own.
pub(crate) fn split(text: &str) -> Vec<Piece> {
    let mut is_global = false;
    let mut pieces: Vec<Piece> = Vec::new();
    for line in text.split_inclusive('\n') {
        let is_empty = line.trim().is_empty();
        let depth = line.len() - line.trim_start_matches('\t').len();
        let is_new = !is_empty && (depth == 0 || depth == 1 && is_global);
        if depth == 0 && !is_empty {
            is_global |= is_start(line, "global");
        }
        match pieces.last_mut() {
            Some(piece) if !is_new => piece.text.push_str(line),
            _ => pieces.push(Piece {
                gap: String::new(),
                text: line.to_owned(),
                ..Piece::default()
            }),
        }
    }
    pieces
}

/// Returns where a new block belongs: behind the last one that counts.
pub(crate) fn end<'a>(pieces: impl Iterator<Item = &'a str>) -> usize {
    let pieces = pieces.enumerate();
    let last = pieces.filter(|(_, text)| text.starts_with('\t')).last();
    last.map_or(0, |(index, _)| index + 1)
}

/// Reads a block, if it is one that counts.
pub(crate) fn block(text: &str) -> Option<Block> {
    let mut lines = text.lines();
    let first = lines.next().filter(|line| line.starts_with('\t'))?;
    let mut block = Block::new(first);
    for line in lines.filter(|line| !line.trim().is_empty()) {
        block.read(&line.split_whitespace().collect::<Vec<_>>());
    }
    Some(block)
}

/// Reads a block, if it is a solid or a spawn point. One without a position is at `unplaced`.
pub(crate) fn read(text: &str, unplaced: Point) -> Option<Shown> {
    match block(text)? {
        Block::Brush(brush) => solid(brush),
        Block::Entity(entity) => spawn(&entity, unplaced),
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
fn spawn(entity: &Entity, unplaced: Point) -> Option<Shown> {
    let body = Body::mark(Placement {
        position: entity.place(unplaced),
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
pub(crate) fn put(text: &str, place: &Placement) -> Option<String> {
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
