//! Reads the containers of a map: blocks that move, hide or vanish while a scenario is played (`Container` of the game).

use super::placed;
use crate::common::blocks::INVISIBLE;
use crate::common::listed::Thing;
use crate::common::meshes::mesh;
use geometry::mesh::Placement;
use geometry::solid::{Solid, Surface};
use physics::obstacles::Mesh;

/// The list of them in a map.
pub(crate) const CONTAINERS: &str = "Containers";

/// The field that says where one of them is at first.
pub(crate) const PLACE: &str = "Transform_69_444A06D948B559B80983CC9AD160E5F1";

/// The field with the number of the block that it is.
pub(crate) const NUMBER: &str = "BlockIndex_26_57EF6FCC471720C46A6AD5966C553CBC";

/// The field that says whether somebody sees it.
const SHOWN: &str = "ShowinGame?_5_1E1F38194B7E264B843CEBAFC53C12F6";

/// The blocks that it can be, by their numbers (`BlocksMeshes` of `Container`).
const BLOCKS: [&str; 29] = [
    "SM_Angle_1x1_A",
    "SM_Angle_1x1_B",
    "SM_Angle_2x2",
    "SM_Angle_4x4",
    "SM_Cube_1x1",
    "SM_Cube_1x1_P",
    "SM_Cylinder_2x2",
    "SM_Cylinder_4x4_A",
    "SM_Cylinder_4x4_B",
    "SM_Cylinder_4x4_C",
    "SM_Cylinder_4x4_D",
    "SM_Platform_2x2_H",
    "SM_Platform_2x2_P",
    "SM_Platform_2x2_R_In",
    "SM_Platform_2x2_R_Out",
    "SM_Platform_4x4",
    "SM_Platform_4x4_Border",
    "SM_Platform_4x4_P",
    "SM_Platform_4x4_R_In",
    "SM_Platform_4x4_R_Out",
    "SM_Platform_8x8_R_In",
    "SM_Platform_8x8_R_Out",
    "SM_Sphere_2x2",
    "SM_Torus_2x2",
    "SM_Tube_2x2",
    "SM_Wall_1x4",
    "SM_Wall_2x4",
    "SM_Wall_4x4",
    "SM_Wall_Corner_1x4",
];

/// The number of a block that takes away whoever touches it.
pub(crate) const DEADLY: i32 = 29;

/// The number of a block that ends the run.
pub(crate) const LAST: i32 = 30;

/// The number of a block that nobody sees.
const UNSEEN: i32 = 31;

/// Builds what stops somebody of a container that is somewhere (`RefreshContainer` 926 and `UpdateBlockCollisions`).
pub(crate) fn solids(container: &Thing, place: &Placement) -> Vec<Solid> {
    let solids = block(container).map(|(block, surface)| placed(block, place, surface, true));
    solids.and_then(Result::ok).unwrap_or_default()
}

/// Returns the mesh of a container with a number where it is at first, if it stops somebody.
pub(crate) fn mesh_of(number: usize, container: &Thing) -> Option<Mesh> {
    mesh(
        number,
        block(container)?.0,
        &container.place,
        container.turn,
    )
}

/// Returns the block of a container that stops somebody, and what it stops.
fn block(container: &Thing) -> Option<(&'static str, Surface)> {
    let number = container.whole(NUMBER);
    let surface = if container.is_on(SHOWN) {
        Surface::Wall
    } else {
        Surface::Glass
    };
    let block = usize::try_from(number)
        .ok()
        .and_then(|number| BLOCKS.get(number));
    let block = block.map(|block| (*block, surface));
    block.or((number == UNSEEN).then_some((INVISIBLE.name, Surface::CharacterClip)))
}
