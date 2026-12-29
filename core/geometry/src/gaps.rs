//! The gap between two convex bodies, each given by its corners.
//!
//! All steps from a corner of one to a corner of the other have a convex body around them too, and the gap is its point that is
//! nearest to nothing. Wolfe's algorithm finds that one: it goes on to better and better corners until there is none.

use crate::GEOMETRY;
use crate::space::Point;

/// The most corners that a point in space is ever between.
const MOST: usize = 4;

/// Some corners, and how much of each makes the point between them that is nearest to nothing.
#[derive(Clone, Copy)]
struct Between {
    /// The corners, of which only the first ones count.
    corners: [Point; MOST],
    /// The corner of the other body in each of them.
    others: [Point; MOST],
    /// The share of each corner.
    shares: [f64; MOST],
    /// How many count.
    count: usize,
}

/// Returns the corner that is farthest in a direction.
fn farthest(corners: &[Point], way: Point) -> Point {
    let mut best = (f64::NEG_INFINITY, Point::default());
    for corner in corners {
        let far = way.dot(*corner);
        if far > best.0 {
            best = (far, *corner);
        }
    }
    best.1
}

/// Solves equations with as many unknown numbers. One that the others already decide becomes 0.
fn solve<const N: usize>(mut rows: [[f64; N]; N], mut right: [f64; N]) -> [f64; N] {
    let whole: [f64; N] = std::array::from_fn(|index| rows[index][index]);
    let mut is_known = [false; N];
    for column in 0..N {
        let scale = rows[column][column];
        if scale <= GEOMETRY.gaps.flat * whole[column] {
            continue;
        }
        is_known[column] = true;
        for row in (0..N).filter(|row| *row != column) {
            let part = rows[row][column] / scale;
            for index in 0..N {
                rows[row][index] -= part * rows[column][index];
            }
            right[row] -= part * right[column];
        }
    }
    std::array::from_fn(|index| {
        if is_known[index] {
            right[index] / rows[index][index]
        } else {
            0.0
        }
    })
}

impl Between {
    /// Tells whether the corners that count, and their shares, are the same as those of another one. Each further step then leads to the same again.
    fn is_like(&self, other: &Self) -> bool {
        let count = self.count;
        count == other.count
            && self.shares[..count] == other.shares[..count]
            && self.corners[..count] == other.corners[..count]
            && self.others[..count] == other.others[..count]
    }

    /// Returns the point that the shares make.
    fn point(&self) -> Point {
        self.sum(&self.corners)
    }

    /// Returns the sum of the shares of some points.
    fn sum(&self, points: &[Point; MOST]) -> Point {
        let parts = points.iter().zip(self.shares).take(self.count);
        parts.fold(Point::default(), |sum, (point, share)| sum + *point * share)
    }

    /// Returns the shares of the point nearest to nothing on the line, plane or space through the corners. Some may be below 0.
    fn ideal(&self) -> [f64; MOST] {
        let [one, two, three] = match self.count {
            0 | 1 => [0.0; MOST - 1],
            2 => {
                let [one] = self.parts();
                [one, 0.0, 0.0]
            }
            3 => {
                let [one, two] = self.parts();
                [one, two, 0.0]
            }
            _ => self.parts(),
        };
        [1.0 - one - two - three, one, two, three]
    }

    /// Returns how much of each edge from the first corner to one of the next ones leads to that point.
    fn parts<const EDGES: usize>(&self) -> [f64; EDGES] {
        let [first, others @ ..] = self.corners;
        let edges: [Point; EDGES] = std::array::from_fn(|index| others[index] - first);
        solve(
            edges.map(|edge| edges.map(|other| edge.dot(other))),
            edges.map(|edge| -edge.dot(first)),
        )
    }

    /// Forgets the corners without a share.
    fn tidy(&mut self) {
        let mut kept = 0;
        for index in 0..self.count {
            if self.shares[index] > GEOMETRY.gaps.flat {
                self.corners[kept] = self.corners[index];
                self.others[kept] = self.others[index];
                self.shares[kept] = self.shares[index];
                kept += 1;
            }
        }
        self.count = kept;
    }

    /// Goes to the point nearest to nothing between the corners, and forgets those that it does not need for that.
    fn settle(&mut self) {
        loop {
            let ideal = self.ideal();
            let mut part = 1.0_f64;
            for (share, wish) in self.shares.iter().zip(ideal).take(self.count) {
                if wish < 0.0 {
                    part = part.min(share / (share - wish));
                }
            }
            for (share, wish) in self.shares.iter_mut().zip(ideal).take(self.count) {
                *share += part * (wish - *share);
            }
            self.tidy();
            if part >= 1.0 {
                return;
            }
        }
    }
}

/// Returns the corners between which the shortest step from one body to another is.
fn between(one: &[Point], other: &[Point]) -> Between {
    let step = |way: Point| {
        let far = farthest(other, way * -1.0);
        (far - farthest(one, way), far)
    };
    let (first, there) = step(Point::new(1.0, 0.0, 0.0));
    let mut between = Between {
        corners: [first; MOST],
        others: [there; MOST],
        shares: [1.0, 0.0, 0.0, 0.0],
        count: 1,
    };
    for _ in 0..GEOMETRY.gaps.rounds {
        let nearest = between.point();
        let (next, there) = step(nearest);
        let is_best = nearest.dot(nearest - next) <= GEOMETRY.gaps.rounding * nearest.length();
        if is_best || between.count == MOST {
            break;
        }
        let last = between;
        between.corners[between.count] = next;
        between.others[between.count] = there;
        between.shares[between.count] = 0.0;
        between.count += 1;
        between.settle();
        if between.is_like(&last) {
            break;
        }
    }
    between
}

/// Returns the shortest step from one body to another. It is nothing if they touch.
pub fn gap(one: &[Point], other: &[Point]) -> Point {
    gap_to(one, other).0
}

/// Returns the shortest step from one body to another, and where it ends on that one. It is nothing if they touch. If the middles of both are on the
/// same line or plane, three corners or less can decide that, and what is left of the step then is only rounding.
pub fn gap_to(one: &[Point], other: &[Point]) -> (Point, Point) {
    let between = between(one, other);
    let step = between.point();
    let is_none = between.count == MOST || step.length() <= GEOMETRY.gaps.rounding;
    (
        if is_none { Point::default() } else { step },
        between.sum(&between.others),
    )
}
