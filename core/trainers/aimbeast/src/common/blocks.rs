//! Builds solids from the blocks of the map editor.
//!
//! The size and origin of each block are measured in the game's own meshes. Only
//! boxes can be invisible, so other invisible shapes become hollow shells of
//! thin boxes. Visible shapes without a block of their own are tiled with
//! triangular ones, which is exact.

#[cfg(test)]
mod tests;

use crate::common::meshes::parts;
use geometry::mesh::Placement;
use geometry::solid::Shape;
use geometry::solid::Solid;
use geometry::solid::Surface;
use geometry::space::Point;
use geometry::space::Rotation;
use std::collections::BTreeMap;
use std::sync::LazyLock;

/// Share of the width that is empty in the game's round wall.
pub(crate) const HOLE: f64 = 0.75;

/// A kind of blocks, with the box around its mesh in centimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Kind {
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
pub(crate) const CUBE: Kind = Kind::corner("SM_Cube_1x1", 100.0);

/// A box that nobody sees, and that shots pass.
pub(crate) const INVISIBLE: Kind = Kind::corner("Invisible_Block", 100.0);

/// Half a box, which is cut upright between two corners. The right angle is at
/// the origin.
pub(crate) const WEDGE: Kind = Kind::corner("SM_Angle_1x1_A", 100.0);

/// A quarter of a cone, with its axis at the origin.
pub(crate) const QUARTER_CONE: Kind = Kind::corner("SM_Angle_1x1_D", 100.0);

/// A quarter of a pillar, with its axis at the origin.
pub(crate) const QUARTER: Kind = Kind::corner("SM_Platform_2x2_R_Out", 200.0);

/// What such a quarter leaves of a box, with the full corner at the origin.
pub(crate) const COVE: Kind = Kind::corner("SM_Platform_2x2_R_In", 200.0);

/// A pillar.
pub(crate) const CYLINDER: Kind = Kind::round("SM_Cylinder_2x2", 0.0);

/// A round wall.
pub(crate) const TUBE: Kind = Kind::round("SM_Tube_2x2", 0.0);

/// A ball.
pub(crate) const BALL: Kind = Kind::round("SM_Sphere_2x2", -100.0);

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
pub(crate) struct Block {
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
