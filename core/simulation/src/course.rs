//! What the player does from one picture of the page to the next (docs/app.md).
//!
//! The page tells where the mouse was at each picture and at each stroke, and when. A frame of a game is shorter than a picture, so the mouse goes evenly
//! between these places, and each stroke counts in the frame in which it was.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

#[cfg(test)]
mod tests;

use contracts::run::{Key, Stroke, Turn};
use std::f64::consts::TAU;

/// Where the mouse was at some time.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Spot {
    /// When that was, in seconds of the player.
    time: f64,
    /// Where the player looked: to the right of the x axis and up.
    pub view: [f64; 2],
    /// How many steps the mouse had gone to the right since the run began.
    pub steps: f64,
    /// When what the player saw then was, in seconds of the player.
    pub seen: f64,
}

impl Spot {
    /// Returns where the mouse is at a time on its even way to a later place. The view turns to the nearer side.
    fn towards(self, goal: Self, time: f64) -> Self {
        let share = (time - self.time) / (goal.time - self.time);
        let between = |from: f64, to: f64| from + (to - from) * share;
        let ([yaw, pitch], [right, up]) = (self.view, goal.view);
        let turn = right - yaw;
        Self {
            time,
            view: [
                between(yaw, yaw + turn - (turn / TAU).round() * TAU),
                between(pitch, up),
            ],
            steps: between(self.steps, goal.steps),
            seen: between(self.seen, goal.seen),
        }
    }
}

/// Something that the page has told.
#[derive(Debug, Clone, Copy)]
struct Note {
    /// Where the mouse was then.
    spot: Spot,
    /// The key that the player has pressed or let go of then. Otherwise it was a picture.
    stroke: Option<Stroke>,
}

/// The way of the mouse and the keys on it.
#[derive(Debug, Default)]
pub(crate) struct Course {
    /// What the page has told in the last turns, in its order.
    notes: Vec<Note>,
    /// How many of these the frames before the last one have passed, and how many that one has passed too.
    passed: [usize; 2],
    /// Where the mouse is now.
    now: Spot,
    /// Where it was at the last picture.
    last: Spot,
    /// Whether the page has told something yet.
    has_begun: bool,
}

impl Course {
    /// Hears a turn, and forgets what has been passed. The run begins where the mouse is first. A stroke that does not say when it was came right after what
    /// is before it. If nothing says how the mouse goes, it is at its new place from the first frame on.
    pub(crate) fn hear(&mut self, turn: &Turn) {
        let Turn {
            until,
            yaw,
            pitch,
            steps,
            ..
        } = *turn;
        let goal = Spot {
            time: until,
            view: [yaw, pitch],
            steps,
            seen: turn.seen.unwrap_or(until),
        };
        let first = turn.strokes.iter().find_map(|stroke| stroke.at);
        if !std::mem::replace(&mut self.has_begun, true) {
            let view = first.map_or(goal.view, |at| [at.yaw, at.pitch]);
            self.last = Spot {
                view,
                ..Spot::default()
            };
            self.now = self.last;
        }
        self.notes.drain(..self.passed[1]);
        self.passed = [0; 2];
        let last = std::mem::replace(&mut self.last, goal);
        let mut spot = last;
        self.notes.extend(turn.strokes.iter().map(|stroke| {
            if let Some(at) = stroke.at {
                let time = at.time.min(until).max(spot.time);
                let seen = if until > last.time {
                    last.towards(goal, time).seen
                } else {
                    goal.seen
                };
                spot = Spot {
                    time,
                    view: [at.yaw, at.pitch],
                    steps: at.steps,
                    seen,
                };
            }
            Note {
                spot,
                stroke: Some(*stroke),
            }
        }));
        let jump = Spot {
            time: last.time,
            seen: last.seen,
            ..goal
        };
        let jump = (first.is_none() && !turn.glides).then_some(jump);
        let spots = jump.into_iter().chain([goal]);
        self.notes
            .extend(spots.map(|spot| Note { spot, stroke: None }));
    }

    /// Goes on by a frame. With this one, so many are left until the end of what the page has told.
    pub(crate) fn step(&mut self, left: usize) {
        let is_last = left <= 1;
        let time = if is_last {
            self.last.time
        } else {
            self.now.time + (self.last.time - self.now.time) / left as f64
        };
        let [_, first] = self.passed;
        let ahead = self.notes[first..].iter();
        let end = first
            + ahead
                .take_while(|note| is_last || note.spot.time <= time)
                .count();
        self.passed = [first, end];
        let from = self.notes[first..end]
            .last()
            .map_or(self.now, |note| note.spot);
        self.now = self
            .notes
            .get(end)
            .map_or(from, |note| from.towards(note.spot, time));
    }

    /// Returns what the player has pressed or let go of in this frame, in that order.
    pub(crate) fn strokes(&self) -> impl Iterator<Item = Stroke> {
        let [first, end] = self.passed;
        self.notes[first..end].iter().filter_map(|note| note.stroke)
    }

    /// Tells whether a key is held at the end of this frame. Where no stroke says when that began or ended, it is as the turn says.
    pub(crate) fn holds(&self, key: Key, index: usize, is_held: bool) -> bool {
        let find = |note: &Note| {
            note.stroke
                .filter(|stroke| stroke.at.is_some() && (stroke.key, stroke.index) == (key, index))
        };
        let (past, ahead) = self.notes.split_at(self.passed[1]);
        let last = past
            .iter()
            .rev()
            .find_map(find)
            .map(|stroke| stroke.is_down);
        last.or_else(|| ahead.iter().find_map(find).map(|stroke| !stroke.is_down))
            .unwrap_or(is_held)
    }

    /// Returns where the mouse is now.
    pub(crate) fn now(&self) -> Spot {
        self.now
    }
}
