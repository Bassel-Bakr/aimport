//! Builds doors and ways out that open after some kills (docs/porting-followup.md, C-120).

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::common::blocks::{Block, CUBE, INVISIBLE};
use crate::common::portals::{PORTAL, way_out};
use contracts::scenario::map::{Door, Way};
use geometry::space::{Point, Rotation};

/// A block that is gone after so many kills.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Gate {
    /// The block.
    pub block: Block,
    /// The number of kills.
    pub kills: i32,
    /// Whether everybody sees it.
    pub is_seen: bool,
}

/// A teleporter that everybody sees, with the block that nobody sees and that keeps the player away from it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Exit {
    /// The teleporter that the player walks into, and the one where they get out.
    pub portals: [Block; 2],
    /// The block around the first one.
    pub gate: Gate,
}

/// Builds a door. A player is wider than in the source, so it gets no wider than its own bot, but it is thick enough for a block.
pub(crate) fn door(door: &Door) -> Gate {
    Gate {
        block: CUBE.fill(door.place, Rotation::default(), door.size),
        kills: door.kills as i32,
        is_seen: true,
    }
}

/// Builds a way out behind the place where a player arrives, which looks at them.
pub(crate) fn exit(way: &Way, rise: f64) -> Exit {
    let numbers = &AIMBEAST.zone_doors;
    let bodies = &AIMBEAST.common_bodies;
    let turn = way.rotation.upright();
    let [front, ..] = turn.axes();
    let floor = way.place - Point::new(0.0, 0.0, bodies.half_player);
    let size = Point::new(numbers.deep, numbers.wide, 2.0 * bodies.half_player);
    let middle = floor - front * numbers.behind + Point::new(0.0, 0.0, bodies.half_player);
    let around = size + Point::new(numbers.around, numbers.around, numbers.around);
    let end = way.passage.place + Point::new(0.0, 0.0, rise);
    Exit {
        portals: [
            PORTAL.fill(middle, turn, size),
            way_out(end, way.passage.rotation.upright()),
        ],
        gate: Gate {
            block: INVISIBLE.fill(middle, turn, around),
            kills: way.kills as i32,
            is_seen: false,
        },
    }
}
