//! A tree of the boxes around bodies that never change, like the library of shapes of the games has one. A line only has to look at those bodies whose boxes it gets to, and not at all of them.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::{Room, near};
use geometry::space::Point;

/// How many parts a branch has at most. Their boxes are tested together, and processors do two or four of these numbers at a time.
const PARTS: usize = 4;

/// The tree.
#[derive(Debug, Clone, Default)]
pub(super) struct Grove {
    /// All branches, each before those that it consists of.
    branches: Vec<Branch>,
    /// The places of the bodies whose boxes have no numbers, so each line may get to them.
    unknown: Vec<usize>,
}

/// Some bodies that are close to each other, in up to four parts.
#[derive(Debug, Clone)]
struct Branch {
    /// The smallest and the largest numbers of the boxes around all that counts as near its parts, along each axis and then for each part. A part that is not there
    /// has a box that nothing gets to.
    rooms: [[[f64; PARTS]; 3]; 2],
    /// What its parts are.
    parts: [Part; PARTS],
}

/// A part of a branch.
#[derive(Debug, Clone, Copy, Default)]
enum Part {
    /// There is none.
    #[default]
    Nothing,
    /// The branch with a place.
    Branch(usize),
    /// The body with a place.
    Body(usize),
}

/// A line that looks for bodies.
#[derive(Debug, Clone, Copy)]
pub(super) struct Line {
    /// Where it begins.
    from: [f64; 3],
    /// The inverse of each part of its direction.
    inverse: [f64; 3],
}

impl Line {
    /// Returns a line from a place in a direction, which is given by the inverse of each of its parts.
    pub fn new(from: Point, inverse: Point) -> Self {
        let [from, inverse] = [from, inverse].map(Point::axes);
        Self { from, inverse }
    }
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

impl Branch {
    /// Returns a branch without any parts.
    fn empty() -> Self {
        Self {
            rooms: [[[f64::INFINITY; PARTS]; 3], [[f64::NEG_INFINITY; PARTS]; 3]],
            parts: [Part::default(); PARTS],
        }
    }

    /// Puts something with a box around all that counts as near it into it.
    fn put(&mut self, place: usize, room: Room, part: Part) {
        for (own, corner) in self.rooms.iter_mut().zip(room) {
            for (axis, end) in own.iter_mut().zip(corner.axes()) {
                axis[place] = end;
            }
        }
        self.parts[place] = part;
    }

    /// Returns how far it is to each of its parts on a line, like [`super::way_to`] does for one box. That is not a number if the line misses it.
    fn ways(&self, line: &Line) -> [f64; PARTS] {
        let [lows, highs] = &self.rooms;
        let (mut start, mut end) = ([0.0_f64; PARTS], [f64::INFINITY; PARTS]);
        for axis in 0..3 {
            let (from, inverse) = (line.from[axis], line.inverse[axis]);
            for part in 0..PARTS {
                let low = (lows[axis][part] - from) * inverse;
                let high = (highs[axis][part] - from) * inverse;
                start[part] = start[part].max(low.min(high));
                end[part] = end[part].min(low.max(high));
            }
        }
        std::array::from_fn(|part| {
            if start[part] <= end[part] {
                start[part]
            } else {
                f64::NAN
            }
        })
    }

    /// Tells which of its parts a box touches.
    fn meets(&self, room: &[[f64; 3]; 2]) -> [bool; PARTS] {
        let [lows, highs] = &self.rooms;
        let mut is_met = [true; PARTS];
        for axis in 0..3 {
            for part in 0..PARTS {
                is_met[part] &=
                    lows[axis][part] <= room[1][axis] && room[0][axis] <= highs[axis][part];
            }
        }
        is_met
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

/// Divides some bodies into two halves along the axis on which their middles are the farthest apart.
fn halve<'a>(rooms: &[Room], own: &'a mut [usize]) -> [&'a mut [usize]; 2] {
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
    let (first, second) = own.split_at_mut(own.len().div_ceil(2));
    [first, second]
}

impl Grove {
    /// Builds the tree for the boxes around some bodies.
    pub fn new(rooms: &[Room]) -> Self {
        let is_known = |body: &usize| {
            let corners = rooms[*body].iter();
            corners.flat_map(|corner| corner.axes()).all(f64::is_finite)
        };
        let (mut known, unknown): (Vec<_>, _) = (0..rooms.len()).partition(is_known);
        let mut grove = Self {
            branches: Vec::new(),
            unknown,
        };
        if !known.is_empty() {
            grove.divide(rooms, &mut known);
        }
        grove
    }

