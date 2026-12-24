//! Reads Reflex maps (docs/kovaaks-sce-format.md, section 5). Their axes are to
//! the right, up and forward.

use super::json::{MOST_CORNERS, TRANSPORT, UNKNOWN};
use super::{Layout, Place, Teams};
use crate::model::map::Area;
use crate::model::mesh::{Part, Placement};
use crate::model::solid::Surface;
use crate::model::space::{Point, Rotation};
use crate::settings::parse_signed;

/// Reason for objects that nobody sees themselves.
const LIGHT: &str = "it only changes the light or the sky";

/// Reason for brushes without enough usable corners.
const NO_CORNERS: &str = "it does not have between 4 and 32 usable corners";

/// Most words of a line that matter.
const MOST_WORDS: usize = 64;

/// A part of a Reflex map.
#[derive(Debug)]
pub(super) enum Block {
    /// A solid.
    Brush(Brush),
    /// An object.
    Entity(Entity),
    /// Lines that the game ignores.
    Hidden,
}

/// A solid as the file has it.
#[derive(Debug, Default)]
pub(super) struct Brush {
    /// Whether the lines are about its faces already, not its corners.
    is_in_faces: bool,
    /// Its corners, with nothing for each line that is no corner.
    pub(super) corners: Vec<Option<Point>>,
    /// What its faces stop, or nothing before the first one.
    pub(super) surface: Option<Surface>,
}

/// An object as the file has it. Values that are missing are 0.
#[derive(Debug)]
pub(super) struct Entity {
    /// What it is.
    pub(super) kind: String,
    /// Where it is.
    pub(super) position: Point,
    /// How it is turned about the axis up, in degrees.
    pub(super) yaw: f64,
    /// The teams that may use it.
    teams: Teams,
}

/// Reads the blocks of a map. Those that are not in `global` do not count, and unknown lines have no
/// effect.
pub(super) fn read(text: &str) -> Layout {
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
pub(super) fn is_start(line: &str, name: &str) -> bool {
    let start = line.trim_start().get(..name.len());
    start.is_some_and(|start| start.eq_ignore_ascii_case(name))
}

impl Block {
    /// Starts the block of a line. Any line but the name of a block hides the lines below it.
    pub(super) fn new(line: &str) -> Self {
        if is_start(line, "entity") {
            Self::Entity(Entity::new())
        } else if is_start(line, "brush") {
            Self::Brush(Brush::default())
        } else {
            Self::Hidden
        }
    }

    /// Reads a line of the block.
    pub(super) fn read(&mut self, words: &[&str]) {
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
pub(super) fn point(words: &[&str]) -> Option<Point> {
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

/// Tests for Reflex maps.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::map::Map;
    use crate::obstacles::Obstacles;

    /// A clipped ramp, which rises to the right. It is 100 wide, 50 high and 300
    /// long.
    const RAMP: &str = "reflex map version 8\nglobal\n\tbrush\n\t\tvertices\n\
        \t\t\t0.0 0.0 0.0\n\t\t\t100.0 0.0 0.0\n\t\t\t100.0 50.0 0.0\n\
        \t\t\t0.0 0.0 300.0\n\t\t\t100.0 0.0 300.0\n\t\t\t100.0 50.0 300.0\n\
        \t\tfaces\n\
        \t\t\t0.0 0.0 1.0 1.0 0.0 0 1 2 0x00000000 internal/editor/textures/editor_clip\n\
        \t\t\t0.0 0.0 1.0 1.0 0.0 3 4 5 0x00000000 internal/editor/textures/editor_clip\n";

    /// The axes of a brush are put in the order of the model.
    #[test]
    fn brushes_are_read() {
        let layout = read(RAMP);
        assert_eq!(layout.solids[0].surface, Surface::CharacterClip);
        let map = Map {
            solids: layout.solids,
            ..Map::default()
        };
        let obstacles = Obstacles::of(&map);
        let top = |x, y| {
            obstacles
                .column(x, y)
                .first()
                .map(|found| found.max.round())
        };
        assert_eq!(top(250.0, 80.0), Some(40.0));
        assert_eq!(top(250.0, 20.0), Some(10.0));
        assert_eq!(top(80.0, 250.0), None);
    }

    /// The material says what a brush stops. One with different faces is a wall.
    #[test]
    fn materials_are_read() {
        let mixed = RAMP.replacen("editor_clip", "editor_nolight", 1);
        assert_eq!(read(&mixed).solids[0].surface, Surface::Wall);
        let glass = RAMP.replace("editor_clip", "editor_fullclip");
        assert_eq!(read(&glass).solids[0].surface, Surface::Glass);
        let shots = RAMP.replace("editor_clip", "editor_weaponclip");
        assert_eq!(read(&shots).solids[0].surface, Surface::ShotClip);
    }

    /// Spawn points have a direction and teams, and missing values are zero.
    #[test]
    fn spawn_points_are_read() {
        let layout = read(
            "reflex map version 8\nglobal\n\tentity\n\t\ttype PlayerSpawn\n\
             \t\tVector3 position 10.0 20.0 30.0\n\t\tVector3 angles 90.0 0.0 0.0\n\
             \t\tBool8 teamB 0\n\tentity\n\t\ttype PlayerSpawn\n\t\tBool8 TeamA 0\n\
             \t\t// a note\n\tentity\n\t\ttype PlayerSpawn\n\
             \tentity\n\t\ttype CameraPath\n\tentity\n\t\ttype WorldSpawn\n",
        );
        let places = layout.places.iter();
        let found: Vec<_> = places
            .map(|place| (place.area.position, place.teams.0))
            .collect();
        let origin = Point::default();
        let first = Point::new(30.0, 10.0, 20.0);
        assert_eq!(found, [(first, 0b01), (origin, 0b10), (origin, 0b11)]);
        let front = Point::new(1.0, 0.0, 0.0);
        let front = layout.places[0].area.rotation.apply(front);
        assert!((front - Point::new(0.0, 1.0, 0.0)).length() < 1e-9);
        assert_eq!(layout.left_out.len(), 1);
    }

    /// A note after the start of a block changes nothing. One before it hides the block, without
    /// changing the one above. So does anything that is not in `global`.
    #[test]
    fn blocks_can_be_hidden() {
        let layout = read(
            "reflex map version 8\nprefab box\n\tentity\n\t\ttype PlayerSpawn\nglobal\n\
             \tentity //a\n\t\ttype PlayerSpawn\n\t\tVector3 position 1.0 2.0 3.0\n\
             \t//entity //b\n\t\ttype PlayerSpawn\n\t\tVector3 position 4.0 5.0 6.0\n",
        );
        let places: Vec<_> = layout.places.iter().map(|it| it.area.position).collect();
        assert_eq!(places, [Point::new(3.0, 1.0, 2.0)]);
    }

    /// Broken brushes are left out, and lines outside of any block are ignored.
    #[test]
    fn broken_brushes_are_left_out() {
        let many = "0.0 0.0 0.0\n".repeat(10_000);
        for corners in ["", "1.0 2.0\n", "a b c\n1 2 3\n1 2 3\n1 2 3\n", &many] {
            let layout = read(&format!(
                "1 2 3\nglobal\n\tbrush\n\t\tvertices\n{}\t\tfaces\n\t\t\t0 1 2\n",
                corners.replace('\n', "\n\t\t\t")
            ));
            assert_eq!(layout.solids, [], "{corners}");
            assert_eq!(layout.left_out.len(), 1, "{corners}");
        }
        assert_eq!(read(""), Layout::default());
        assert_eq!(read("faces\nvertices\n"), Layout::default());
    }
}
