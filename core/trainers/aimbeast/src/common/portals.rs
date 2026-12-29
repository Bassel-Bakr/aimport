//! Teleporters of a map.

use crate::AIMBEAST;
use crate::common::blocks::{Block, Kind};
use geometry::space::{Point, Rotation};

/// The box of a teleporter that characters touch.
pub(crate) const PORTAL: Kind = Kind::new("Teleporter", [-7.5, -50.0, 0.0], [7.5, 50.0, 200.0]);

/// Where the arrow of a teleporter is, seen from its place. It moves with the size of the teleporter.
pub(crate) const SOCKET: Point = Point::new(10.0, 0.0, 100.0);

/// Where the middle of a character gets out of a teleporter, seen from its arrow.
pub(crate) const EXIT: Point = Point::new(40.0, 0.0, -30.0);

/// A teleporter that leads to others.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Portal {
    /// Where it is.
    pub block: Block,
    /// The numbers of the ones to which it leads, in the list of all that belong together.
    pub outs: Vec<usize>,
    /// Whether chance chooses one of them each time, and they do not come in turn.
    pub is_random: bool,
}

/// Returns a teleporter so small that nobody notices it, whose way out is at a point and leads ahead of a turn.
pub(crate) fn way_out(end: Point, turn: Rotation) -> Block {
    let scale = AIMBEAST.zone_write.out_scale;
    Block {
        kind: PORTAL.name,
        position: end - turn.apply(SOCKET * scale + EXIT),
        rotation: turn,
        scale: Point::new(scale, scale, scale),
    }
}
