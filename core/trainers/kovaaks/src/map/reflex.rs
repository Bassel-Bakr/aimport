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
use geometry::mesh::{Part, Placement};
use geometry::solid::{Solid, Surface};
use geometry::space::{Point, Rotation};
use support::settings::parse_signed;

/// Reason for objects that nobody sees themselves.
const LIGHT: &str = "it only changes the light or the sky";

/// Reason for brushes without enough usable corners.
const NO_CORNERS: &str = "it does not have between 4 and 32 usable corners";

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

/// A solid as the file has it.
#[derive(Debug, Default)]
pub(crate) struct Brush {
    /// Whether the lines are about its faces already, not its corners.
    is_in_faces: bool,
    /// Its corners, with nothing for each line that is no corner.
    pub(crate) corners: Vec<Option<Point>>,
    /// What its faces stop, or nothing before the first one.
    pub(crate) surface: Option<Surface>,
}

/// An object as the file has it. Values that are missing are 0.
#[derive(Debug)]
pub(crate) struct Entity {
    /// What it is.
    pub(crate) kind: String,
    /// Where it is.
    pub(crate) position: Point,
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

/// Reads the blocks of a map. Those that are not in `global` do not count, and unknown lines have no
/// effect.
pub(crate) fn read(text: &str) -> Layout {
    let mut is_global = false;
    let mut blocks: Vec<Block> = Vec::new();
    let mut words = Vec::new();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let depth = line.len() - line.trim_start_matches('\t').len();
        match (depth, blocks.last_mut()) {
            (0, _) => {
                is_global = is_start(line, "global");
                blocks.push(Block::Hidden);
            }
            (1, _) if is_global => blocks.push(Block::new(line)),
            (_, Some(block)) => {
                words.clear();
                words.extend(line.split_whitespace().take(KOVAAKS.map_reflex.most_words));
                block.read(&words);
            }
            (_, None) => {}
        }
    }
    let markers = markers(&blocks);
    let mut layout = Layout::default();
    for block in blocks {
        match block {
            Block::Brush(brush) => brush.add_to(&mut layout),
            Block::Entity(entity) => entity.add_to(&markers, &mut layout),
            Block::Hidden => {}
        }
    }
    layout
}

/// Returns where the markers of a map are, by their names. The first one with a name counts.
fn markers(blocks: &[Block]) -> BTreeMap<String, Point> {
    let mut markers = BTreeMap::new();
    for block in blocks {
        if let Block::Entity(entity) = block
            && entity.kind == MARKER
        {
            let place = markers.entry(entity.name.clone());
            place.or_insert(entity.position);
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

/// Says what a face stops, which the name of its material at the end of the line
/// decides.
fn surface(words: &[&str]) -> Surface {
    let material = words.last().copied().unwrap_or_default();
    match material.rsplit('/').next() {
        Some("editor_clip") => Surface::CharacterClip,
        Some("editor_fullclip") => Surface::Glass,
        Some("editor_weaponclip") => Surface::ShotClip,
        _ => Surface::Wall,
    }
}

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
    /// Reads a line. A brush with different faces is a wall.
    fn read(&mut self, words: &[&str]) {
        match words {
            [] => {}
            ["vertices"] => self.is_in_faces = false,
            ["faces"] => self.is_in_faces = true,
            words if self.is_in_faces => {
                let next = surface(words);
                let is_same = self.surface.is_none_or(|surface| surface == next);
                self.surface = Some(if is_same { next } else { Surface::Wall });
            }
            words if self.corners.len() <= KOVAAKS.map_json.most_corners => {
                self.corners.push(point(words))
            }
            _ => {}
        }
    }

    /// Adds the solid to a map.
    fn add_to(self, layout: &mut Layout) {
        match self.solid() {
            Some(solid) => layout.solids.push(solid),
            None => layout.leave_out("brush", NO_CORNERS),
        }
    }

    /// Returns the solid, if it has enough usable corners.
    pub(crate) fn solid(self) -> Option<Solid> {
        let is_usable = (4..=KOVAAKS.map_json.most_corners).contains(&self.corners.len());
        let corners = self.corners.into_iter().collect::<Option<Vec<_>>>();
        let corners = corners.filter(|_| is_usable)?;
        let place = Placement {
            position: Point::default(),
            rotation: Rotation::default(),
            scale: Point::new(1.0, 1.0, 1.0),
        };
        let surface = self.surface.unwrap_or(Surface::Wall);
        Some(Part::convex(&corners).place(&place, surface))
    }
}

impl Entity {
    /// Builds an object that all teams use.
    fn new() -> Self {
        Self {
            kind: String::new(),
            position: Point::default(),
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
            ["Vector3", "position", axes @ ..] => self.position = point(axes).unwrap_or_default(),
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

    /// Adds the object to a map with these markers, if it is a spawn point.
    fn add_to(self, markers: &BTreeMap<String, Point>, layout: &mut Layout) {
        let reason = match self.kind.as_str() {
            "WorldSpawn" => return,
            SPAWN => {
                let path = Path::along(&self.path, self.looping, |name| markers.get(name).copied());
                layout.places.push(Place {
                    area: Area {
                        position: self.position,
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
