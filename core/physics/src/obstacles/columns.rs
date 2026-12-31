//! Bodies that never change, with a grid of columns that knows which of them are around a place. So nobody has to look at all of them for something straight below or
//! above.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::groves::{First, Grove};
use super::{Body, Room};
use crate::PHYSICS;
use geometry::space::Point;
use std::ops::Deref;
use std::sync::OnceLock;

/// Some bodies in their order.
#[derive(Debug, Clone, Default)]
pub(super) struct Still {
    /// The bodies.
    all: Vec<Body>,
    /// Their columns, once somebody has asked for them.
    columns: OnceLock<Columns>,
    /// The tree of their boxes, once a line has asked for it.
    grove: OnceLock<Grove>,
}

impl From<Vec<Body>> for Still {
    /// Takes them as they are.
    fn from(all: Vec<Body>) -> Self {
        Self {
            all,
            columns: OnceLock::new(),
            grove: OnceLock::new(),
        }
    }
}

impl Deref for Still {
    type Target = [Body];

    fn deref(&self) -> &[Body] {
        &self.all
    }
}

impl Still {
    /// Lets somebody change them. The columns and the tree are built anew after that.
    pub fn change(&mut self) -> &mut Vec<Body> {
        (self.columns, self.grove) = (OnceLock::new(), OnceLock::new());
        &mut self.all
    }

    /// Returns the boxes around them, in their order.
    pub fn rooms(&self) -> &[Room] {
        &self.columns().rooms
    }

    /// Returns those that may be this close to an upright line through a place, in their order. None of the others is.
    pub fn over(&self, place: Point, reach: f64) -> impl Iterator<Item = &Body> {
        self.around(place, reach).map(|(_, body)| body)
    }

    /// Returns the same with their places among all.
    pub fn around(&self, place: Point, reach: f64) -> impl Iterator<Item = (usize, &Body)> {
        let near = self.columns().near(place, reach);
        let all = if near.is_some() {
            &[][..]
        } else {
            &self.all[..]
        };
        let near = near.unwrap_or_default().iter();
        near.map(|index| (*index, &self.all[*index]))
            .chain(all.iter().enumerate())
    }

    /// Tells whether something is so for any of them with a box to which something gets. It gets the place of each among all.
    pub fn any(
        &self,
        gets_to: impl Fn(&Room) -> bool,
        is_so: impl Fn(usize, &Body) -> bool,
    ) -> bool {
        self.grove()
            .any(gets_to, |place| is_so(place, &self.all[place]))
    }

    /// Returns what a line meets first of them within a limit ([`Grove::first`]). It gets each body with the box around it.
    pub fn first<T>(
        &self,
        limit: f64,
        way_to: impl Fn(&Room) -> f64,
        meet: impl Fn(&Room, &Body, f64) -> Option<(f64, T)>,
    ) -> First<T> {
        let rooms = self.rooms();
        let of = |place: usize, most: f64| meet(&rooms[place], &self.all[place], most);
        self.grove().first(limit, way_to, of)
    }

    /// Returns their tree.
    fn grove(&self) -> &Grove {
        self.grove.get_or_init(|| Grove::new(self.rooms()))
    }

    /// Returns their columns.
    fn columns(&self) -> &Columns {
        self.columns.get_or_init(|| Columns::new(&self.all))
    }
}

/// A grid of columns over all bodies.
#[derive(Debug, Clone, Default)]
struct Columns {
    /// The box around each body.
    rooms: Vec<Room>,
    /// The corner of the grid with the smallest numbers.
    corner: [f64; 2],
    /// The width of a column along both axes.
    width: [f64; 2],
    /// Number of columns along both axes.
    counts: [usize; 2],
    /// Where the bodies of each column begin in the list, and where those of the last one end.
    starts: Vec<usize>,
    /// The places of the bodies around each column among all of them, in their order.
    bodies: Vec<usize>,
}

impl Columns {
    /// Builds the columns of some bodies.
    fn new(all: &[Body]) -> Self {
        let numbers = &PHYSICS.obstacles_columns;
        let mut grid = Self::default();
        grid.rooms
            .extend(all.iter().map(|body| [body.low, body.high]));
        let ends = |room: &Room, axis: usize| {
            let [low, high] = room.map(|corner| corner.axes()[axis]);
            [low - numbers.reach, high + numbers.reach]
        };
        let is_known = |room: &Room| {
            [0, 1]
                .iter()
                .all(|axis| ends(room, *axis).iter().all(|end| end.is_finite()))
        };
        for axis in 0..2 {
            let known = grid.rooms.iter().filter(|room| is_known(room));
            let [low, high] =
                known.fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], room| {
                    let [least, most] = ends(room, axis);
                    [low.min(least), high.max(most)]
                });
            if low < high {
                let count = ((high - low) / numbers.width)
                    .ceil()
                    .clamp(1.0, numbers.most);
                (grid.corner[axis], grid.width[axis]) = (low, (high - low) / count);
                grid.counts[axis] = count as usize;
            }
        }
        let [across, along] = grid.counts;
        let mut columns = Vec::new();
        for (index, room) in grid
            .rooms
            .iter()
            .enumerate()
            .filter(|(_, room)| is_known(room))
        {
            let [xs, ys] = [0, 1].map(|axis| {
                let [first, last] =
                    ends(room, axis).map(|end| grid.column(axis, end).min(grid.counts[axis] - 1));
                first..=last
            });
            columns.extend(ys.flat_map(|y| xs.clone().map(move |x| (y * across + x, index))));
        }
        columns.sort_unstable();
        let start = |column: usize| columns.partition_point(|(own, _)| *own < column);
        grid.starts.extend((0..=across * along).map(start));
        grid.bodies.extend(columns.iter().map(|(_, index)| *index));
        grid
    }

    /// Returns the number of the column along an axis in which a place is, which may be too large. A place before the first one counts as in that.
    fn column(&self, axis: usize, place: f64) -> usize {
        ((place - self.corner[axis]) / self.width[axis]) as usize
    }

    /// Returns the places of the bodies around an upright line, unless something that is this far from it could be in another column.
    fn near(&self, place: Point, reach: f64) -> Option<&[usize]> {
        let place = [place.x, place.y];
        let is_known =
            reach <= PHYSICS.obstacles_columns.reach && place.iter().all(|at| at.is_finite());
        if !is_known {
            return None;
        }
        if place[0] < self.corner[0] || place[1] < self.corner[1] {
            return Some(&[]);
        }
        let [x, y] = [0, 1].map(|axis| self.column(axis, place[axis]));
        if x >= self.counts[0] || y >= self.counts[1] {
            return Some(&[]);
        }
        let column = y * self.counts[0] + x;
        Some(&self.bodies[self.starts[column]..self.starts[column + 1]])
    }
}

#[cfg(test)]
mod tests;
