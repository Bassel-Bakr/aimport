//! The side of a body that is nearest to a place in it. The library begins with the sides between some corners and replaces the nearest one by
//! others that reach farther, until one belongs to the body (0x1800a7080 in the `PhysX3Common_x64.dll` of KovaaKs).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::simplex::Simplex;
use super::{Core, Spot};
use crate::SIMULATION;

/// The most sides and corners that it has room for.
const MOST: usize = 64;

/// The most edges around the sides that a new corner replaces.
const EDGES: usize = 32;

/// A triangle between three corners.
#[derive(Debug, Clone, Copy, Default)]
struct Side {
    /// The direction out of it.
    normal: Spot,
    /// How far away it is in that.
    far: f32,
    /// Its corners.
    corners: [usize; 3],
    /// The side behind the edge that begins at each corner.
    next: [usize; 3],
    /// Which edge of that side it is.
    edges: [usize; 3],
    /// Whether a new corner has replaced it.
    is_gone: bool,
    /// Whether it still waits for its turn.
    is_waiting: bool,
}

/// All triangles around a place.
pub(super) struct Sides<'a> {
    /// The body.
    core: &'a Core,
    /// The place.
    place: Spot,
    /// How far the body may reach beyond a side that counts as one of it.
    near: f32,
    /// The room for all sides.
    all: [Side; MOST],
    /// How much of this room was ever in use.
    used: usize,
    /// Which places in it are free again.
    free: Stack,
    /// Which ones are free from the next step on.
    later: Stack,
    /// Those that wait for their turn, as a heap with the nearest one first.
    waiting: Stack,
    /// The steps from all corners to the place.
    corners: [Spot; MOST],
    /// How many there are.
    count: usize,
    /// How far away the nearest side is at most.
    most: f32,
}

/// Some numbers of sides.
#[derive(Debug, Clone, Copy)]
struct Stack {
    /// The numbers, of which only the first ones count.
    all: [usize; MOST],
    /// How many count.
    count: usize,
}

/// The edges around the sides that a new corner replaces: the side behind each one, and which edge of that it is.
struct Rim {
    /// The edges, of which only the first ones count.
    all: [(usize, usize); EDGES],
    /// How many count.
    count: usize,
}

/// Returns the number of the next corner of a triangle.
fn after(corner: usize) -> usize {
    (corner + 1) % 3
}

impl Stack {
    /// Returns one without numbers.
    fn new() -> Self {
        Self {
            all: [0; MOST],
            count: 0,
        }
    }

    /// Puts a number on top.
    fn put(&mut self, number: usize) {
        self.all[self.count] = number;
        self.count += 1;
    }

    /// Takes the number on top away.
    fn take(&mut self) -> Option<usize> {
        self.count = self.count.checked_sub(1)?;
        Some(self.all[self.count])
    }
}

impl<'a> Sides<'a> {
    /// Returns none yet.
    pub fn new(core: &'a Core, place: Spot, near: f32) -> Self {
        Self {
            core,
            place,
            near,
            all: [Side::default(); MOST],
            used: 0,
            free: Stack::new(),
            later: Stack::new(),
            waiting: Stack::new(),
            corners: [Spot::default(); MOST],
            count: 0,
            most: f32::MAX,
        }
    }

    /// Returns the direction out of the nearest side and how far away it is, beginning with some corners. If the search ends early, the side that had
    /// its turn last counts, whatever that is.
    pub fn nearest(mut self, simplex: &Simplex) -> Option<(Spot, f32)> {
        self.begin(simplex)?;
        loop {
            self.tidy();
            let own = self.pop();
            let side = self.all[own];
            let found = Some((side.normal, side.far));
            if !side.is_gone {
                let next = self.step(-side.normal);
                let far = next.dot(side.normal);
                if (far - side.far).abs() <= self.near {
                    return found;
                }
                self.most = self.most.min(far);
                let corner = self.add(next);
                let rim = self.rim(own, next)?;
                if rim.count == 0 || rim.count > MOST - self.used + self.free.count {
                    return found;
                }
                self.close(&rim, corner);
            }
            self.forget(own);
            let is_over = self.waiting.count == 0 || self.most <= self.far(0);
            if is_over || self.count == MOST {
                return found;
            }
        }
    }

