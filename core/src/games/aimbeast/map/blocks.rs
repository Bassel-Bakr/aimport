//! Builds solids from the blocks of the map editor.
//!
//! The size and origin of each block are measured in the game's own meshes. Only
//! boxes can be invisible, so other invisible shapes become hollow shells of
//! thin boxes. Visible shapes without a block of their own are tiled with
//! triangular ones, which is exact.

use std::collections::BTreeMap;
use std::f64::consts::SQRT_2;
use std::sync::LazyLock;

use super::meshes::parts;
use crate::model::mesh::Placement;
use crate::model::solid::{Shape, Solid, Surface};
use crate::model::space::{Face, Point, Rotation, bounds, hull};

/// Thickness in centimetres of the sides of a shell.
const PLATE: f64 = 2.0;

/// Difference in centimetres that does not matter.
const TINY: f64 = 0.5;

/// Share of a length that does not matter.
const TINY_SHARE: f64 = 2e-3;

/// Highest strip in centimetres of a shell's side. No character fits through
/// the gaps that are left where strips meet a slope.
const STRIP: f64 = 50.0;

/// Fewest and most strips of a shell's side.
const STRIPS: [f64; 2] = [3.0, 40.0];

/// Widths of the boxes that fill the tip of an invisible cone, as shares of its own. The sides leave
/// a hole there that is smaller than the first one.
const TIP: [f64; 7] = [0.32, 0.16, 0.08, 0.04, 0.02, 0.01, 0.005];

/// Share of the width that is empty in the game's round wall.
pub(super) const HOLE: f64 = 0.75;

/// A kind of blocks, with the box around its mesh in centimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Kind {
    /// Name in the game.
    pub name: &'static str,
    /// Corner with the lowest distances.
    low: [f64; 3],
    /// Corner with the highest distances.
    high: [f64; 3],
}

impl Kind {
    /// Builds a kind from the corners of its box.
    pub const fn new(name: &'static str, low: [f64; 3], high: [f64; 3]) -> Self {
        Self { name, low, high }
    }

    /// Builds a kind whose box is this long, and goes forward and to the left
    /// from its origin.
    pub const fn corner(name: &'static str, length: f64) -> Self {
        Self {
            name,
            low: [0.0, -length, 0.0],
            high: [length, 0.0, 100.0],
        }
    }

    /// Builds a kind whose origin is in the middle of its base.
    const fn round(name: &'static str, bottom: f64) -> Self {
        Self {
            name,
            low: [-100.0, -100.0, bottom],
            high: [100.0, 100.0, 100.0],
        }
    }

    /// Places a block so that it fills a turned box.
    pub fn fill(self, middle: Point, rotation: Rotation, size: Point) -> Block {
        let [low, high] = [self.low, self.high].map(Point::from);
        let share = |axis: usize| size.axes()[axis] / (high - low).axes()[axis];
        let scale = Point::from([0, 1, 2].map(share));
        let own_middle = ((low + high) * 0.5).scaled(scale);
        Block {
            kind: self.name,
            position: middle - rotation.apply(own_middle),
            rotation,
            scale,
        }
    }

    /// Returns the lowest and the highest corner.
    pub fn ends(self) -> [Point; 2] {
        [self.low, self.high].map(Point::from)
    }

    /// Returns the middle and the size of the box that a block of this kind fills.
    pub fn filled(self, place: &Placement) -> (Point, Point) {
        let [low, high] = [self.low, self.high].map(Point::from);
        let own_middle = ((low + high) * 0.5).scaled(place.scale);
        let middle = place.position + place.rotation.apply(own_middle);
        (middle, (high - low).scaled(place.scale))
    }

    /// Returns the box that a block of this kind fills.
    pub fn solid(self, block: &Block) -> Solid {
        let (position, size) = self.filled(&Placement {
            position: block.position,
            rotation: block.rotation,
            scale: block.scale,
        });
        Solid {
            shape: Shape::Box,
            position,
            rotation: block.rotation,
            size,
            surface: Surface::CharacterClip,
        }
    }
}

/// A box.
const CUBE: Kind = Kind::corner("SM_Cube_1x1", 100.0);

/// A box that nobody sees, and that shots pass.
pub(super) const INVISIBLE: Kind = Kind::corner("Invisible_Block", 100.0);

/// Half a box, which is cut upright between two corners. The right angle is at
/// the origin.
const WEDGE: Kind = Kind::corner("SM_Angle_1x1_A", 100.0);

