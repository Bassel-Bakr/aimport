//! Up to four corners, and the place between them that is nearest to nothing (0x1800a8900, 0x1800a8040 and 0x1800a9250 in the
//! `PhysX3Common_x64.dll` of KovaaKs).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::Spot;
use crate::SIMULATION;

/// The most corners that a place in space is ever between.
const MOST: usize = 4;

/// The corners of the four sides that such corners have, each with the one that is not on it.
const SIDES: [([usize; 3], usize); MOST] = [
    ([0, 1, 2], 3),
    ([0, 2, 3], 1),
    ([0, 3, 1], 2),
    ([1, 3, 2], 0),
];

/// A corner of a body.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Corner {
    /// The way from it to a place.
    pub step: Spot,
    /// Its number.
    pub number: usize,
}

/// Up to four corners.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Simplex {
    /// The corners, of which only the first ones count.
    corners: [Corner; MOST],
    /// How many count.
    count: usize,
}

/// The place of a triangle that is nearest to nothing.
struct Nearest {
    /// The place.
    place: Spot,
    /// Which corners it is between. Only the first ones count.
    picks: [usize; 3],
    /// How many count.
    count: usize,
}

/// Returns which share of a line a part of it is, or nothing if the line has hardly a length.
fn share(part: f32, whole: f32) -> f32 {
    let is_long = whole.abs() > SIMULATION.arena_depths.flat as f32;
    if is_long { whole.recip() * part } else { 0.0 }
}

impl Nearest {
    /// Looks for it in a triangle. One without an area has none.
    fn new(corners: [Spot; 3]) -> Option<Self> {
        let [one, two, three] = corners;
        let (first, second) = (two - one, three - one);
        let normal = first.cross(second);
        let area = normal.dot(normal);
        if area == 0.0 {
            return None;
        }
        let parts =
            [two.cross(three), three.cross(one), one.cross(two)].map(|part| normal.dot(part));
        if parts.iter().all(|part| *part >= 0.0) {
            return Some(Self {
                place: normal * (normal.dot(one) / area),
                picks: [0, 1, 2],
                count: 3,
            });
        }
        let ways = corners.map(|corner| [first, second].map(|edge| (-corner).dot(edge)));
        Some(Self::at_edge(corners, parts, ways))
    }

    /// Looks for it at the edges and the corners, by how much of the area is behind each edge and by how far each corner is along the first two edges.
    fn at_edge(
        corners: [Spot; 3],
        [at_one, at_two, at_three]: [f32; 3],
        ways: [[f32; 2]; 3],
    ) -> Self {
        let [[one, one_aside], [two, two_aside], [three, three_aside]] = ways;
        if at_three <= 0.0 && one >= 0.0 && two <= 0.0 {
            Self::on_edge(corners, [0, 1], share(one, one - two))
        } else if at_one <= 0.0 && two_aside >= two && three >= three_aside {
            let part = two_aside - two;
            Self::on_edge(corners, [1, 2], share(part, (three - three_aside) + part))
        } else if at_two <= 0.0 && one_aside >= 0.0 && three_aside <= 0.0 {
            Self::on_edge(corners, [0, 2], share(one_aside, one_aside - three_aside))
        } else if one <= 0.0 && one_aside <= 0.0 {
            Self::on_corner(corners, 0)
        } else if two >= 0.0 && two >= two_aside {
            Self::on_corner(corners, 1)
        } else {
            Self::on_corner(corners, 2)
        }
    }

    /// Returns the place on an edge after a share of it.
    fn on_edge(corners: [Spot; 3], [from, to]: [usize; 2], share: f32) -> Self {
        Self {
            place: (corners[to] - corners[from]) * share + corners[from],
            picks: [from, to, 2],
            count: 2,
        }
    }

    /// Returns a corner as the place.
    fn on_corner(corners: [Spot; 3], own: usize) -> Self {
        Self {
            place: corners[own],
            picks: [own, 1, 2],
            count: 1,
        }
    }
}

