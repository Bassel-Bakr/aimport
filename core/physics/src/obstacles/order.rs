//! The order in which the library of shapes goes through the bodies of a map. It decides between several that a way begins in or meets at the
//! same place (0x1800e3aa0, 0x1800e44a0, 0x1800d2380 and 0x180052110 in the `PhysX3_x64.dll` of both games).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::probes::Probe;
use crate::PHYSICS;
use geometry::space::Point;
use std::ops::Range;

/// The box around a body, as its lowest and its highest corner.
pub(super) type Room = [Point; 2];

/// A tree of the bodies of a map, whose groups each consist of two smaller ones.
#[derive(Debug, Clone, Default)]
pub(super) struct Order {
    /// All groups, each after the one that it is a part of.
    groups: Vec<Group>,
    /// The smallest group of each body, and its place among all bodies.
    places: Vec<[usize; 2]>,
    /// The same of what stops nothing.
    guests: Vec<[usize; 2]>,
}

/// Some bodies that are close to each other.
#[derive(Debug, Clone, Copy)]
struct Group {
    /// The group that it is a part of. The one of all bodies is a part of itself.
    parent: usize,
    /// How many groups it is a part of.
    level: usize,
    /// Whether it is the second part of that group.
    is_second: bool,
    /// The middle of the box around it.
    middle: Point,
    /// That box.
    room: Room,
}

/// Returns a place with the numbers that the library can store.
fn stored(place: Point) -> Point {
    Point::from(place.axes().map(|axis| f64::from(axis as f32)))
}

/// Returns the box that the tree has for a body whose own box has some middle and half of some size.
pub(super) fn room(middle: Point, half: Point) -> Room {
    let half = stored(stored(half) * PHYSICS.obstacles_order.larger);
    [stored(stored(middle) - half), stored(stored(middle) + half)]
}

/// Returns the middle of a box.
fn middle([low, high]: Room) -> Point {
    stored((low + high) * 0.5)
}

/// Returns the box around two others. If one of them has no numbers, only the second one counts, as with the instructions `minps` and `maxps`
/// (0x1800e3aa0).
fn around([low, high]: Room, [other, further]: Room) -> Room {
    let join = |one: Point, other: Point, pick: fn(f64, f64) -> f64| {
        Point::new(
            pick(one.x, other.x),
            pick(one.y, other.y),
            pick(one.z, other.z),
        )
    };
    let least = |one, other| if one < other { one } else { other };
    let most = |one, other| if one > other { one } else { other };
    [join(low, other, least), join(high, further, most)]
}

/// Returns the axis along which the middles of some boxes are the farthest apart, on average (0x1800e3aa0).
fn widest(middles: impl Iterator<Item = Point> + Clone, count: f64) -> usize {
    let mean = middles
        .clone()
        .fold(Point::default(), |sum, middle| sum + middle)
        * count.recip();
    let offs = middles.map(|middle| middle - mean);
    let spread = offs
        .fold(Point::default(), |sum, off| sum + off.scaled(off))
        .axes();
    let level = usize::from(spread[0] < spread[1]);
    if spread[2] > spread[level] { 2 } else { level }
}

/// Moves the bodies that are beyond half of a box along an axis to the front, and returns how many these are (0x1800e44a0).
fn split(bodies: &mut [usize], rooms: &[Room], axis: usize, half: f64) -> usize {
    let mut count = 0;
    for index in 0..bodies.len() {
        if middle(rooms[bodies[index]]).axes()[axis] > half {
            bodies.swap(index, count);
            count += 1;
        }
    }
    count
}

impl Order {
    /// Builds the tree for the boxes around some bodies, in the order in which the game adds them. A group with only a few bodies is not
    /// divided, and one whose bodies are all on one side is halved.
    pub fn new(rooms: &[Room]) -> Self {
        let mut order = Self::default();
        order.places.resize(rooms.len(), [0, 0]);
        let mut bodies = Vec::new();
        bodies.extend(0..rooms.len());
        let all = Group {
            parent: 0,
            level: 0,
            is_second: false,
            middle: Point::default(),
            room: Room::default(),
        };
        if !rooms.is_empty() {
            order.divide(rooms, &mut bodies, 0..rooms.len(), all);
        }
        order
    }

    /// Forgets the places of some bodies, but not that they were there. The others get new numbers without gaps.
    pub fn only(mut self, stays: impl Iterator<Item = bool>) -> Self {
        let mut stays = stays;
        self.places.retain(|_| stays.next().unwrap_or_default());
        self
    }

