//! Reads Reflex maps (docs/kovaaks-sce-format.md, section 5). Their axes are to
//! the right, up and forward.

#[cfg(test)]
mod tests;

use crate::file::json::MOST_CORNERS;
use crate::file::json::TRANSPORT;
use crate::file::json::UNKNOWN;
use crate::map::read::Layout;
use crate::map::read::Place;
use crate::map::read::Teams;
use contracts::model::map::Area;
use geometry::mesh::Part;
use geometry::mesh::Placement;
use geometry::solid::Surface;
use geometry::space::Point;
use geometry::space::Rotation;
use support::settings::parse_signed;

/// Reason for objects that nobody sees themselves.
const LIGHT: &str = "it only changes the light or the sky";

/// Reason for brushes without enough usable corners.
const NO_CORNERS: &str = "it does not have between 4 and 32 usable corners";

/// Most words of a line that matter.
const MOST_WORDS: usize = 64;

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
    teams: Teams,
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
                words.extend(line.split_whitespace().take(MOST_WORDS));
                block.read(&words);
            }
            (_, None) => {}
        }
    }
    let mut layout = Layout::default();
    for block in blocks {
        match block {
            Block::Brush(brush) => brush.add_to(&mut layout),
            Block::Entity(entity) => entity.add_to(&mut layout),
            Block::Hidden => {}
        }
    }
    layout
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

/// Reads a point, with the axes in the order of the model.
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
            words if self.corners.len() <= MOST_CORNERS => self.corners.push(point(words)),
            _ => {}
        }
    }

    /// Adds the solid to a map.
    fn add_to(self, layout: &mut Layout) {
        let is_usable = (4..=MOST_CORNERS).contains(&self.corners.len());
        let corners = self.corners.into_iter().collect::<Option<Vec<_>>>();
        match corners.filter(|_| is_usable) {
            Some(corners) => {
                let place = Placement {
                    position: Point::default(),
                    rotation: Rotation::default(),
                    scale: Point::new(1.0, 1.0, 1.0),
                };
                let surface = self.surface.unwrap_or(Surface::Wall);
                let solid = Part::convex(&corners).place(&place, surface);
                layout.solids.push(solid);
            }
            None => layout.leave_out("brush", NO_CORNERS),
        }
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
            _ => {}
        }
    }

    /// Adds the object to a map, if it is a spawn point.
    fn add_to(self, layout: &mut Layout) {
        let reason = match self.kind.as_str() {
            "WorldSpawn" => return,
            "PlayerSpawn" => {
                layout.places.push(Place {
                    area: Area {
                        position: self.position,
                        rotation: Rotation::from_degrees(0.0, 0.0, self.yaw),
                        ..Area::default()
                    },
                    teams: self.teams,
                    characters: String::new(),
                    path: None,
                });
                return;
            }
            "CameraPath" => "it only moves a camera for spectators",
            "Effect" => LIGHT,
            "Target" => "it only marks where other objects lead to",
            "Teleporter" | "JumpPad" => TRANSPORT,
            _ => UNKNOWN,
        };
        layout.leave_out(&self.kind, reason);
    }
}

