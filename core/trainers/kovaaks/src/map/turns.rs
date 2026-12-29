//! How the game turns a block of a map, with its numbers of 32 bits (docs/porting-followup.md, "Way out of triangles").

use crate::file::json::vector;
use crate::file::value::Value;
use geometry::turns::{Turn, remade};

/// Returns the turn of an object of a map. The game makes a turn of the roll, the pitch and the yaw in the file, then angles of that again, and at last the turn
/// that the block gets (0x1409db4e0 and 0x1409e0210).
pub(crate) fn turn(object: &Value) -> Option<Turn> {
    let [roll, pitch, yaw] = vector(&object["rotation"])?
        .axes()
        .map(|angle| angle as f32);
    Some(remade([pitch, yaw, roll]))
}