/// A quarter of a cone, with its axis at the origin.
const QUARTER_CONE: Kind = Kind::corner("SM_Angle_1x1_D", 100.0);

/// A quarter of a pillar, with its axis at the origin.
const QUARTER: Kind = Kind::corner("SM_Platform_2x2_R_Out", 200.0);

/// What such a quarter leaves of a box, with the full corner at the origin.
const COVE: Kind = Kind::corner("SM_Platform_2x2_R_In", 200.0);

/// A pillar.
const CYLINDER: Kind = Kind::round("SM_Cylinder_2x2", 0.0);

/// A round wall.
const TUBE: Kind = Kind::round("SM_Tube_2x2", 0.0);

/// A ball.
const BALL: Kind = Kind::round("SM_Sphere_2x2", -100.0);

/// All kinds that are built here.
const KINDS: [Kind; 9] = [
    CUBE,
    INVISIBLE,
    WEDGE,
    QUARTER_CONE,
    QUARTER,
    COVE,
    CYLINDER,
    TUBE,
    BALL,
];

/// The corners of the mesh of each kind.
static CORNERS: LazyLock<BTreeMap<&str, Vec<Point>>> =
    LazyLock::new(|| KINDS.map(|kind| (kind.name, corners(kind.name))).into());

/// Returns the corners of the mesh of a block.
fn corners(kind: &str) -> Vec<Point> {
    let mesh = Placement {
        position: Point::default(),
        rotation: Rotation::default(),
        scale: Point::new(1.0, 1.0, 1.0),
    };
    let parts = parts(kind).into_iter().flatten();
    let corners = parts.flat_map(|part| part.place(&mesh, Surface::Wall).bodies().concat());
    corners.collect()
}

/// A block in a map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Block {
    /// Name of its kind.
    pub kind: &'static str,
    /// Where its origin is.
    pub position: Point,
    /// How it is turned.
    pub rotation: Rotation,
    /// How much longer than its mesh it is in each direction.
    pub scale: Point,
}

impl Block {
    /// Returns the height of its lowest corner.
    pub fn lowest(&self) -> f64 {
        let corners = CORNERS.get(self.kind).into_iter().flatten();
        let heights = corners.map(|it| self.rotation.apply(it.scaled(self.scale)).z);
        self.position.z + heights.fold(f64::INFINITY, f64::min)
    }
}

/// Builds a solid. What nobody sees gets invisible blocks.
pub(super) fn build(solid: &Solid) -> Vec<Block> {
    if solid.surface != Surface::Wall {
        return build_invisible(solid);
    }
    let Solid {
        position,
        rotation,
        size,
        ..
    } = *solid;
    match solid.shape {
        Shape::Box => vec![CUBE.fill(position, rotation, size)],
        Shape::Cylinder => vec![CYLINDER.fill(position, rotation, size)],
        Shape::Ball => vec![BALL.fill(position, rotation, size)],
        Shape::Tube(hole) if hole <= HOLE => rings(solid, hole),
        Shape::Tube(_) => slabs(solid, CUBE),
        Shape::Cone => (0..4).map(|turn| quarter_cone(solid, turn)).collect(),
        Shape::Quarter => vec![turned(solid, QUARTER)],
        Shape::Cove => vec![turned(solid, COVE)],
        Shape::Convex(_) => {
            let bodies = solid.bodies().into_iter();
            bodies.flat_map(|corners| tiled(&hull(&corners))).collect()
        }
    }
}

/// Builds a solid from invisible boxes.
fn build_invisible(solid: &Solid) -> Vec<Block> {
    match solid.shape {
        Shape::Box => vec![INVISIBLE.fill(solid.position, solid.rotation, solid.size)],
        Shape::Tube(_) => slabs(solid, INVISIBLE),
        _ => {
            let bodies = solid.bodies().into_iter();
            bodies.flat_map(|corners| boxed(&hull(&corners))).collect()
        }
    }
}

