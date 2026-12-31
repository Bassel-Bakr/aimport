//! Reads Reflex maps (docs/kovaaks-sce-format.md, section 5). Their axes are to
//! the right, up and forward.

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use std::collections::BTreeMap;

use crate::common::teams::Teams;
use crate::common::waypoints::{Path, Route, Stop};
use crate::map::json::UNKNOWN;
use crate::map::read::{Layout, Place};
use crate::map::shells::Side;
use contracts::scenario::map::{Area, Effect, Harm, Passage, Zone};
use geometry::GEOMETRY;
use geometry::mesh::{Part, Placement};
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::{Point, Rotation, bounds};
use physics::obstacles::{Filling, made_scale};
use support::settings::parse_signed;

/// Reason for objects that nobody sees themselves.
const LIGHT: &str = "it only changes the light or the sky";

/// Reason for brushes without enough usable corners.
const NO_CORNERS: &str = "it does not have between 4 and 32 usable corners";

/// Reason for brushes whose corners the game cannot work out.
const NO_SIZE: &str = "it has no length along an axis, and is no box";

/// Reason for brushes that kill nobody, although their material says so.
const DEADLY: &str =
    "it would kill who touches it, but the game leaves it out, because it is no box";

/// Reason for movers without a brush.
const NO_ZONE: &str = "it does nothing, because there is no block behind it that says where it is";

/// Reason for movers with a brush that is no box.
const NO_BOX: &str = "it does nothing, because its block is no box";

/// Reason for movers without a place to which they lead.
const NO_TARGET: &str = "it does nothing, because the map does not have its target";

/// What a place is that paths lead to.
pub(crate) const MARKER: &str = "Target";

/// What a place is where characters appear.
pub(crate) const SPAWN: &str = "PlayerSpawn";

/// What moves characters to a marker.
const GATE: &str = "Teleporter";

/// What throws characters up to a marker.
const PAD: &str = "JumpPad";

/// What moves characters.
pub(crate) const MOVERS: [&str; 2] = [GATE, PAD];

/// The edges of a box along each of its axes, by the numbers of the corners where they start and end (0x1411161a0).
const EDGES: [[[usize; 2]; 4]; 3] = [
    [[2, 3], [1, 0], [6, 7], [5, 4]],
    [[3, 0], [2, 1], [7, 4], [6, 5]],
    [[7, 3], [4, 0], [5, 1], [6, 2]],
];

/// The number of the corners of a box.
const CORNERS: usize = 8;

/// The number of the faces of a box.
const FACES: usize = 6;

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
    /// How far it looks up, in degrees. The game takes the last of the three angles for that (0x141119d10).
    pub(crate) pitch: f64,
    /// The teams that may use it.
    pub(crate) teams: Teams,
    /// Its name, by which a path finds it.
    pub(crate) name: String,
    /// The names of the markers along which bots from here go, with commas between them.
    pub(crate) path: String,
    /// Whether they go back to the first marker after the last one.
    pub(crate) looping: bool,
    /// The name of the marker to which it moves characters.
    target: String,
}

/// Where the box of a brush is.
#[derive(Debug, Clone, Copy)]
struct Frame {
    /// Its middle.
    position: Point,
    /// How it is turned.
    rotation: Rotation,
    /// How long its sides are.
    size: Point,
}

impl Frame {
    /// Returns the box of a block in a map with a scale of 0. It has no size then, and no turn, because its edges have no length (0x14094ba30).
    fn empty() -> Self {
        Self {
            position: Point::default(),
            rotation: Rotation::default(),
            size: Point::default(),
        }
    }

    /// Returns it with the least size of a body, which it has from its corner on (0x142e731e0).
    fn least(self) -> Self {
        let length = KOVAAKS.play.least_scale * KOVAAKS.file_json.length;
        let size = Point::new(length, length, length);
        Self {
            position: self.position + size * 0.5,
            size,
            ..self
        }
    }

    /// Returns a solid that fills the box.
    fn solid(self, surface: Surface) -> Solid {
        Solid {
            shape: Shape::Box,
            position: self.position,
            rotation: self.rotation,
            size: self.size,
            surface,
        }
    }

    /// Returns a zone that fills the box.
    fn zone(self, effect: Effect) -> Zone {
        Zone {
            position: self.position,
            rotation: self.rotation,
            size: self.size,
            effect,
        }
    }
}

/// Returns where spawn points and markers without a position are, before the scale of their map. Older
/// versions of the game put them below the others (docs/porting-followup.md, C-093).
pub(crate) fn unplaced(version: &str, scale: f64) -> Point {
    let numbers = &KOVAAKS.map_reflex;
    let is_old = release(version) <= f64::from(numbers.old_version as f32) && scale != 0.0;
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
    let number = starts.filter_map(parse_signed).next();
    f64::from(number.unwrap_or_default() as f32)
}