    /// Returns the step to the place from the corner of the body that is farthest in a direction.
    fn step(&self, way: Spot) -> Spot {
        self.core.step(self.place, self.core.farthest(way))
    }

    /// Takes one more corner and returns its number.
    fn add(&mut self, corner: Spot) -> usize {
        self.corners[self.count] = corner;
        self.count += 1;
        self.count - 1
    }

    /// Makes the first sides, with more corners if there are too few. There is no answer if none of them can have a turn.
    fn begin(&mut self, simplex: &Simplex) -> Option<()> {
        for step in simplex.steps() {
            self.add(step);
        }
        match self.count {
            1 => self.begin_with_corner()?,
            2 => self.begin_with_line(),
            3 => self.begin_with_triangle(),
            _ => self.begin_with_solid(),
        }
        (self.waiting.count > 0).then_some(())
    }

    /// Looks for a second corner along the first axis, and then for a third one (0x1800a78f0).
    fn begin_with_corner(&mut self) -> Option<()> {
        let next = self.step(Spot {
            x: 1.0,
            ..Spot::default()
        });
        if next == self.corners[0] {
            return None;
        }
        self.add(next);
        self.begin_with_line();
        Some(())
    }

    /// Looks for a third corner to the side of a line, seen from the axis along which it is the shortest (0x1800a79e0).
    fn begin_with_line(&mut self) {
        let way = self.corners[1] - self.corners[0];
        let [x, y, z] = [way.x, way.y, way.z].map(f32::abs);
        let nothing = Spot::default();
        let axis = if y < x && y < z {
            Spot { y: 1.0, ..nothing }
        } else if z < x {
            Spot { z: 1.0, ..nothing }
        } else {
            Spot { x: 1.0, ..nothing }
        };
        let next = self.step(axis.cross(way).unit());
        self.add(next);
        self.begin_with_triangle();
    }

    /// Makes both sides of a triangle (0x1800a7b30).
    fn begin_with_triangle(&mut self) {
        let front = self.side([0, 1, 2]);
        let back = self.side([1, 0, 2]);
        self.link([front, 0], [back, 0]);
        self.link([front, 1], [back, 2]);
        self.link([front, 2], [back, 1]);
    }

    /// Makes the sides between four corners, all of which look out.
    fn begin_with_solid(&mut self) {
        let [one, two, three, last] = [0, 1, 2, 3].map(|corner| self.corners[corner]);
        if (two - one).cross(three - one).unit().along(last - one) > 0.0 {
            self.corners.swap(1, 2);
        }
        let [first, second, third, fourth] =
            [[0, 1, 2], [0, 3, 1], [0, 2, 3], [1, 3, 2]].map(|corners| self.side(corners));
        self.link([first, 0], [second, 2]);
        self.link([first, 1], [fourth, 2]);
        self.link([first, 2], [third, 0]);
        self.link([second, 0], [third, 2]);
        self.link([second, 1], [fourth, 0]);
        self.link([third, 1], [fourth, 1]);
    }

    /// Makes a side between three corners and returns its number. It only gets a turn if it has an area and is not farther away than the nearest one
    /// can be (0x1800a7be0 and 0x1800a6da0).
    fn side(&mut self, corners: [usize; 3]) -> usize {
        let number = self.free.take().unwrap_or_else(|| {
            self.used += 1;
            self.used - 1
        });
        let [one, two, three] = corners.map(|corner| self.corners[corner]);
        let across = (two - one).cross(three - one);
        let area = across.dot(across);
        let is_flat = area <= SIMULATION.arena_depths.flat as f32;
        let normal = across * if is_flat { 1.0 } else { area.sqrt().recip() };
        let far = normal.dot(one);
        let is_waiting = !is_flat && far <= self.most;
        self.all[number] = Side {
            normal,
            far,
            corners,
            is_waiting,
            ..Side::default()
        };
        if is_waiting {
            self.push(number);
        }
        number
    }