impl Simplex {
    /// Takes one more corner.
    pub fn add(&mut self, corner: Corner) {
        self.corners[self.count] = corner;
        self.count += 1;
    }

    /// Returns it with other steps for the numbers of its corners.
    pub fn with(self, step: impl Fn(usize) -> Spot) -> Self {
        let corners = self.corners.map(|Corner { number, .. }| Corner {
            step: step(number),
            number,
        });
        Self { corners, ..self }
    }

    /// Returns the steps of the corners that count.
    pub fn steps(&self) -> impl Iterator<Item = Spot> + '_ {
        self.corners[..self.count].iter().map(|corner| corner.step)
    }

    /// Returns the place between the corners that is nearest to nothing, and forgets the corners that it does not need for that.
    pub fn nearest(&mut self) -> Spot {
        match self.count {
            MOST => self.in_solid(),
            3 => self.on_triangle(),
            2 => self.on_line(),
            _ => self.corners[0].step,
        }
    }

    /// Does this for two corners.
    fn on_line(&mut self) -> Spot {
        let [from, to, ..] = self.corners.map(|corner| corner.step);
        let way = to - from;
        let whole = way.dot(way);
        if whole <= SIMULATION.arena_depths.flat as f32 {
            self.count = 1;
            return from;
        }
        from + way * ((-from).dot(way) / whole).clamp(0.0, 1.0)
    }

    /// Does this for three corners. If they are on a line, only the first two count.
    fn on_triangle(&mut self) -> Spot {
        let [one, two, three, _] = self.corners.map(|corner| corner.step);
        let normal = (two - one).cross(three - one);
        let is_flat = normal.along(normal) <= SIMULATION.arena_depths.flat as f32;
        let nearest = Nearest::new([one, two, three]).filter(|_| !is_flat);
        if let Some(nearest) = nearest {
            return self.keep(&nearest);
        }
        self.count = 2;
        self.on_line()
    }

    /// Does this for four corners. If they are on a plane, only the first three count. Between them all, nothing is left of the way.
    fn in_solid(&mut self) -> Spot {
        let [one, two, three, last] = self.corners.map(|corner| corner.step);
        let height = (two - one)
            .cross(three - one)
            .unit()
            .along(last - one)
            .abs();
        if height < SIMULATION.arena_depths.thin as f32 || height.is_nan() {
            self.count = 3;
            return self.on_triangle();
        }
        let mut best: Option<(f32, Nearest)> = None;
        for (side, other) in SIDES {
            let Some(nearest) = self.behind(side, other) else {
                continue;
            };
            let far = nearest.place.dot(nearest.place);
            if best.as_ref().is_none_or(|(least, _)| far < *least) {
                best = Some((far, nearest));
            }
        }
        best.map_or_else(Spot::default, |(_, nearest)| self.keep(&nearest))
    }

    /// Returns the place of a side that is nearest to nothing, if the corner that is not on it is on the other side of it.
    fn behind(&self, side: [usize; 3], other: usize) -> Option<Nearest> {
        let corners = side.map(|corner| self.corners[corner].step);
        let [from, to, end] = corners;
        let normal = (to - from).cross(end - from);
        let same = normal.dot(from) * normal.dot(self.corners[other].step);
        if same < SIMULATION.arena_depths.outside as f32 {
            return None;
        }
        let nearest = Nearest::new(corners)?;
        Some(Nearest {
            picks: nearest.picks.map(|pick| side[pick]),
            ..nearest
        })
    }

    /// Keeps only the corners that a place is between, and returns that place.
    fn keep(&mut self, nearest: &Nearest) -> Spot {
        let old = self.corners;
        for (corner, pick) in self.corners.iter_mut().zip(nearest.picks) {
            *corner = old[pick];
        }
        self.count = nearest.count;
        nearest.place
    }
}
