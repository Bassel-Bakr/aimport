//! The order in which the engine hears of all bodies that something is in before its way: that of the library of shapes, and then that of its own
//! sort (0x142ae72c0 and 0x142ae6db0 in KovaaKs). It decides between two that are equally in the way. What only touches something on the way and
//! what stops it later are in the same list, and move the others in it.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::Order;
use crate::PHYSICS;
use geometry::maths::Maths;
use geometry::space::Point;
use std::cmp::Ordering;

/// For how many bodies there is room.
const ROOM: usize = 512;

/// How a way meets something.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) enum Kind {
    /// It begins in it.
    #[default]
    Inside,
    /// It is stopped by it later.
    Ahead,
    /// It only touches it.
    Touched,
}

/// Something that a way meets.
#[derive(Debug, Clone, Copy, Default)]
struct Found {
    /// Its number, among the bodies or among what stops nothing.
    number: usize,
    /// The part of the way before it.
    time: f32,
    /// How the way meets it.
    kind: Kind,
}

/// Some things that a way meets.
#[derive(Debug, Clone, Copy)]
pub(super) struct Pile {
    /// All of them, and then nothing.
    all: [Found; ROOM],
    /// How many there are.
    count: usize,
}

/// Tells whether one thing may stay before another one: if it is met before that. Of two at the same place, what stops the way comes last
/// (0x142ae72c0).
fn may_stay(one: &Found, other: &Found) -> bool {
    let stops = [one, other].map(|found| found.kind != Kind::Touched);
    if one.time == other.time {
        stops[0] == stops[1] || stops[1]
    } else {
        one.time < other.time
    }
}

/// Sorts a short list: takes the last one of those that come last, and puts it at the end.
fn select(list: &mut [Found]) {
    for end in (1..list.len()).rev() {
        let last = (1..=end).fold(0, |last, next| {
            if may_stay(&list[last], &list[next]) {
                next
            } else {
                last
            }
        });
        list.swap(last, end);
    }
}

/// Lets a body of a heap sink until none below it comes later (0x142ae6db0).
fn sink(heap: &mut [Found], start: usize) {
    let mut own = start;
    while 2 * own + 1 < heap.len() {
        let left = 2 * own + 1;
        let is_left = left + 1 >= heap.len() || may_stay(&heap[left + 1], &heap[left]);
        let next = if is_left { left } else { left + 1 };
        if !may_stay(&heap[own], &heap[next]) {
            return;
        }
        heap.swap(own, next);
        own = next;
    }
}

/// Sorts a list with a heap (0x142ae6db0).
fn heap(list: &mut [Found]) {
    for start in (0..list.len() / 2).rev() {
        sink(list, start);
    }
    for end in (1..list.len()).rev() {
        list.swap(0, end);
        sink(&mut list[..end], 0);
    }
}

/// Sorts a list as the engine does. A long one is divided at its middle one, but only so many times in a row (0x142ae72c0).
fn sort(list: &mut [Found], rounds: u32) {
    let count = list.len();
    if count < 2 {
        return;
    }
    if rounds == 0 {
        return heap(list);
    }
    if count <= PHYSICS.obstacles_solids.short {
        return select(list);
    }
    list.swap(0, count / 2);
    let (mut left, mut right) = (0, count);
    loop {
        left += 1;
        while left < count && !may_stay(&list[0], &list[left]) {
            left += 1;
        }
        right -= 1;
        while right > 0 && !may_stay(&list[right], &list[0]) {
            right -= 1;
        }
        if left > right {
            break;
        }
        list.swap(left, right);
    }
    list.swap(0, right);
    sort(&mut list[..right], rounds - 1);
    sort(&mut list[left..], rounds - 1);
}

impl Default for Pile {
    /// Begins without any.
    fn default() -> Self {
        Self {
            all: [Found::default(); ROOM],
            count: 0,
        }
    }
}

impl Pile {
    /// Adds something with its number and the part of the way before it. There is room for more than can be in one place, and what comes after that is
    /// forgotten.
    pub fn add(&mut self, number: usize, time: f64, kind: Kind) {
        if self.count < ROOM {
            self.all[self.count] = Found {
                number,
                time: time as f32,
                kind,
            };
            self.count += 1;
        }
    }

    /// Puts all of them in the order in which the engine hears of them on a way.
    pub fn arrange(&mut self, order: &Order, way: Point) {
        self.all[..self.count].sort_unstable_by(|one, other| {
            let [own, next] = [one, other].map(|found| (found.kind == Kind::Touched, found.number));
            match own == next {
                true => Ordering::Equal,
                false if order.leads([own, next], way) => Ordering::Less,
                false => Ordering::Greater,
            }
        });
        self.cut();
        let log = (self.count as f32).logarithm();
        sort(&mut self.all[..self.count], (log + log) as u32);
    }

    /// Keeps only what is not behind the nearest thing that stops the way, and puts that at the end. The library of shapes only looks as far as the
    /// nearest one that it knows, and fills the gap of what turns out to be farther with the last one (0x180052110 and 0x180050b80).
    fn cut(&mut self) {
        let mut nearest: Option<Found> = None;
        let mut count = 0;
        for index in 0..self.count {
            let found = self.all[index];
            if nearest.is_some_and(|nearest| found.time > nearest.time) {
                continue;
            }
            if found.kind == Kind::Ahead {
                nearest = Some(found);
            } else {
                self.all[count] = found;
                count += 1;
            }
        }
        self.count = count;
        if let Some(nearest) = nearest {
            self.close(nearest);
        }
    }

    /// Takes away what is behind something that stops the way, and adds that.
    fn close(&mut self, nearest: Found) {
        let mut index = 0;
        while index < self.count {
            if self.all[index].time <= nearest.time {
                index += 1;
            } else {
                self.count -= 1;
                self.all[index] = self.all[self.count];
            }
        }
        self.all[self.count] = nearest;
        self.count += 1;
    }

    /// Returns the numbers of all bodies that the way begins in.
    pub fn inside(&self) -> impl Iterator<Item = usize> {
        self.all[..self.count]
            .iter()
            .filter(|found| found.kind == Kind::Inside)
            .map(|found| found.number)
    }

    /// Tells whether the way begins in several bodies, so that their order counts.
    pub fn is_deep(&self) -> bool {
        self.inside().nth(1).is_some()
    }
}
