//! The space that invisible blocks leave free for the player.

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::common::blocks::{Block, INVISIBLE};

use contracts::scenario::map::Map;
use contracts::scenario::profiles::Range;
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::{Point, Rotation, bounds};
use physics::obstacles::Obstacles;

/// The space that invisible blocks have to leave free for the player.
#[derive(Debug, Clone)]
pub(crate) struct Hole {
    /// The space.
    pub(crate) space: Solid,
    /// The heights that the body of the source had on its way, if zones throw it about. What is between these
    /// guides the player, so it stays.
    pub(crate) guided: Option<Range>,
}

impl Hole {
    /// Returns what is left of some invisible blocks.
    pub fn cut(&self, blocks: &[Block]) -> Vec<Block> {
        let parts = blocks.iter().flat_map(|block| {
            if self.keeps(&INVISIBLE.solid(block)) {
                vec![*block]
            } else {
                cut(block, &self.space)
            }
        });
        parts.collect()
    }

    /// Tells whether something stays because it guides the player.
    pub(crate) fn keeps(&self, solid: &Solid) -> bool {
        let (low, high) = bounds(&solid.bodies().concat());
        let guides = |heights: Range| {
            low.z < heights.max - AIMBEAST.common_room.gap
                && high.z > heights.min + AIMBEAST.common_room.gap
        };
        self.guided.is_some_and(guides)
    }

    /// Tells whether something would have to be cut that everybody sees.
    pub(crate) fn is_closed(&self, map: &Map) -> bool {
        let corners = self.space.bodies().concat();
        let mut walls = map.solids.iter();
        walls.any(|solid| {
            solid.surface == Surface::Wall
                && !self.keeps(solid)
                && !Obstacles::new([solid]).is_behind(&corners)
        })
    }
}

/// Returns the space of the player's body at a point with a gap around it.
pub(crate) fn body(middle: Point) -> Solid {
    let width = 2.0 * (AIMBEAST.common_bodies.player_radius + AIMBEAST.common_room.gap);
    let size = Point::new(
        width,
        width,
        2.0 * (AIMBEAST.common_bodies.half_player + AIMBEAST.common_room.gap),
    );
    box_solid(middle, size, Surface::CharacterClip)
}

/// Builds a box that is not turned.
pub(crate) fn box_solid(position: Point, size: Point, surface: Surface) -> Solid {
    Solid {
        shape: Shape::Box,
        position,
        rotation: Rotation::default(),
        size,
        surface,
    }
}

/// Returns what is left of an invisible block around a hole: at most a box on each side. The hole
/// in a turned block is as large as the box around it along the sides of the block.
fn cut(block: &Block, hole: &Solid) -> Vec<Block> {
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
