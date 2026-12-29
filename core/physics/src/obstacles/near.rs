//! Finds what is near somebody who moves, with memory that is used again.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::{Line, Obstacles, Outline, Walkable};
use crate::walking::dot;

/// What somebody at a place has around.
#[derive(Debug, Clone, Copy)]
pub struct Around {
    /// The place.
    pub place: [f64; 2],
    /// How far something may be away from it.
    pub span: f64,
    /// The heights between which something counts.
    pub ends: [f64; 2],
    /// The height of the outlines, or the nearest one that something has.
    pub height: f64,
    /// Slopes that are no walls.
    pub walkable: Option<Walkable>,
}

impl Around {
    /// Tells whether none of the lines of an outline is too far away.
    fn is_near(&self, mut outline: impl Iterator<Item = Line>) -> bool {
        !outline.any(|(normal, distance)| dot(self.place, normal) - distance >= self.span)
    }
}

impl Obstacles {
    /// Replaces some outlines by those of everything that somebody has around.
    pub fn collect_around(&self, around: &Around, found: &mut Near) {
        let near = self
            .between(around.ends)
            .map(|body| body.outline(around.height, around.walkable));
        found.count = 0;
        near.filter(|outline| around.is_near(outline.clone()))
            .for_each(|outline| found.add(outline));
    }
}

impl Obstacles {
    /// Adds the outlines of what somebody has around among the solids that can change.
    pub fn collect_loose(&self, around: &Around, found: &mut Near) {
        let [low, high] = around.ends;
        for body in self
            .bodies
            .loose()
            .filter(|body| body.low.z < high && body.high.z > low)
        {
            let outline = body.outline(around.height, around.walkable);
            if around.is_near(outline.clone()) {
                found.add(outline);
            }
        }
    }
}

/// The outlines near somebody. Those that are no longer near stay in memory for the next ones, so that it only grows
/// until it has held the most that are near at once.
#[derive(Debug, Default)]
pub struct Near {
    /// The outlines that are near, and unused ones.
    outlines: Vec<Outline>,
    /// How many of them are near.
    count: usize,
}

impl Near {
    /// Returns the outlines that are near.
    pub fn all(&self) -> &[Outline] {
        &self.outlines[..self.count]
    }

    /// Adds an outline.
    fn add(&mut self, lines: impl Iterator<Item = Line>) {
        if self.count == self.outlines.len() {
            self.outlines.push(Outline::new());
        }
        let outline = &mut self.outlines[self.count];
        outline.clear();
        outline.extend(lines);
        self.count += 1;
    }
}
