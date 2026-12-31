//! A tree of the boxes around bodies that never change, like the library of shapes of the games has one. A line only has to look at those bodies whose boxes it gets to, and not at all of them.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::Room;
use crate::PHYSICS;
use geometry::space::Point;

/// The tree.
#[derive(Debug, Clone, Default)]
pub(super) struct Grove {
    /// All branches, each before those that it consists of.
    branches: Vec<Branch>,
    /// The places of the bodies in the order of the branches. The first ones have a box without numbers, so each line may get to them.
    bodies: Vec<usize>,
    /// How many of these there are.
    unknown: usize,
}

/// Some bodies that are close to each other.
#[derive(Debug, Clone, Copy)]
struct Branch {
    /// The box around them.
    room: Room,
    /// The place of the next branch that does not belong to this one.
    next: usize,
    /// Where its bodies begin and end in the list, if it is not divided.
    leaves: Option<[usize; 2]>,
}

/// What a line meets first: how far away that is, the place of the body among all, and what else is known about it.
pub(super) type First<T> = Option<(f64, usize, T)>;

/// Returns how far something that comes later may be away at most, so that it still counts, if nothing farther away than a limit does.
fn most<T>(first: &First<T>, limit: f64) -> f64 {
    first.as_ref().map_or(limit, |(way, ..)| *way)
}

/// Takes over what a line meets of a body, if that is nearer than what it meets first until now. Of two that are equally near, the one counts that comes
/// first among all bodies.
fn take<T>(first: &mut First<T>, body: usize, found: Option<(f64, T)>) {
    let Some((way, what)) = found else { return };
    let is_first = first
        .as_ref()
        .is_none_or(|(most, last, _)| way < *most || way == *most && body < *last);
    if is_first {
        *first = Some((way, body, what));
    }
}

/// Returns the box around two others.
fn around([low, high]: Room, [other, further]: Room) -> Room {
    let join = |one: Point, other: Point, pick: fn(f64, f64) -> f64| {
        Point::new(
            pick(one.x, other.x),
            pick(one.y, other.y),
            pick(one.z, other.z),
        )
    };
    [join(low, other, f64::min), join(high, further, f64::max)]
}

impl Grove {
    /// Builds the tree for the boxes around some bodies.
    pub fn new(rooms: &[Room]) -> Self {
        let is_known = |body: &usize| {
            let corners = rooms[*body].iter();
            corners.flat_map(|corner| corner.axes()).all(f64::is_finite)
        };
        let mut grove = Self::default();
        grove
            .bodies
            .extend((0..rooms.len()).filter(|body| !is_known(body)));
        grove.unknown = grove.bodies.len();
        grove.bodies.extend((0..rooms.len()).filter(is_known));
        grove.divide(rooms, [grove.unknown, grove.bodies.len()]);
        grove
    }

    /// Adds a branch with a part of the bodies, and then the two halves of it along the axis on which their middles are the farthest apart.
    fn divide(&mut self, rooms: &[Room], [start, end]: [usize; 2]) {
        let own = &mut self.bodies[start..end];
        let Some(room) = own.iter().map(|body| rooms[*body]).reduce(around) else {
            return;
        };
        let is_small = own.len() <= PHYSICS.obstacles_order.leaf;
        let middle = |body: usize| (rooms[body][0] + rooms[body][1]).axes();
        let width = |axis: usize| {
            let middles = own.iter().map(|body| middle(*body)[axis]);
            let ends = middles.fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], at| {
                [low.min(at), high.max(at)]
            });
            ends[1] - ends[0]
        };
        let widths = [0, 1, 2].map(width);
        let axis = (1..3).fold(0, |best, axis| {
            if widths[axis] > widths[best] {
                axis
            } else {
                best
            }
        });
        own.sort_unstable_by(|one, other| {
            let order = middle(*one)[axis].total_cmp(&middle(*other)[axis]);
            order.then(one.cmp(other))
        });
        let place = self.branches.len();
        self.branches.extend([Branch {
            room,
            next: 0,
            leaves: is_small.then_some([start, end]),
        }]);
        if !is_small {
            let half = usize::midpoint(start, end);
            self.divide(rooms, [start, half]);
            self.divide(rooms, [half, end]);
        }
        self.branches[place].next = self.branches.len();
    }

    /// Returns what a line meets first, if that is not farther away than a limit. It is known how far it is to a box at least, which is not a number if the line misses that, and what it meets of a
    /// body that is not farther away than something. The nearer half of a branch comes first, so that the other one often does not count any more.
    pub fn first<T>(
        &self,
        limit: f64,
        way_to: impl Fn(&Room) -> f64,
        meet: impl Fn(usize, f64) -> Option<(f64, T)>,
    ) -> First<T> {
        let mut first = None;
        for body in &self.bodies[..self.unknown] {
            let found = meet(*body, most(&first, limit));
            take(&mut first, *body, found);
        }
        let mut waiting = [(0, 0.0); usize::BITS as usize];
        let mut count = usize::from(!self.branches.is_empty());
        while count > 0 {
            count -= 1;
            let (place, way) = waiting[count];
            if way > most(&first, limit) {
                continue;
            }
            if let Some([start, end]) = self.branches[place].leaves {
                for body in &self.bodies[start..end] {
                    let found = meet(*body, most(&first, limit));
                    take(&mut first, *body, found);
                }
                continue;
            }
            let halves = [place + 1, self.branches[place + 1].next];
            let [one, other] = halves.map(|half| (half, way_to(&self.branches[half].room)));
            let halves = if other.1 < one.1 {
                [one, other]
            } else {
                [other, one]
            };
            for half in halves {
                if half.1 <= most(&first, limit) {
                    waiting[count] = half;
                    count += 1;
                }
            }
        }
        first.filter(|(way, ..)| *way <= limit)
    }

    /// Tells whether something is so for any body with a box to which something gets. All bodies in a box to which it does not get are left out.
    pub fn any(&self, gets_to: impl Fn(&Room) -> bool, is_so: impl Fn(usize) -> bool) -> bool {
        if self.bodies[..self.unknown].iter().any(|body| is_so(*body)) {
            return true;
        }
        let mut place = 0;
        while let Some(branch) = self.branches.get(place) {
            if !gets_to(&branch.room) {
                place = branch.next;
                continue;
            }
            if let Some([start, end]) = branch.leaves
                && self.bodies[start..end].iter().any(|body| is_so(*body))
            {
                return true;
            }
            place += 1;
        }
        false
    }
}

#[cfg(test)]
mod tests;