    /// Adds a branch with some bodies and all that it consists of, and returns its place.
    fn divide(&mut self, rooms: &[Room], own: &mut [usize]) -> usize {
        let place = self.branches.len();
        self.branches.extend([Branch::empty()]);
        let [first, second] = halve(rooms, own);
        let quarters = [first, second].map(|half| halve(rooms, half));
        for (number, part) in quarters.into_iter().flatten().enumerate() {
            let Some(room) = part.iter().map(|body| rooms[*body]).reduce(around) else {
                continue;
            };
            let what = match part {
                [body] => Part::Body(*body),
                _ => Part::Branch(self.divide(rooms, part)),
            };
            self.branches[place].put(number, near(room), what);
        }
        place
    }

    /// Returns what a line meets first, if that is not farther away than a limit. It gets what it meets of a body that is not farther away than something. The
    /// nearest part of a branch comes first, so that the others often do not count any more.
    pub fn first<T>(
        &self,
        limit: f64,
        line: &Line,
        meet: impl Fn(usize) -> Option<(f64, T)>,
    ) -> First<T> {
        let mut first = None;
        for body in &self.unknown {
            take(&mut first, *body, meet(*body));
        }
        let mut waiting = [(Part::default(), 0.0); PARTS * usize::BITS as usize];
        let mut count = 0;
        if !self.branches.is_empty() {
            (waiting[0], count) = ((Part::Branch(0), 0.0), 1);
        }
        while count > 0 {
            count -= 1;
            let (part, way) = waiting[count];
            if way > most(&first, limit) {
                continue;
            }
            match part {
                Part::Nothing => {}
                Part::Body(body) => take(&mut first, body, meet(body)),
                Part::Branch(place) => {
                    let branch = &self.branches[place];
                    let begin = count;
                    for (part, way) in branch.parts.iter().zip(branch.ways(line)) {
                        if way <= most(&first, limit) {
                            let mut at = count;
                            while at > begin && waiting[at - 1].1 < way {
                                waiting[at] = waiting[at - 1];
                                at -= 1;
                            }
                            waiting[at] = (*part, way);
                            count += 1;
                        }
                    }
                }
            }
        }
        first.filter(|(way, ..)| *way <= limit)
    }

    /// Tells whether something is so for any body in those parts to which something gets.
    fn any(
        &self,
        gets_to: impl Fn(&Branch) -> [bool; PARTS],
        is_so: impl Fn(usize) -> bool,
    ) -> bool {
        if self.unknown.iter().any(|body| is_so(*body)) {
            return true;
        }
        let mut waiting = [0; PARTS * usize::BITS as usize];
        let mut count = usize::from(!self.branches.is_empty());
        while count > 0 {
            count -= 1;
            let branch = &self.branches[waiting[count]];
            for (part, is_open) in branch.parts.iter().zip(gets_to(branch)) {
                match part {
                    Part::Body(body) if is_open && is_so(*body) => return true,
                    Part::Branch(place) if is_open => {
                        waiting[count] = *place;
                        count += 1;
                    }
                    _ => {}
                }
            }
        }
        false
    }

    /// Tells whether something is so for any body with a box that a line reaches within a length.
    pub fn any_on(&self, line: &Line, length: f64, is_so: impl Fn(usize) -> bool) -> bool {
        self.any(|branch| branch.ways(line).map(|way| way <= length), is_so)
    }

    /// Tells whether anything has a box that touches another one, or one without numbers.
    pub fn any_in(&self, room: &Room) -> bool {
        let room = room.map(Point::axes);
        self.any(|branch| branch.meets(&room), |_| true)
    }
}

#[cfg(test)]
mod tests;
