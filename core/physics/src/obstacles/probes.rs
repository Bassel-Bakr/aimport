//! What goes through the tree of the library of shapes to find the bodies of a map, and which boxes there it gets into (0x1800d05d0 and 0x1800d0a30 in
//! `PhysX3_x64.dll` of KovaaKs). That only matters if a box has no numbers. Else, whoever meets a body also gets into all boxes around it.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::Capsule;
use super::order::Room;
use crate::PHYSICS;
use geometry::space::{Point, Rotation};
use std::array;

/// A search through the tree.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Probe {
    /// A box along the axes of the map that goes a way: a line, or what is around something that moves. A capsule or a box without a turn that stays
    /// where it is, is one too (0x1800d2380, 0x1800d2a70, 0x1800d1cb0 and 0x1800d19d0).
    Way {
        /// Where its middle is first.
        from: Point,
        /// Where it leads from there.
        way: Point,
        /// Half of the lengths of the box.
        half: Point,
    },
    /// A ball that stays where it is (0x1800d2060).
    Ball {
        /// Its middle.
        middle: Point,
        /// Its radius.
        radius: f64,
    },
    /// A turned box, or the one around another body with flat sides, that stays where it is (0x1800d30e0).
    Block {
        /// Its middle.
        middle: Point,
        /// The directions of its axes.
        axes: [Point; 3],
        /// Half of its lengths along these.
        half: [f64; 3],
    },
}

/// Returns a direction with all parts above 0.
fn positive(way: Point) -> Point {
    Point::from(way.axes().map(f64::abs))
}

/// Tells whether a box gets into another one on a way, for the middle and half of the lengths of the other one. All comparisons have to hold, so it
/// never does without numbers.
fn passes([from, way]: [Point; 2], [middle, half]: [Point; 2]) -> bool {
    let (starts, ends) = (from.axes(), (from + way).axes());
    let (middles, halves) = (middle.axes(), half.axes());
    let is_level = |axis: usize| {
        let (low, high) = (starts[axis].min(ends[axis]), starts[axis].max(ends[axis]));
        middles[axis] - halves[axis] <= high && low <= middles[axis] + halves[axis]
    };
    let beside = positive((from - middle).cross(way)).axes();
    let long = positive(way).axes();
    let is_beside = |axis: usize| {
        let [one, other] = [(axis + 1) % 3, (axis + 2) % 3];
        beside[axis] <= halves[one] * long[other] + long[one] * halves[other]
    };
    (0..3).all(|axis| is_level(axis) && is_beside(axis))
}

/// Tells whether nothing keeps a turned box and one along the axes of the map apart, for the step from the middle of the second one to that of the first
/// one. A number that is none keeps nothing apart.
fn meets(step: Point, axes: [Point; 3], half: [f64; 3], room: [f64; 3]) -> bool {
    let thicker = PHYSICS.obstacles_order.thicker;
    let turn = axes.map(|axis| axis.axes().map(|part| part.abs() + thicker));
    let steps = step.axes();
    let apart = |axis: usize| {
        steps[axis].abs() > room[axis] + (0..3).map(|own| half[own] * turn[own][axis]).sum::<f64>()
    };
    let apart_there = |own: usize| {
        step.dot(axes[own]).abs()
            > half[own] + (0..3).map(|axis| room[axis] * turn[own][axis]).sum::<f64>()
    };
    let apart_beside = |axis: usize, own: usize| {
        let [one, other] = [(axis + 1) % 3, (axis + 2) % 3];
        let [next, last] = [(own + 1) % 3, (own + 2) % 3];
        let parts = axes[own].axes();
        let far = (steps[other] * parts[one] - steps[one] * parts[other]).abs();
        far > room[one] * turn[own][other]
            + room[other] * turn[own][one]
            + half[next] * turn[last][axis]
            + half[last] * turn[next][axis]
    };
    !(0..3).any(apart)
        && !(0..3).any(apart_there)
        && !(0..9).any(|pair| apart_beside(pair / 3, pair % 3))
}

impl Probe {
    /// Returns the search of a line.
    pub fn line(from: Point, way: Point) -> Self {
        let half = Point::default();
        Self::Way { from, way, half }
    }

    /// Returns that of a capsule on a way.
    pub fn moving(capsule: &Capsule, way: Point) -> Self {
        let half = Point::from(capsule.reach()) * PHYSICS.obstacles_order.larger;
        let from = capsule.middle;
        Self::Way { from, way, half }
    }

    /// Returns that of a capsule that stays where it is.
    pub fn staying(capsule: &Capsule) -> Self {
        let Capsule {
            middle,
            radius,
            half,
            ..
        } = *capsule;
        if half <= radius {
            return Self::Ball { middle, radius };
        }
        let [low, high] = capsule.ends(Point::default());
        let larger = radius * PHYSICS.obstacles_order.larger;
        Self::Way {
            from: low,
            way: high - low,
            half: Point::new(larger, larger, larger),
        }
    }

    /// Returns that of a box that is turned somehow and stays where it is, or of the box around another body with flat sides, which always counts as turned.
    pub fn block(middle: Point, turn: Rotation, half: Point, is_box: bool) -> Self {
        let numbers = &PHYSICS.obstacles_order;
        let axes = turn.axes();
        let half = (half * numbers.larger).axes();
        if is_box && turn.w.abs() >= numbers.straight {
            let reach = axes
                .iter()
                .zip(half)
                .fold(Point::default(), |sum, (axis, half)| {
                    sum + positive(*axis) * half
                });
            return Self::Way {
                from: middle,
                way: Point::default(),
                half: reach,
            };
        }
        Self::Block { middle, axes, half }
    }

    /// Tells whether it gets into a box of the tree.
    pub(super) fn opens(&self, [low, high]: Room) -> bool {
        let (middle, room) = ((low + high) * 0.5, (high - low) * 0.5);
        match *self {
            Self::Way { from, way, half } => passes([from, way], [middle, room + half]),
            Self::Ball {
                middle: own,
                radius,
            } => {
                let step = (own - middle).axes();
                let sizes = room.axes();
                let gaps: [f64; 3] = array::from_fn(|axis| {
                    let (step, size) = (step[axis], sizes[axis]);
                    let nearest = if step < size { step } else { size };
                    step - if nearest > -size { nearest } else { -size }
                });
                gaps.iter().map(|gap| gap * gap).sum::<f64>() <= radius * radius
            }
            Self::Block {
                middle: own,
                axes,
                half,
            } => meets(own - middle, axes, half, room.axes()),
        }
    }
}