/// Reads the blocks of a map with this scale. Those before `global` do not count, and unknown lines have no effect. Objects
/// without a position are at `unplaced`. The next brush behind an object that moves characters is its zone, unless there is another object
/// between them (0x1411187a0 and 0x141118900).
pub(crate) fn read(text: &str, unplaced: Point, scale: f64) -> Layout {
    let blocks = blocks(text);
    let markers = markers(&blocks, unplaced);
    let stops = stops(&blocks, unplaced);
    let mut layout = Layout::default();
    let mut mover: Option<Entity> = None;
    for block in blocks {
        match block {
            Block::Brush(brush) => brush.add_to(mover.take(), &stops, scale, &mut layout),
            Block::Entity(entity) => {
                let is_mover = MOVERS.contains(&entity.kind.as_str());
                let (next, other) = if is_mover {
                    (Some(entity), None)
                } else {
                    (None, Some(entity))
                };
                if let Some(idle) = std::mem::replace(&mut mover, next) {
                    layout.leave_out(&idle.kind, NO_ZONE);
                }
                if let Some(other) = other {
                    other.add_to((&markers, &stops), unplaced, &mut layout);
                }
            }
            Block::Hidden => {}
        }
    }
    if let Some(idle) = mover {
        layout.leave_out(&idle.kind, NO_ZONE);
    }
    layout
}