/// Returns what is left of an invisible block around a hole: at most a box on each side. The hole
/// in a turned block is as large as the box around it along the sides of the block.
pub(super) fn cut(block: &Block, hole: &Solid) -> Vec<Block> {
    let solid = INVISIBLE.solid(block);
    let back = solid.rotation.inverse();
    let corners = hole.bodies().concat().into_iter();
    let corners: Vec<_> = corners.map(|it| back.apply(it - solid.position)).collect();
    let (low, high) = bounds(&corners);
    let [low, high] = [low, high].map(Point::axes);
    let [mut from, mut to] = [-0.5, 0.5].map(|side| (solid.size * side).axes());
    if (0..3).any(|axis| low[axis] >= to[axis] || high[axis] <= from[axis]) {
        return vec![*block];
    }
    let mut left = Vec::new();
    for axis in 0..3 {
        let [mut end, mut start] = [to, from];
        end[axis] = low[axis];
        start[axis] = high[axis];
        left.extend((from[axis] < low[axis]).then_some([from, end]));
        left.extend((high[axis] < to[axis]).then_some([start, to]));
        from[axis] = from[axis].max(low[axis]);
        to[axis] = to[axis].min(high[axis]);
    }
    let parts = left.into_iter().map(|ends| ends.map(Point::from));
    let parts = parts.map(|[from, to]| {
        let middle = solid.position + solid.rotation.apply((from + to) * 0.5);
        INVISIBLE.fill(middle, solid.rotation, to - from)
    });
    parts.collect()
}

/// Fills the tip of an invisible cone, where its sides leave a hole, with boxes from its base up to
/// its sides. Other solids have none.
pub(super) fn tip(solid: &Solid) -> impl Iterator<Item = Block> {
    let widths = TIP.into_iter().filter(|width| {
        let is_hollow = matches!(solid.surface, Surface::Glass | Surface::CharacterClip);
        is_hollow && solid.shape == Shape::Cone && width * solid.size.x.min(solid.size.y) > TINY
    });
    widths.map(|width| {
        let height = 1.0 - SQRT_2 * width;
        let middle = solid.place(Point::new(0.0, 0.0, (height - 1.0) / 2.0));
        let size = solid.size.scaled(Point::new(width, width, height));
        INVISIBLE.fill(middle, solid.rotation, size)
    })
}

/// Builds a round wall from walls in each other, because the share of the width
/// that is empty in a block cannot change.
fn rings(solid: &Solid, hole: f64) -> Vec<Block> {
    let hole = hole.max(0.05);
    let mut widths = vec![1.0];
    while let Some(width) = widths
        .last()
        .filter(|width| *width * HOLE > hole + TINY_SHARE)
    {
        widths.push((width * HOLE).max(hole / HOLE));
    }
    let widths = widths.into_iter().map(|width| {
        let size = solid.size.scaled(Point::new(width, width, 1.0));
        TUBE.fill(solid.position, solid.rotation, size)
    });
    widths.collect()
}

/// Builds a round wall from a flat box for each part of the circle. They overlap
/// at the outside.
fn slabs(solid: &Solid, kind: Kind) -> Vec<Block> {
    let bodies = solid.bodies().into_iter();
    let boxes = bodies.filter_map(|corners| smallest_box(&hull(&corners), &corners));
    let boxes = boxes.map(|(middle, rotation, size)| kind.fill(middle, rotation, size));
    boxes.collect()
}

/// Finds the smallest box around a body that has a side of the body, as its
/// middle, turn and size.
fn smallest_box(faces: &[Face], corners: &[Point]) -> Option<(Point, Rotation, Point)> {
    let turns = faces.iter().flat_map(|face| {
        let next = face.corners.iter().cycle().skip(1);
        let edges = face.corners.iter().zip(next);
        edges.map(|(from, to)| along(*to - *from, face.normal))
    });
    let boxes = turns.map(|rotation| {
        let ends = rotation.axes().map(|axis| {
            let distances = corners.iter().map(|corner| corner.dot(axis));
            let low = distances.clone().fold(f64::INFINITY, f64::min);
            (low, distances.fold(f64::NEG_INFINITY, f64::max))
        });
        let middle = Point::from(ends.map(|(low, high)| f64::midpoint(low, high)));
        let size = Point::from(ends.map(|(low, high)| high - low));
        (rotation.apply(middle), rotation, size)
    });
    let volume = |size: Point| size.axes().iter().product::<f64>();
    boxes.min_by(|a, b| volume(a.2).total_cmp(&volume(b.2)))
}

/// Returns the turn of a box with its length along a step and its top along a
/// normal, which must be at right angles to the step.
fn along(step: Point, normal: Point) -> Rotation {
    let x = (step - normal * step.dot(normal)).unit();
    Rotation::from_axes([x, normal.cross(x), normal])
}

