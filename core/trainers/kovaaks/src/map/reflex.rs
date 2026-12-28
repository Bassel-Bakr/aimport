//! Reads Reflex maps (docs/kovaaks-sce-format.md, section 5). Their axes are to
//! the right, up and forward.

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use std::collections::BTreeMap;

use crate::common::teams::Teams;
use crate::common::waypoints::Path;
use crate::map::json::{TRANSPORT, UNKNOWN};
use crate::map::read::{Layout, Place};
use contracts::scenario::map::Area;
use geometry::GEOMETRY;
use geometry::mesh::{Part, Placement};
use geometry::solid::{Solid, Surface};
use geometry::space::{Point, Rotation};
use support::settings::parse_signed;

/// Reason for objects that nobody sees themselves.
const LIGHT: &str = "it only changes the light or the sky";

/// Reason for brushes without enough usable corners.
const NO_CORNERS: &str = "it does not have between 4 and 32 usable corners";

/// Reason for brushes that kill who touches them.
const DEADLY: &str = "it kills who touches it, and such a part of an old map is not converted";

/// What a place is that paths lead to.
pub(crate) const MARKER: &str = "Target";

/// What a place is where characters appear.
pub(crate) const SPAWN: &str = "PlayerSpawn";

/// What moves characters.
pub(crate) const MOVERS: [&str; 2] = ["Teleporter", "JumpPad"];

/// A part of a Reflex map.
#[derive(Debug)]
pub(crate) enum Block {
    /// A solid.
    Brush(Brush),
    /// An object.
    Entity(Entity),
    /// Lines that the game ignores.
    Hidden,
}

/// What the lines of a brush are about.
#[derive(Debug, Default)]
enum Stage {
    /// Its corners.
    #[default]
    Corners,
    /// Its faces.
    Faces,
    /// Nothing any more, because a face had too few or too many corners.
    Over,
}

/// A solid as the file has it.
#[derive(Debug, Default)]
pub(crate) struct Brush {
    /// What its next line is about.
    stage: Stage,
    /// The numbers of the corners of each face that the game reads.
    faces: Vec<Vec<usize>>,
    /// Its corners, with nothing for each line that is no corner.
    pub(crate) corners: Vec<Option<Point>>,
    /// What it stops by the last one of its faces with a material that matters.
    pub(crate) surface: Option<Surface>,
    /// Whether that material kills instead.
    is_deadly: bool,
}

/// An object as the file has it. Values that are missing are 0.
#[derive(Debug)]
pub(crate) struct Entity {
    /// What it is.
    pub(crate) kind: String,
    /// Where it is, if the file says so.
    position: Option<Point>,
    /// How it is turned about the axis up, in degrees.
    pub(crate) yaw: f64,
    /// The teams that may use it.
    pub(crate) teams: Teams,
    /// Its name, by which a path finds it.
    pub(crate) name: String,
    /// The names of the markers along which bots from here go, with commas between them.
    pub(crate) path: String,
    /// Whether they go back to the first marker after the last one.
    pub(crate) looping: bool,
}

/// Returns where spawn points and markers without a position are, before the scale of their map. Older
/// versions of the game put them below the others (docs/porting-followup.md, C-093).
pub(crate) fn unplaced(version: &str, scale: f64) -> Point {
    let numbers = &KOVAAKS.map_reflex;
    let is_old = release(version) <= numbers.old_version && scale != 0.0;
    let height = if is_old {
        -numbers.old_drop / scale
    } else {
        0.0
    };
    Point::new(0.0, 0.0, height)
}

/// Returns the first two parts of a version as a number, as the game does. That is 0 for one that does not
/// start with a number, and one without a second dot is newer than all others.
fn release(version: &str) -> f64 {
    let Some((end, _)) = version.match_indices('.').nth(1) else {
        return f64::INFINITY;
    };
    let starts = (1..=end).rev().filter_map(|end| version.get(..end));
    starts.filter_map(parse_signed).next().unwrap_or_default()
}

/// Reads the blocks of a map. Those before `global` do not count, and unknown lines have no effect. Objects
/// without a position are at `unplaced`.
pub(crate) fn read(text: &str, unplaced: Point) -> Layout {
    let blocks = blocks(text);
    let markers = markers(&blocks, unplaced);
    let mut layout = Layout::default();
    for block in blocks {
        match block {
            Block::Brush(brush) => brush.add_to(&mut layout),
            Block::Entity(entity) => entity.add_to(&markers, unplaced, &mut layout),
            Block::Hidden => {}
        }
    }
    layout
}