    /// Keeps what stops nothing apart from the bodies. Both get new numbers without gaps.
    pub fn apart(mut self, is_body: impl Iterator<Item = bool>) -> Self {
        let mut is_body = is_body;
        let all = std::mem::take(&mut self.places).into_iter();
        (self.places, self.guests) = all.partition(|_| is_body.next().unwrap_or_default());
        self
    }

    /// Adds a group with a part of all bodies, and then its own parts.
    fn divide(&mut self, rooms: &[Room], bodies: &mut [usize], part: Range<usize>, group: Group) {
        let own = &mut bodies[part.clone()];
        let whole = own.iter().map(|body| rooms[*body]).reduce(around);
        let half = whole.map(middle).unwrap_or_default();
        let index = self.groups.len();
        let room = whole.unwrap_or_default();
        self.groups.extend([Group {
            middle: half,
            room,
            ..group
        }]);
        let count = own.len();
        if count <= PHYSICS.obstacles_order.leaf {
            for (place, body) in part.clone().zip(own) {
                self.places[*body] = [index, place];
            }
            return;
        }
        let axis = widest(own.iter().map(|body| middle(rooms[*body])), count as f64);
        let beyond = split(own, rooms, axis, half.axes()[axis]);
        let beyond = if beyond == 0 || beyond == count {
            count / 2
        } else {
            beyond
        };
        let cut = part.start + beyond;
        for (is_second, part) in [(false, part.start..cut), (true, cut..part.end)] {
            let group = Group {
                parent: index,
                level: group.level + 1,
                is_second,
                middle: half,
                room,
            };
            self.divide(rooms, bodies, part, group);
        }
    }

    /// Tells whether a search gets to a thing in the tree, by the boxes of all groups around that. It always does, unless something without numbers makes
    /// one of these smaller or takes its numbers. The thing is a number, and whether that is one of those that stop nothing.
    pub fn opens(&self, (is_guest, number): (bool, usize), probe: &Probe) -> bool {
        let Some([mut own, _]) = if is_guest { &self.guests } else { &self.places }
            .get(number)
            .copied()
        else {
            return true;
        };
        while probe.opens(self.groups[own].room) {
            if self.groups[own].level == 0 {
                return true;
            }
            own = self.groups[own].parent;
        }
        false
    }

    /// Tells whether a way gets to one body before another one. Bodies that came later than the tree are after all others.
    pub fn is_before(&self, one: usize, other: usize, way: Point) -> bool {
        self.leads([(false, one), (false, other)], way)
    }

    /// Tells whether a way gets to the first of two things before the other one. Each is a number, and whether that is one of those that stop
    /// nothing. Of two parts of a group, the way begins with the one that is behind along it.
    pub fn leads(&self, [one, other]: [(bool, usize); 2], way: Point) -> bool {
        let spot = |(is_guest, number): (bool, usize)| {
            if is_guest { &self.guests } else { &self.places }
                .get(number)
                .copied()
        };
        let ([mut own, place], [mut next, further]) = match [spot(one), spot(other)] {
            [Some(own), Some(next)] => (own, next),
            [None, None] => return one < other,
            [own, _] => return own.is_some(),
        };
        if own == next {
            return place < further;
        }
        loop {
            let [here, there] = [own, next].map(|index| self.groups[index]);
            if here.level == there.level && here.parent == there.parent {
                let ahead = there.middle - here.middle;
                return if there.is_second {
                    ahead.dot(way) > 0.0
                } else {
                    ahead.dot(way) >= 0.0
                };
            }
            if here.level >= there.level {
                own = here.parent;
            }
            if there.level >= here.level {
                next = there.parent;
            }
        }
    }

    /// Returns what counts of all that a way meets. Each comes with the number of its body and how far along the way it is, which is less than
    /// nothing if the way begins that deep in it. The first body in which it begins counts, whatever the depth. Without one, the nearest place
    /// does, and the last one of several that are equally near (0x180052110 and 0x1800519b0).
    pub fn first<T>(&self, way: Point, met: impl Iterator<Item = (usize, f64, T)>) -> Option<T> {
        let first = met.reduce(|best, next| {
            let is_before = self.is_before(best.0, next.0, way);
            let stays = match [best.1 < 0.0, next.1 < 0.0] {
                [true, true] => is_before,
                [false, false] => best.1 < next.1 || best.1 == next.1 && !is_before,
                [is_in, _] => is_in,
            };
            if stays { best } else { next }
        });
        first.map(|(_, _, found)| found)
    }
}
