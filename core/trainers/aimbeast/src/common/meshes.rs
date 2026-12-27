//! The shapes of the blocks of the map editor, measured in the game's own
//! meshes in centimetres. Blocks mostly go forward and to the left from their
//! origin.

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use std::f64::consts::FRAC_PI_2;

use constants::Numbers;
use geometry::forms::{self, Forms};
use geometry::mesh::Part;
use geometry::space::Point;

/// Start of the names of blocks with uneven ground.
const TERRAIN: &str = "SM_Terrain_4x4";

/// The parts of all blocks but the quarter of a cone. All blocks with uneven ground are the same there.
static BLOCKS: Numbers<Forms> = Numbers::new("aimbeast/blocks");

/// Reads the parts of all blocks.
pub(crate) fn load() {
    BLOCKS.load();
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
        "SM_Angle_1x1_D" => Some(vec![quarter_cone()]),
        _ if kind.starts_with(TERRAIN) => BLOCKS.get(TERRAIN).map(|it| forms::parts(it)),
        _ => BLOCKS.get(kind).map(|it| forms::parts(it)),
    }
}

/// Builds a quarter of a cone, with its axis at the origin.
fn quarter_cone() -> Part {
    let arc = (0..=AIMBEAST.common_meshes.sides).map(|side| {
        let (sin, cos) =
            (FRAC_PI_2 * f64::from(side) / f64::from(AIMBEAST.common_meshes.sides)).sin_cos();
        Point::new(100.0 * cos, -100.0 * sin, 0.0)
    });
    let axis = [0.0, 100.0].map(|height| Point::new(0.0, 0.0, height));
    Part::convex(&arc.chain(axis).collect::<Vec<_>>())
}