/// Returns the blocks after `global`, which never ends. A block ends with the first line that is not deeper
/// than two tabs.
fn blocks(text: &str) -> Vec<Block> {
    let mut blocks: Vec<Block> = Vec::new();
    let mut words = Vec::new();
    let lines = text.lines().filter(|line| !line.trim().is_empty());
    for line in lines.skip_while(|line| !is_start(line, "global")).skip(1) {
        let depth = line.len() - line.trim_start_matches('\t').len();
        match blocks.last_mut() {
            Some(block) if depth > 1 && !matches!(block, Block::Hidden) => {
                words.clear();
                words.extend(line.split_whitespace().take(KOVAAKS.map_reflex.most_words));
                block.read(&words);
            }
            _ => blocks.push(Block::new(line)),
        }
    }
    blocks
}

/// Returns where the markers of a map are, by their names. The first one with a name counts.
fn markers(blocks: &[Block], unplaced: Point) -> BTreeMap<String, Point> {
    let mut markers = BTreeMap::new();
    for block in blocks {
        if let Block::Entity(entity) = block
            && entity.kind == MARKER
        {
            let place = markers.entry(entity.name.clone());
            place.or_insert(entity.place(unplaced));
        }
    }
    markers
}

/// Tells whether a line starts with a name, as the game does. A note may follow.
pub(crate) fn is_start(line: &str, name: &str) -> bool {
    let start = line.trim_start().get(..name.len());
    start.is_some_and(|start| start.eq_ignore_ascii_case(name))
}

impl Block {
    /// Starts the block of a line. Any line but the name of a block hides the lines below it.
    pub(crate) fn new(line: &str) -> Self {
        if is_start(line, "entity") {
            Self::Entity(Entity::new())
        } else if is_start(line, "brush") {
            Self::Brush(Brush::default())
        } else {
            Self::Hidden
        }
    }

    /// Reads a line of the block.
    pub(crate) fn read(&mut self, words: &[&str]) {
        match self {
            Self::Brush(brush) => brush.read(words),
            Self::Entity(entity) => entity.read(words),
            Self::Hidden => {}
        }
    }
}

/// The materials that decide what a brush stops.
const MATERIALS: [(&str, Surface); 3] = [
    (
        "internal/editor/textures/editor_clip",
        Surface::CharacterClip,
    ),
    ("internal/editor/textures/editor_fullclip", Surface::Glass),
    (
        "internal/editor/textures/editor_weaponclip",
        Surface::ShotClip,
    ),
];

/// The material that kills.
const BLACKOUT: &str = "common/materials/misc/blackout";

/// Reads a point, with the axes in the order of the neutral scenario.
pub(crate) fn point(words: &[&str]) -> Option<Point> {
    let [right, up, forward] = words else {
        return None;
    };
    Some(Point::new(
        parse_signed(forward)?,
        parse_signed(right)?,
        parse_signed(up)?,
    ))
}

impl Brush {
    /// Reads a line. The last face with a material that matters decides about the whole brush.
    fn read(&mut self, words: &[&str]) {
        match words {
            [] => {}
            ["vertices"] => self.stage = Stage::Corners,
            ["faces"] => self.stage = Stage::Faces,
            words => match self.stage {
                Stage::Corners if self.corners.len() <= KOVAAKS.map_json.most_corners => {
                    self.corners.push(point(words))
                }
                Stage::Faces => self.read_face(words),
                Stage::Corners | Stage::Over => {}
            },
        }
    }

    /// Reads a face: five numbers for its picture, its corners, a colour and a material. One without three or four
    /// corners ends the list.
    fn read_face(&mut self, words: &[&str]) {
        self.read_material(words.last().copied().unwrap_or_default());
        let corners = words.iter().skip(5);
        let corners = corners.take_while(|word| !word.starts_with("0x"));
        let corners: Vec<usize> = corners
            .map(|word| word.parse().unwrap_or_default())
            .collect();
        if matches!(corners.len(), 3 | 4) {
            self.faces.push(corners);
        } else {
            self.stage = Stage::Over;
        }
    }

    /// Reads the material of a face.
    fn read_material(&mut self, material: &str) {
        let mut known = MATERIALS.iter();
        if material.eq_ignore_ascii_case(BLACKOUT) {
            self.is_deadly = true;
        } else if let Some((_, surface)) =
            known.find(|(name, _)| material.eq_ignore_ascii_case(name))
        {
            self.surface = Some(*surface);
            self.is_deadly = false;
        }
    }

    /// Adds the solid to a map.
    fn add_to(self, layout: &mut Layout) {
        if self.is_deadly {
            layout.leave_out("brush", DEADLY);
            return;
        }
        match self.solids() {
            Some(solids) => layout.solids.extend(solids),
            None => layout.leave_out("brush", NO_CORNERS),
        }
    }