/// Returns a turn about the axis up by some quarters of a circle, after which
/// the solid is turned.
fn quarter_turn(solid: &Solid, turns: u8) -> Rotation {
    let turn = Rotation::from_degrees(0.0, 0.0, 90.0 * f64::from(turns));
    solid.rotation.after(turn)
}

/// Returns the size of a box after a quarter turn about the axis up.
fn sideways(size: Point) -> Point {
    Point::new(size.y, size.x, size.z)
}

/// Builds a solid that has its full corner where the block has it after a
/// quarter turn.
fn turned(solid: &Solid, kind: Kind) -> Block {
    kind.fill(solid.position, quarter_turn(solid, 1), sideways(solid.size))
}

/// Builds one quarter of a cone.
fn quarter_cone(solid: &Solid, turns: u8) -> Block {
    let rotation = quarter_turn(solid, turns);
    let size = if turns.is_multiple_of(2) {
        solid.size
    } else {
        sideways(solid.size)
    };
    let size = size.scaled(Point::new(0.5, 0.5, 1.0));
    let middle = Point::new(size.x / 2.0, -size.y / 2.0, 0.0);
    let middle = solid.position + rotation.apply(middle);
    QUARTER_CONE.fill(middle, rotation, size)
}

/// Builds a visible body. One with the same outline everywhere gets full blocks,
/// and others are a shell.
fn tiled(faces: &[Face]) -> Vec<Block> {
    let ends = faces
        .iter()
        .filter_map(|face| Some((face, length_behind(face, faces)?)));
    let full = ends.map(|(face, depth)| tiles(face, depth));
    let full = full.min_by_key(Vec::len);
    full.unwrap_or_else(|| shell(faces, tiles))
}

/// Builds an invisible body, which is a shell unless it is a box.
fn boxed(faces: &[Face]) -> Vec<Block> {
    let mut boxes = faces.iter().filter_map(|face| {
        let depth = length_behind(face, faces)?;
        rectangle(face, depth, INVISIBLE)
    });
    match boxes.next() {
        Some(block) => vec![block],
        None => shell(faces, strips),
    }
}

/// Builds a thin plate for each side of a body.
fn shell(faces: &[Face], plate: impl Fn(&Face, f64) -> Vec<Block>) -> Vec<Block> {
    let plates = faces.iter().flat_map(|face| {
        let corners = faces.iter().flat_map(|other| &other.corners);
        let depths = corners.map(|corner| face.distance - corner.dot(face.normal));
        let depth = depths.fold(0.0, f64::max);
        plate(face, depth.clamp(TINY, PLATE))
    });
    plates.collect()
}

/// Returns how long a body is behind a side, if its outline is the same
/// everywhere behind it. Then it has one more side for each edge of this one. A pillar can have
/// equal sides opposite to each other too, but it is wider between them.
fn length_behind(face: &Face, faces: &[Face]) -> Option<f64> {
    if faces.len() != face.corners.len() + 2 {
        return None;
    }
    let is_opposite = |other: &&Face| {
        other.normal.dot(face.normal) < -0.999_99 && other.corners.len() == face.corners.len()
    };
    let end = faces.iter().find(is_opposite)?;
    let depth = face.distance + end.distance;
    let has_end = |corner: &Point| {
        let other = *corner - face.normal * depth;
        end.corners
            .iter()
            .any(|corner| is_near(*corner, other, depth))
    };
    (depth > TINY && face.corners.iter().all(has_end)).then_some(depth)
}

/// Tells whether two points are so near that the difference does not matter for
/// something of a length.
fn is_near(one: Point, other: Point, length: f64) -> bool {
    (one - other).length() <= TINY + length * TINY_SHARE
}

/// Builds one block behind a side, if that is a rectangle.
fn rectangle(face: &Face, depth: f64, kind: Kind) -> Option<Block> {
    let [a, b, c, d] = face.corners.as_slice().try_into().ok()?;
    let [length, width] = [b - a, d - a].map(Point::length);
    let diagonals = [c - a, d - b].map(Point::length);
    let is_square = is_near(a + c, b + d, length + width)
        && (diagonals[0] - diagonals[1]).abs() <= TINY + (length + width) * TINY_SHARE;
    let middle = (a + b + c + d) * 0.25 - face.normal * (depth / 2.0);
    let size = Point::new(length, width, depth);
    is_square.then(|| kind.fill(middle, along(b - a, face.normal), size))
}

