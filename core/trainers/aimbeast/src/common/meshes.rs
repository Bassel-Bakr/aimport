//! The shapes of the blocks of the map editor, measured in the game's own
//! meshes in centimetres. Blocks mostly go forward and to the left from their
//! origin.

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::common::blocks::{CUBE, INVISIBLE};
use geometry::maths::Maths;
use std::collections::BTreeMap;
use std::f32;
use std::f64::consts::FRAC_PI_2;
use std::sync::{Arc, LazyLock};

use constants::Numbers;
use geometry::forms::{self, Form, Forms};
use geometry::mesh::{Part, Placement};
use geometry::rounds::{self, Outside, outside};
use geometry::space::Point;
use physics::obstacles::{Crate, Mesh};

/// Start of the names of blocks with uneven ground.
const TERRAIN: &str = "SM_Terrain_4x4";

/// The parts of all blocks but the quarter of a cone. All blocks with uneven ground are the same there.
static BLOCKS: Numbers<Forms> = Numbers::new("aimbeast/blocks");

/// Which corners each triangle of the meshes that are boxes has, by the names of these: each corner says whether it is the higher one of two along each axis. The
/// triangles come in the order of the mesh and begin at the same corners as there, because rounding with 32 bits lets that decide at the seam of two
/// blocks (docs/constants.md).
static CUTS: Numbers<BTreeMap<String, Vec<[[u8; 3]; 3]>>> = Numbers::new("aimbeast/cuts");

/// The outsides of all round blocks, by the names of these.
static ROUNDS: LazyLock<BTreeMap<&str, Arc<Outside>>> = LazyLock::new(|| {
    let known = BLOCKS
        .iter()
        .filter_map(|(kind, forms)| Some((kind.as_str(), outside(forms)?)));
    known
        .chain([(CONE, cone())])
        .map(|(kind, outside)| (kind, Arc::new(outside)))
        .collect()
});

/// The only quarter of a cone.
const CONE: &str = "SM_Angle_1x1_D";

/// Reads the parts of all blocks.
pub(crate) fn load() {
    BLOCKS.load();
    CUTS.load();
}

/// Returns by how much the boxes among the meshes are turned around the axis forward. Somebody has turned them by a quarter, in the number of 32 bits after the
/// one that is the nearest to that. That gives all corners of the five meshes that are boxes.
fn lean() -> f64 {
    f64::from(f32::consts::FRAC_PI_2.next_up()) - FRAC_PI_2
}

/// Returns the mesh of a block with a number that is somewhere with this turn, if its shape is known. A block that nobody sees has the mesh of a cube.
pub(crate) fn mesh(block: usize, kind: &str, at: &Placement, turn: [f32; 4]) -> Option<Mesh> {
    parts(kind)?;
    let cuboid = match BLOCKS.get(kind).map(Vec::as_slice) {
        Some([Form::Box(ends)]) => {
            let name = if kind == INVISIBLE.name {
                CUBE.name
            } else {
                kind
            };
            let triangles = CUTS.get(name).into_iter().flatten();
            Some(Crate {
                ends: ends.map(Point::from),
                lean: lean(),
                triangles: triangles
                    .map(|corners| corners.map(|corner| corner.map(|end| end > 0)))
                    .collect(),
            })
        }
        _ => None,
    };
    let round = ROUNDS.get(kind).cloned();
    Some(Mesh {
        block,
        at: *at,
        turn,
        cuboid,
        round,
    })
}

/// The only ring.
const RING: &str = "SM_Torus_2x2";

/// Tells whether the parts of a block are not quite the same as the block.
pub(crate) fn is_simplified(kind: &str) -> bool {
    kind == RING || kind.starts_with(TERRAIN)
}

/// Returns the parts of a block, or nothing if its shape is not known.
pub(crate) fn parts(kind: &str) -> Option<Vec<Part>> {
    match kind {
        CONE => Some(vec![quarter_cone()]),
        _ if kind.starts_with(TERRAIN) => BLOCKS.get(TERRAIN).map(|it| forms::parts(it)),
        _ => BLOCKS.get(kind).map(|it| forms::parts(it)),
    }
}

/// Returns the corners at the foot of a quarter of a cone with so many sides, and those on its axis, which is at the origin.
fn quarter_of(sides: u32) -> (impl DoubleEndedIterator<Item = Point>, [Point; 2]) {
    let arc = (0..=sides).map(move |side| {
        let (sin, cos) = (FRAC_PI_2 * f64::from(side) / f64::from(sides)).sine_cosine();
        Point::new(100.0 * cos, -100.0 * sin, 0.0)
    });
    (arc, [0.0, 100.0].map(|height| Point::new(0.0, 0.0, height)))
}

/// Builds a quarter of a cone.
fn quarter_cone() -> Part {
    let (arc, axis) = quarter_of(AIMBEAST.common_meshes.sides);
    Part::convex(&arc.chain(axis).collect::<Vec<_>>())
}

/// Returns the outside of one with as many sides as in the game.
fn cone() -> Outside {
    let (arc, axis) = quarter_of(AIMBEAST.common_meshes.cone_sides);
    rounds::quarter_cone(axis, arc.rev())
}
