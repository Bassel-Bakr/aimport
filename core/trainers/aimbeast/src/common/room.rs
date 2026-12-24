//! The free heights around a character.

#[cfg(test)]
mod tests;

use contracts::scenario::profiles::Range;
use geometry::space::Point;
use physics::obstacles::Obstacles;

/// Gap in centimetres between a character and what is above or below.
pub(crate) const GAP: f64 = 2.0;

/// How deep in centimetres a character may be in the ground and is still raised
/// out of it.
const DEEPEST: f64 = 200.0;

/// Steps in centimetres from a point that can be just inside the side of a wall.
const BESIDE: [[f64; 2]; 5] = [[0.0, 0.0], [0.1, 0.0], [-0.1, 0.0], [0.0, 0.1], [0.0, -0.1]];

/// The free heights around a character.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Room {
    /// Top of what is below.
    pub ground: Option<f64>,
    /// Bottom of what is above.
    pub ceiling: Option<f64>,
}

impl Room {
    /// Finds the room for a body whose middle is at a point, with half its height to each side. A
    /// point at the side of a wall is beside it, even if it is a bit inside because of rounding.
    pub fn around(obstacles: &Obstacles, Point { x, y, z }: Point, half: f64) -> Option<Self> {
        let mut steps = BESIDE.iter();
        steps.find_map(|[dx, dy]| Self::find(&obstacles.column(x + dx, y + dy), z, half))
    }

    /// Finds the room between some solids for a body whose middle is at `z`, with
    /// half its height to each side. One that is partly in a solid is on top of
    /// it, but one that is deep inside has no room.
    pub fn find(column: &[Range], z: f64, half: f64) -> Option<Self> {
        let below = column.partition_point(|solid| solid.min <= z);
        let reaches_first = column.first().is_some_and(|solid| solid.min < z + half);
        let below = below.max(usize::from(reaches_first));
        let ground = below.checked_sub(1).map(|index| column[index].max);
        let is_deep = ground.is_some_and(|ground| ground - z > DEEPEST.max(2.0 * half));
        (!is_deep).then(|| Self {
            ground,
            ceiling: column.get(below).map(|solid| solid.min),
        })
    }

    /// Returns the height nearest to `z` for the middle of a body with half its
    /// height to each side, and whether the whole body fits there.
    pub fn fit(self, z: f64, half: f64) -> (f64, bool) {
        let step = half + GAP;
        let lowest = self
            .ground
            .map_or(f64::NEG_INFINITY, |ground| ground + step);
        let highest = self.ceiling.map_or(f64::INFINITY, |ceiling| ceiling - step);
        (z.max(lowest).min(highest), lowest <= highest)
    }
}