/// Returns the blocks after `global`, which never ends. A block ends with the first line that is not deeper
/// than two tabs.
fn blocks(text: &str) -> Vec<Block> {
    let mut blocks: Vec<Block> = Vec::new();
    let mut words = Vec::new();
    let lines = text.split(['\n', '\r']).filter(|line| !line.is_empty());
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

/// Tells whether a value switches something on (0x14149eb70 and 0x14157e8d0).
fn is_on(value: &str) -> bool {
    let is_word = ["1", "t", "true", "yes", "on"]
        .iter()
        .any(|word| word.eq_ignore_ascii_case(value));
    is_word || parse_signed(value).is_some_and(|number| number.trunc() != 0.0)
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

/// Returns all markers of a map with their names, in its order. No bot waits at them.
fn stops(blocks: &[Block], unplaced: Point) -> Vec<(String, Stop)> {
    let markers = blocks.iter().filter_map(|block| match block {
        Block::Entity(entity) if entity.kind == MARKER => Some((
            entity.name.clone(),
            Stop {
                place: entity.place(unplaced),
                wait: [0.0; 2],
            },
        )),
        _ => None,
    });
    markers.collect()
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

/// What such a brush does to who touches it.
const KILLS: Harm = Harm {
    damage: f64::INFINITY,
    pause: 0.0,
    spares_player: false,
};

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

    /// Returns the box that the corners make in a map with this scale, if all edges along each of its axes are the same. The game tells by the
    /// order of the corners in the file which edges these are (0x1411161a0 and 0x1411166e0). Edges without a length have no direction that a comparison could refuse, and a box with such an axis has
    /// no turn (0x14094ba30).
    fn frame(&self, scale: f64) -> Option<Frame> {
        let is_closed = self.faces.len() == FACES && self.faces.iter().all(|face| face.len() == 4);
        let corners: Vec<_> = self.corners.iter().copied().collect::<Option<_>>()?;
        if !is_closed || corners.len() != CORNERS {
            return None;
        }
        if scale == 0.0 {
            return Some(Frame::empty());
        }
        let place = |index: usize| {
            let corner: Point = corners[index] * scale;
            Point::from(corner.axes().map(|axis| f64::from(axis as f32)))
        };
        let near = KOVAAKS.map_reflex.same_edges;
        let [ahead, right, up] = EDGES.map(|edges| {
            let [first, others @ ..] = edges.map(|[from, to]| place(to) - place(from));
            let is_same = |other: &Point| {
                let is_flat = first.length() == 0.0 || other.length() == 0.0;
                let turned = first.unit().dot(other.unit()) - 1.0;
                (first.length() - other.length()).abs() <= near && (is_flat || turned.abs() <= near)
            };
            others.iter().all(is_same).then_some(first)
        });
        let [ahead, right, up] = [ahead?, right?, up?];
        let is_mirrored = ahead.cross(right).dot(up) < 0.0;
        let axes = [ahead, right, if is_mirrored { up * -1.0 } else { up }];
        let sum = corners.iter().fold(Point::default(), |sum, it| sum + *it);
        Some(Frame {
            position: sum * (1.0 / corners.len() as f64),
            rotation: if axes.iter().any(|axis| axis.length() == 0.0) {
                Rotation::default()
            } else {
                Rotation::from_axes(axes.map(|axis| axis.unit()))
            },
            size: Point::from(axes.map(|axis| axis.length() / scale)),
        })
    }

    /// Adds the brush to a map with this scale: a zone that kills, the zone of an object that moves characters, which stops nothing, or a solid.
    fn add_to(
        mut self,
        mover: Option<Entity>,
        stops: &[(String, Stop)],
        scale: f64,
        layout: &mut Layout,
    ) {
        let frame = self.frame(scale);
        if self.is_deadly {
            match frame {
                Some(frame) => layout.add_zone(frame.zone(Effect::Hurt(KILLS))),
                None => layout.leave_out("brush", DEADLY),
            }
            return;
        }
        if let Some(mover) = mover {
            self.surface = Some(Surface::Scenery);
            match (frame, mover.effect(stops)) {
                (Some(frame), Some(effect)) => layout.add_zone(frame.zone(effect)),
                (None, _) => layout.leave_out(&mover.kind, NO_BOX),
                (_, None) => layout.leave_out(&mover.kind, NO_TARGET),
            }
        }
        if scale == 0.0 {
            return self.add_least(frame, layout);
        }
        let (mut origin, (mut sides, names)) = (self.origin(scale), self.triangles());
        if frame.is_none() {
            let is_flat = origin.scale.axes().map(|scale| scale as f32 == 0.0);
            if is_flat.contains(&true) {
                return self.add_void(is_flat, layout);
            }
            match made_scale(origin.scale) {
                Some(made) if made != origin.scale => {
                    let shares = Point::from(origin.scale.axes().map(f64::recip)).scaled(made);
                    let low = origin.position * scale.recip();
                    let corners = sides.iter_mut().flatten();
                    corners.for_each(|corner| *corner = low + (*corner - low).scaled(shares));
                    origin.scale = made;
                }
                Some(_) => {}
                None => self.surface = Some(Surface::Scenery),
            }
        }
        match self.solids() {
            Some(solids) => {
                let first = layout.solids.len();
                layout.solids.extend(solids);
                layout.sink(first);
                layout.fill(
                    first,
                    if frame.is_some() {
                        Filling::Full
                    } else {
                        Filling::Closed
                    },
                );
                if frame.is_none() && layout.solids.len() > first {
                    layout.statics.push(first..layout.solids.len());
                    layout.cover(first, sides);
                    layout.names.insert(first, names);
                    layout.origins.insert(first, origin);
                }
            }
            None => layout.leave_out("brush", NO_CORNERS),
        }
    }

    /// Leaves the brush out, because the game divides its corners by its length, which is nothing along some axes, so that they are no numbers there
    /// (0x141118900). What stops something still has a body.
    fn add_void(self, is_flat: [bool; 3], layout: &mut Layout) {
        if self.surface != Some(Surface::Scenery) {
            let corners: Vec<_> = self.corners.iter().flatten().copied().collect();
            let (low, high) = bounds(&corners);
            let end = |end: Point| {
                Point::from(std::array::from_fn(|axis| {
                    if is_flat[axis] {
                        f64::NAN
                    } else {
                        end.axes()[axis]
                    }
                }))
            };
            let place = layout.take_place();
            layout.voids.push((place, [end(low), end(high)]));
        }
        layout.leave_out("brush", NO_SIZE);
    }

    /// Adds the brush to a map with a scale of 0. If it is no box there, its corners are no numbers (0x141118900).
    fn add_least(self, frame: Option<Frame>, layout: &mut Layout) {
        let Some(frame) = frame else {
            return self.add_void([true; 3], layout);
        };
        let first = layout.solids.len();
        layout
            .solids
            .extend([frame.least().solid(self.surface.unwrap_or(Surface::Wall))]);
        layout.sink(first);
        layout.fill(first, Filling::Full);
    }

    /// Returns where its mesh is in a map with this scale. The game makes it as large as that of a cube, and stretches the block instead
    /// (0x141118900).
    fn origin(&self, scale: f64) -> Placement {
        let corners: Vec<_> = self.corners.iter().flatten().copied().collect();
        let (low, high) = bounds(&corners);
        Placement {
            position: low * scale,
            rotation: Rotation::default(),
            scale: (high - low) * (scale / KOVAAKS.file_json.length),
        }
    }

    /// Returns the triangles of the faces that the game reads, which are all that somebody meets of a brush that is no cube. Seen from outside,
    /// their corners turn to the left on paper. Each of these has a number, and none is one with a corner of another face (0x141118900).
    fn triangles(&self) -> (Vec<Side>, Vec<Vec<usize>>) {
        let corner = |index: &usize| self.corners.get(*index).copied().flatten();
        let faces = self
            .faces
            .iter()
            .filter_map(|face| face.iter().map(corner).collect::<Option<Side>>());
        let mut count = 0;
        let all = faces.flat_map(|face| {
            let first = count;
            count += face.len();
            (2..face.len()).map(move |last| {
                let own = [0, last - 1, last];
                (
                    own.map(|index| face[index]).to_vec(),
                    own.map(|index| first + index).to_vec(),
                )
            })
        });
        all.unzip()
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
            pitch: 0.0,
            teams: Teams(0b11),
            name: String::new(),
            path: String::new(),
            looping: false,
            target: String::new(),
        }
    }

    /// Reads a line. The one with the kind starts the object anew, so what stands before it has no effect, but one with an unknown kind leaves an object as it is that has
    /// begun already (0x141118160). Words count in any case.
    fn read(&mut self, words: &[&str]) {
        let is = |word: &str, wanted: &str| word.eq_ignore_ascii_case(wanted);
        match words {
            [word, kind] if is(word, "type") => {
                let all = [SPAWN, MARKER, GATE, PAD];
                let known = all.into_iter().find(|known| is(kind, known));
                if known.is_none() && all.contains(&self.kind.as_str()) {
                    return;
                }
                let kind = known.unwrap_or(kind);
                *self = Self {
                    kind: kind.to_owned(),
                    ..Self::new()
                };
            }
            _ if self.kind.is_empty() => {}
            [word, key, axes @ ..] if is(word, "Vector3") => self.read_axes(key, axes),
            [word, key, value] if is(word, "Bool8") => self.read_switch(key, is_on(value)),
            [word, key, words @ ..] if is(word, "String32") => self.read_text(key, words.join(" ")),
            _ => {}
        }
    }

    /// Reads a setting with three numbers. A position without them is the middle of the map.
    fn read_axes(&mut self, key: &str, axes: &[&str]) {
        if key.eq_ignore_ascii_case("position") {
            self.position = Some(point(axes).unwrap_or_default());
        } else if let (true, [yaw, _, pitch]) = (key.eq_ignore_ascii_case("angles"), axes) {
            [self.yaw, self.pitch] =
                [yaw, pitch].map(|angle| parse_signed(angle).unwrap_or_default());
        }
    }

    /// Reads a setting that is on or off.
    fn read_switch(&mut self, key: &str, is_on: bool) {
        let team = ["teamA", "teamB"]
            .iter()
            .position(|team| team.eq_ignore_ascii_case(key));
        if let Some(team) = team {
            self.teams.0 = self.teams.0 & !(1 << team) | u32::from(is_on) << team;
        } else if key.eq_ignore_ascii_case("loopingPath") {
            self.looping = is_on;
        }
    }

    /// Reads a setting with a text.
    fn read_text(&mut self, key: &str, text: String) {
        let own = [
            ("name", &mut self.name),
            ("path", &mut self.path),
            ("target", &mut self.target),
        ];
        let mut own = own.into_iter();
        if let Some((_, own)) = own.find(|(own, _)| own.eq_ignore_ascii_case(key)) {
            *own = text;
        }
    }

    /// Returns what an object that moves characters does in a map with these markers, if it has the one to which it leads. The first one with
    /// its name counts, also if both have none (0x141115c10 and 0x14111d550).
    fn effect(&self, stops: &[(String, Stop)]) -> Option<Effect> {
        let mut stops = stops.iter();
        let (_, stop) = stops.find(|(name, _)| name.eq_ignore_ascii_case(&self.target))?;
        Some(if self.kind == PAD {
            Effect::Throw(stop.place)
        } else {
            Effect::Move(Passage {
                place: stop.place,
                rise: 1.0,
                rotation: Rotation::default(),
                delay: 0.0,
            })
        })
    }

    /// Returns where it is. One without a position is at `unplaced`.
    pub(crate) fn place(&self, unplaced: Point) -> Point {
        self.position.unwrap_or(unplaced)
    }

    /// Adds the object to a map with these markers, if it is a spawn point.
    fn add_to(
        self,
        (markers, stops): (&BTreeMap<String, Point>, &[(String, Stop)]),
        unplaced: Point,
        layout: &mut Layout,
    ) {
        let reason = match self.kind.as_str() {
            "WorldSpawn" => return,
            SPAWN => {
                let path = Path::along(&self.path, self.looping, |name| markers.get(name).copied());
                layout.places.push(Place {
                    area: Area {
                        position: self.place(unplaced),
                        rotation: Rotation::from_degrees(0.0, self.pitch, self.yaw),
                        ..Area::default()
                    },
                    teams: self.teams,
                    characters: String::new(),
                    path,
                    route: Route::along(&self.path, self.looping, stops),
                    is_volume: false,
                    extent: Point::default(),
                });
                return;
            }
            "CameraPath" => "it only moves a camera for spectators",
            "Effect" => LIGHT,
            MARKER => "it only marks where other objects lead to",
            _ => UNKNOWN,
        };
        layout.leave_out(&self.kind, reason);
    }
}