    /// Returns the solid, if it has enough usable corners. If the game leaves out some of its faces, it is a thin
    /// plate for each other one.
    pub(crate) fn solids(self) -> Option<Vec<Solid>> {
        let is_usable = (4..=KOVAAKS.map_json.most_corners).contains(&self.corners.len());
        let corners = self.corners.into_iter().collect::<Option<Vec<_>>>();
        let corners = corners.filter(|_| is_usable)?;
        let parts = match self.stage {
            Stage::Over => plates(&corners, &self.faces),
            Stage::Corners | Stage::Faces => vec![Part::convex(&corners)],
        };
        let place = Placement {
            position: Point::default(),
            rotation: Rotation::default(),
            scale: Point::new(1.0, 1.0, 1.0),
        };
        let surface = self.surface.unwrap_or(Surface::Wall);
        let solids = parts.iter().map(|part| part.place(&place, surface));
        Some(solids.collect())
    }
}

/// Builds a plate behind each face of a convex body with these corners.
fn plates(corners: &[Point], faces: &[Vec<usize>]) -> Vec<Part> {
    let sum = corners.iter().fold(Point::default(), |sum, it| sum + *it);
    let middle = sum * (1.0 / corners.len() as f64);
    let faces = faces.iter().filter_map(|face| {
        let own = face.iter().map(|index| corners.get(*index).copied());
        plate(&own.collect::<Option<Vec<_>>>()?, middle)
    });
    faces.collect()
}

/// Builds a plate from a face towards a point behind it. A face without an area has none.
fn plate(face: &[Point], inside: Point) -> Option<Part> {
    let [first, second, third, ..] = face else {
        return None;
    };
    let normal = (*second - *first).cross(*third - *first).unit();
    let depth = GEOMETRY.mesh.thinnest.copysign(normal.dot(inside - *first));
    let back = face.iter().map(|corner| *corner + normal * depth);
    let corners: Vec<_> = face.iter().copied().chain(back).collect();
    (normal != Point::default()).then(|| Part::convex(&corners))
}

impl Entity {
    /// Builds an object that all teams use.
    fn new() -> Self {
        Self {
            kind: String::new(),
            position: None,
            yaw: 0.0,
            teams: Teams(0b11),
            name: String::new(),
            path: String::new(),
            looping: false,
        }
    }

    /// Reads a line.
    fn read(&mut self, words: &[&str]) {
        match words {
            ["type", kind] => (*kind).clone_into(&mut self.kind),
            ["Vector3", "position", axes @ ..] => {
                self.position = Some(point(axes).unwrap_or_default());
            }
            ["Vector3", "angles", yaw, ..] => self.yaw = parse_signed(yaw).unwrap_or_default(),
            ["Bool8", key, "0"] if key.eq_ignore_ascii_case("teamA") => self.teams.0 &= !0b01,
            ["Bool8", key, "0"] if key.eq_ignore_ascii_case("teamB") => self.teams.0 &= !0b10,
            [_, key, words @ ..] if key.eq_ignore_ascii_case("name") => self.name = words.join(" "),
            [_, key, words @ ..] if key.eq_ignore_ascii_case("path") => self.path = words.join(" "),
            [_, key, value] if key.eq_ignore_ascii_case("loopingPath") => {
                self.looping = *value == "1";
            }
            _ => {}
        }
    }

    /// Returns where it is. One without a position is at `unplaced`.
    pub(crate) fn place(&self, unplaced: Point) -> Point {
        self.position.unwrap_or(unplaced)
    }

    /// Adds the object to a map with these markers, if it is a spawn point.
    fn add_to(self, markers: &BTreeMap<String, Point>, unplaced: Point, layout: &mut Layout) {
        let reason = match self.kind.as_str() {
            "WorldSpawn" => return,
            SPAWN => {
                let path = Path::along(&self.path, self.looping, |name| markers.get(name).copied());
                layout.places.push(Place {
                    area: Area {
                        position: self.place(unplaced),
                        rotation: Rotation::from_degrees(0.0, 0.0, self.yaw),
                        ..Area::default()
                    },
                    teams: self.teams,
                    characters: String::new(),
                    path,
                });
                return;
            }
            "CameraPath" => "it only moves a camera for spectators",
            "Effect" => LIGHT,
            MARKER => "it only marks where other objects lead to",
            kind if MOVERS.contains(&kind) => TRANSPORT,
            _ => UNKNOWN,
        };
        layout.leave_out(&self.kind, reason);
    }
}
