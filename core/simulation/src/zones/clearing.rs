//! A box around a bot in which there is nothing, so that it does not have to look for walls there again (docs/performance.md).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use geometry::space::Point;
use physics::obstacles::Obstacles;

/// The box that a bot has asked about last.
#[derive(Debug, Clone, Default)]
pub(super) struct Clearing {
    /// Its corners with the smallest and with the largest numbers.
    ends: Option<[Point; 2]>,
    /// Whether there is nothing in it.
    is_free: bool,
}

/// Returns the box around some lines, each from its begin to its end.
fn around(lines: &[[Point; 2]]) -> Option<[Point; 2]> {
    let boxes = lines.iter().map(|[start, end]| {
        let pick = |pick: fn(f64, f64) -> f64| {
            Point::new(
                pick(start.x, end.x),
                pick(start.y, end.y),
                pick(start.z, end.z),
            )
        };
        [pick(f64::min), pick(f64::max)]
    });
    boxes.reduce(|[low, high], [other, further]| {
        let join = |one: Point, other: Point, pick: fn(f64, f64) -> f64| {
            Point::new(
                pick(one.x, other.x),
                pick(one.y, other.y),
                pick(one.z, other.z),
            )
        };
        [join(low, other, f64::min), join(high, further, f64::max)]
    })
}

impl Clearing {
    /// Tells whether a box is in the last one.
    fn has(&self, [low, high]: [Point; 2]) -> bool {
        self.ends.is_some_and(|[first, last]| {
            let axes = first.axes().into_iter().zip(last.axes());
            let own = low.axes().into_iter().zip(high.axes());
            axes.zip(own)
                .all(|((first, last), (low, high))| first <= low && high <= last)
        })
    }

    /// Tells whether nothing is on some lines and around their begins. If they are not in the last box any more, it asks for a new one, which has so much room more to each
    /// side that they stay in it for a while. If something is in that one, it only says that it does not know, until they leave it.
    pub fn is_clear(&mut self, lines: &[[Point; 2]], room: f64, obstacles: &Obstacles) -> bool {
        let Some([low, high]) = around(lines) else {
            return true;
        };
        if !self.has([low, high]) {
            let more = Point::new(room, room, room);
            let ends = [low - more, high + more];
            *self = Self {
                ends: Some(ends),
                is_free: obstacles.is_empty(ends),
            };
        }
        self.is_free
    }
}

#[cfg(test)]
mod tests;