/// Builds visible blocks behind a side. One that is no rectangle is cut into
/// triangles.
fn tiles(face: &Face, depth: f64) -> Vec<Block> {
    if let Some(block) = rectangle(face, depth, CUBE) {
        return vec![block];
    }
    let first = face.corners[0];
    let others = face.corners[1..].windows(2);
    others
        .flat_map(|pair| triangle([first, pair[0], pair[1]], face.normal, depth))
        .collect()
}

/// Builds a triangle from one or two that have a right angle.
fn triangle(corners: [Point; 3], normal: Point, depth: f64) -> Vec<Block> {
    let [a, b, c] = corners;
    let turns = [[a, b, c], [b, c, a], [c, a, b]];
    let longest = turns.into_iter().max_by(|one, other| {
        let [one, other] = [one, other].map(|[_, from, to]| (*to - *from).length());
        one.total_cmp(&other)
    });
    let [tip, from, to] = longest.unwrap_or(corners);
    let base = to - from;
    if [tip - from, tip - to].iter().any(|leg| leg.length() < TINY) {
        return Vec::new();
    }
    let has_right_angle = (from - tip).unit().dot((to - tip).unit()).abs() < TINY_SHARE;
    if has_right_angle {
        return vec![wedge(tip, from - tip, to - tip, normal, depth)];
    }
    let foot = from + base * ((tip - from).dot(base) / base.dot(base));
    if (tip - foot).length() < TINY {
        return Vec::new();
    }
    vec![
        wedge(foot, tip - foot, from - foot, normal, depth),
        wedge(foot, tip - foot, to - foot, normal, depth),
    ]
}

/// Builds a triangle with a right angle at a corner, from which two sides go.
/// The block starts at its origin and goes up, so it may have to start at the
/// other end.
fn wedge(corner: Point, one: Point, other: Point, normal: Point, depth: f64) -> Block {
    let [x, y] = [one.unit(), other.unit() * -1.0];
    let up = x.cross(y);
    let is_outward = up.dot(normal) > 0.0;
    let start = if is_outward { depth } else { 0.0 };
    let size = Point::new(one.length(), other.length(), depth);
    Block {
        kind: WEDGE.name,
        position: corner - normal * start,
        rotation: Rotation::from_axes([x, y, up]),
        scale: size * 0.01,
    }
}

/// Builds invisible boxes behind a side. One that is no rectangle is cut into
/// strips along its longest edge, which stay within the side.
fn strips(face: &Face, depth: f64) -> Vec<Block> {
    if let Some(block) = rectangle(face, depth, INVISIBLE) {
        return vec![block];
    }
    let corners = &face.corners;
    let next = corners.iter().cycle().skip(1);
    let edges = corners.iter().zip(next).map(|(from, to)| *to - *from);
    let edge = edges.fold(Point::default(), |best, edge| {
        if edge.length() > best.length() {
            edge
        } else {
            best
        }
    });
    let rotation = along(edge, face.normal);
    let [x, y, _] = rotation.axes();
    let outline: Vec<_> = corners.iter().map(|c| [c.dot(x), c.dot(y)]).collect();
    let sides = outline.iter().map(|[_, y]| *y);
    let low = sides.clone().fold(f64::INFINITY, f64::min);
    let high = sides.fold(f64::NEG_INFINITY, f64::max);
    let count = ((high - low) / STRIP).ceil().clamp(STRIPS[0], STRIPS[1]);
    let height = (high - low) / count;
    let strips = (0..count as u32).filter_map(|index| {
        let bottom = low + height * f64::from(index);
        let [one, other] = [bottom, bottom + height].map(|y| chord(&outline, y));
        let (from, to) = (one.0.max(other.0), one.1.min(other.1));
        let middle = x * f64::midpoint(from, to)
            + y * (bottom + height / 2.0)
            + face.normal * (face.distance - depth / 2.0);
        let size = Point::new(to - from, height, depth);
        (to - from > TINY).then(|| INVISIBLE.fill(middle, rotation, size))
    });
    strips.collect()
}