    /// Joins two sides at an edge of each.
    fn link(&mut self, [own, edge]: [usize; 2], [other, there]: [usize; 2]) {
        (self.all[own].next[edge], self.all[own].edges[edge]) = (other, there);
        (self.all[other].next[there], self.all[other].edges[there]) = (own, edge);
    }

    /// Lets a side wait for its turn.
    fn push(&mut self, number: usize) {
        let mut place = self.waiting.count;
        self.waiting.count += 1;
        while place > 0 {
            let above = (place - 1) / 2;
            if self.far(above) <= self.all[number].far {
                break;
            }
            self.waiting.all[place] = self.waiting.all[above];
            place = above;
        }
        self.waiting.all[place] = number;
    }

    /// Returns how far away the side at a place of the heap is.
    fn far(&self, place: usize) -> f32 {
        self.all[self.waiting.all[place]].far
    }

    /// Returns the nearest side that waits, whose turn it is then.
    fn pop(&mut self) -> usize {
        let first = self.waiting.all[0];
        self.waiting.count -= 1;
        let count = self.waiting.count;
        let last = self.waiting.all[count];
        let (mut place, mut below) = (0, 1);
        while below < count {
            if below + 1 < count && self.far(below + 1) < self.far(below) {
                below += 1;
            }
            if self.all[last].far < self.far(below) {
                break;
            }
            self.waiting.all[place] = self.waiting.all[below];
            (place, below) = (below, below * 2 + 1);
        }
        self.waiting.all[place] = last;
        self.all[first].is_waiting = false;
        first
    }

    /// Takes away all sides that a new corner sees, beginning with one, and returns the edges around them. There is no answer if there are too many
    /// (0x1800a6ec0).
    fn rim(&mut self, own: usize, corner: Spot) -> Option<Rim> {
        let mut rim = Rim {
            all: [(0, 0); EDGES],
            count: 0,
        };
        let Side { next, edges, .. } = self.all[own];
        self.all[own].is_gone = true;
        for (next, edge) in next.into_iter().zip(edges) {
            self.look([next, edge], corner, &mut rim)?;
        }
        Some(rim)
    }

    /// Goes on with the side behind an edge.
    fn look(&mut self, [own, edge]: [usize; 2], corner: Spot, rim: &mut Rim) -> Option<()> {
        let side = self.all[own];
        if side.is_gone {
            return Some(());
        }
        if (corner - self.corners[side.corners[0]]).along(side.normal) < 0.0 {
            *rim.all.get_mut(rim.count)? = (own, edge);
            rim.count += 1;
            return Some(());
        }
        self.all[own].is_gone = true;
        if !side.is_waiting {
            self.later.put(own);
        }
        let first = after(edge);
        let second = after(first);
        self.look([side.next[first], side.edges[first]], corner, rim)?;
        self.look([side.next[second], side.edges[second]], corner, rim)
    }

    /// Makes new sides between the edges around the ones that are gone and a new corner.
    fn close(&mut self, rim: &Rim, corner: usize) {
        let mut ends: Option<[usize; 2]> = None;
        for &(behind, edge) in &rim.all[..rim.count] {
            let corners = self.all[behind].corners;
            let own = self.side([corners[after(edge)], corners[edge], corner]);
            self.link([own, 0], [behind, edge]);
            if let Some([_, last]) = ends {
                self.link([own, 2], [last, 1]);
            }
            ends = Some([ends.map_or(own, |[first, _]| first), own]);
        }
        if let Some([first, last]) = ends {
            self.link([first, 2], [last, 1]);
        }
    }

    /// Frees the room of the sides that never waited and are gone since the last step.
    fn tidy(&mut self) {
        for number in &self.later.all[..self.later.count] {
            self.free.put(*number);
        }
        self.later.count = 0;
    }

    /// Frees the room of a side that had its turn.
    fn forget(&mut self, own: usize) {
        if own + 1 == self.used {
            self.used -= 1;
        } else {
            self.free.put(own);
        }
    }
}