/// Returns where a line across a convex outline starts and ends.
fn chord(outline: &[[f64; 2]], y: f64) -> (f64, f64) {
    let next = outline.iter().cycle().skip(1);
    let crossings = outline.iter().zip(next).filter_map(|(from, to)| {
        let share = (y - from[1]) / (to[1] - from[1]);
        let is_crossed = (-1e-9..=1.0 + 1e-9).contains(&share);
        is_crossed.then(|| from[0] + (to[0] - from[0]) * share)
    });
    let nothing = (f64::INFINITY, f64::NEG_INFINITY);
    crossings.fold(nothing, |(low, high), x| (low.min(x), high.max(x)))
}

/// Tests for the blocks.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::obstacles::Obstacles;

    /// Builds an invisible cube.
    fn cube(position: Point, length: f64, yaw: f64) -> Solid {
        Solid {
            shape: Shape::Box,
            position,
            rotation: Rotation::from_degrees(0.0, 0.0, yaw),
            size: Point::new(length, length, length),
            surface: Surface::CharacterClip,
        }
    }

    /// The lowest corner of a block depends on its turn and its shape. Half a box has none where
    /// the other half would be, and a thin block is not thicker than it is.
    #[test]
    fn lowest_corners_are_found() {
        let wedge = [[-0.5, -0.5], [0.5, -0.5], [-0.5, 0.5]];
        let wedge = wedge.map(|[x, y]| [-0.5, 0.5].map(|z| Point::new(x, y, z)));
        let wedge = Shape::Convex(wedge.concat());
        for (shape, height, degrees, depth) in [
            (Shape::Box, 100.0, [0.0, 0.0, 0.0], 50.0),
            (Shape::Box, 0.1, [0.0, 0.0, 30.0], 0.05),
            (Shape::Box, 100.0, [45.0, 0.0, 0.0], 50.0 * SQRT_2),
            (Shape::Box, 100.0, [0.0, 45.0, 0.0], 50.0 * SQRT_2),
            (Shape::Box, 100.0, [180.0, 0.0, 0.0], 50.0),
            (Shape::Ball, 100.0, [0.0, 0.0, 0.0], 50.0),
            (Shape::Cone, 100.0, [180.0, 0.0, 0.0], 50.0),
            (wedge.clone(), 100.0, [90.0, 0.0, 45.0], 0.0),
            (wedge, 100.0, [-90.0, 0.0, 45.0], 50.0 * SQRT_2),
        ] {
            let [roll, pitch, yaw] = degrees;
            let turn = Rotation::from_degrees(roll, pitch, 0.0);
            let solid = Solid {
                shape,
                position: Point::new(300.0, -200.0, 1000.0),
                rotation: turn.after(Rotation::from_degrees(0.0, 0.0, yaw)),
                size: Point::new(100.0, 100.0, height),
                surface: Surface::Wall,
            };
            let heights = build(&solid).into_iter().map(|block| block.lowest());
            let lowest = heights.fold(f64::INFINITY, f64::min);
            assert!(
                (1000.0 - lowest - depth).abs() < 1e-6,
                "{solid:?}: {lowest}"
            );
        }
    }

    /// What is left around a hole fills the block except for the hole, whichever way it is turned.
    /// A hole next to it changes nothing.
    #[test]
    fn blocks_are_cut() {
        for (yaw, hole, count, volume) in [
            (0.0, [0.0, 0.0, 0.0], 6, 1e6 - 8e3),
            (90.0, [0.0, 0.0, 0.0], 6, 1e6 - 8e3),
            (45.0, [0.0, 0.0, 0.0], 6, 1e6 - 16e3),
            (0.0, [45.0, 0.0, 0.0], 5, 1e6 - 6e3),
            (90.0, [45.0, 0.0, 50.0], 4, 1e6 - 3e3),
            (0.0, [70.0, 0.0, 0.0], 1, 1e6),
        ] {
            let middle = Point::new(300.0, -200.0, 50.0);
            let block = build(&cube(middle, 100.0, yaw)).remove(0);
            let hole = cube(middle + Point::from(hole), 20.0, 0.0);
            let parts = cut(&block, &hole).into_iter();
            let parts: Vec<_> = parts.map(|part| INVISIBLE.solid(&part)).collect();
            let sizes = parts.iter().map(|part| part.size.axes());
            let sum: f64 = sizes.map(|size| size.iter().product::<f64>()).sum();
            let name = format!("{yaw} {:?}", hole.position);
            assert_eq!(parts.len(), count, "{name}");
            assert!((sum - volume).abs() < 1.0, "{name}: {sum}");
            assert!(!Obstacles::new(&parts).contains(hole.position), "{name}");
        }
    }
}
