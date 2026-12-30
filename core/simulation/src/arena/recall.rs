//! The abilities that take a character back to where it was some time ago (0x14103f8b0, 0x1410400e0, 0x1410402a0, 0x14103fb80 and
//! 0x14103f5a0 in KovaaKs, docs/porting-followup.md, C-107).
//!
//! Each of them remembers the last places, views and healths of its character. On the way back the character follows a curve through these
//! places, while nobody sees, touches or hurts it.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::Arena;
use super::health::single;
use crate::SIMULATION;
use crate::zones::figure::Mind;
use crate::zones::skills::{Deed, Recall, Skills};
use geometry::maths::Maths;
use geometry::space::{Point, Rotation};
use logic::Ledger;
use std::ops::Range;

/// What one of these abilities remembers.
#[derive(Debug, Clone)]
struct Trail {
    /// The number of the ability.
    skill: usize,
    /// What it does.
    recall: Recall,
    /// Where its character was, the oldest place first.
    places: Vec<Point>,
    /// Where it looked then.
    views: Vec<Rotation>,
    /// How much health it had then.
    healths: Vec<f64>,
    /// The oldest health when it forgot these last. The game only counts from 0 again then, so this still stands in its memory (0x14103fce0).
    last: Option<f64>,
    /// The places through which the way back leads.
    path: Vec<Point>,
}

/// What all abilities of a character remember.
#[derive(Debug, Clone)]
pub struct Trails {
    /// That of each ability that takes it back.
    all: Vec<Trail>,
    /// The number of the ability that each timer lets remember something, and when it does that next. Each way back adds one more, and the
    /// older ones go on: the game wants to end them, but looks for them among the timers of the character, while they are among those of the
    /// world (0x1410402a0 and 0x14103f5a0). The numbers of the timers of an ability that is not there any more are free for others.
    dues: Vec<Option<(usize, f64)>>,
    /// Where it writes these timers down.
    ledger: Ledger,
}

/// Returns a turn between two others by the shortest way, where 0 is the first one and 1 the second one (0x141555880).
fn between(first: Rotation, second: Rotation, part: f64) -> Rotation {
    let [from, to] = [first, second].map(|turn| [turn.x, turn.y, turn.z, turn.w]);
    let dot: f64 = from.iter().zip(to).map(|(from, to)| from * to).sum();
    let near = dot.abs();
    let [own, other] = if near >= SIMULATION.arena_recall.straight {
        [1.0 - part, part]
    } else {
        let angle = near.arccosine();
        [1.0 - part, part].map(|part| (part * angle).sine() / angle.sine())
    };
    let other = if dot < 0.0 { -other } else { other };
    let mixed = [0, 1, 2, 3].map(|axis| from[axis] * own + to[axis] * other);
    let length = mixed.iter().map(|part| part * part).sum::<f64>().sqrt();
    let [x, y, z, w] = mixed.map(|part| part / length);
    Rotation { x, y, z, w }
}

/// Returns the direction of a curve at one of the points through which it leads (0x142ba7710).
fn slope(path: &[Point], index: usize) -> Point {
    let (last, next) = (index.saturating_sub(1), (index + 1).min(path.len() - 1));
    let time = ((next - last) as f64).max(SIMULATION.arena_recall.least);
    (path[next] - path[last]) * (1.0 / time)
}

/// Returns a place on the curve through some points, where 0 is the first one and 1 the last one (0x142bb4e90 and 0x140c32b30).
fn along(path: &[Point], part: f64) -> Option<Point> {
    let end = path.len().checked_sub(1)?;
    let key = (part * end as f64).max(0.0);
    let index = key.floor() as usize;
    if index >= end {
        return path.last().copied();
    }
    let part = key - index as f64;
    let (square, cube) = (part * part, part * part * part);
    let place = path[index] * (2.0 * cube - 3.0 * square + 1.0)
        + path[index + 1] * (3.0 * square - 2.0 * cube);
    let bend = slope(path, index) * (cube - 2.0 * square + part)
        + slope(path, index + 1) * (cube - square);
    Some(place + bend)
}

impl Trail {
    /// Begins to remember for an ability.
    fn new(skill: usize, recall: Recall) -> Self {
        let count = recall.places + 2;
        let mut own = Self {
            skill,
            recall,
            places: Vec::new(),
            views: Vec::new(),
            healths: Vec::new(),
            last: None,
            path: Vec::new(),
        };
        own.places.reserve_exact(count);
        own.views.reserve_exact(count);
        own.healths.reserve_exact(count);
        own.path.reserve_exact(count);
        own
    }

    /// Returns the oldest health that it finds in its memory. The game does not ask whether it still counts (0x14103f5a0).
    fn oldest(&self) -> Option<f64> {
        self.healths.first().copied().or(self.last)
    }

    /// Forgets everything (0x14103fce0).
    fn forget(&mut self) {
        self.last = self.oldest();
        self.places.clear();
        self.views.clear();
        self.healths.clear();
    }

    /// Remembers where its character is now, and forgets the oldest place if it knows too many (0x1410400e0).
    fn remember(&mut self, (place, view, health): (Point, Rotation, f64)) {
        let is_full = self.places.len() > self.recall.places;
        self.places.extend([place]);
        self.views.extend([view]);
        self.healths.extend([health]);
        if is_full {
            self.places.remove(0);
            self.views.remove(0);
            self.healths.remove(0);
        }
    }

    /// Returns where its character looks at some part of its way back, where 1 is its begin and 0 its end (0x14103fb80).
    fn view(&self, now: Rotation, part: f64) -> Option<Rotation> {
        let key = self.views.len().checked_sub(1)? as f64 * part;
        let first = *self.views.get(key.ceil() as usize)?;
        let rest = key.fract();
        Some(between(first, now, if rest == 0.0 { 1.0 } else { rest }))
    }
}

impl Trails {
    /// Returns those of the abilities of a new character, which writes the timers for them down in a list.
    pub fn new(skills: &Skills, ledger: Ledger) -> Self {
        let mut trails = Self {
            all: Vec::new(),
            dues: Vec::new(),
            ledger,
        };
        trails.load(skills, 0);
        trails
    }

    /// Begins to remember, as the character gets its abilities (0x14103f8b0).
    pub fn start(&mut self, now: f64) {
        self.begin_after(0, now);
    }

    /// Begins to remember for more abilities, of which the first one has a number.
    pub fn add(&mut self, skills: &Skills, first: usize, now: f64) {
        let known = self.all.len();
        self.load(skills, first);
        self.begin_after(known, now);
    }

    /// Notes those of some abilities that take the character back. The first one of them has a number.
    fn load(&mut self, skills: &Skills, first: usize) {
        for index in 0..skills.count() {
            if let Deed::Recall(recall) = skills.deed(index) {
                self.all.extend([Trail::new(first + index, recall)]);
            }
        }
    }

    /// Begins to remember for all that it has after so many.
    fn begin_after(&mut self, known: usize, now: f64) {
        for place in known..self.all.len() {
            self.begin(self.all[place].skill, now);
        }
    }

    /// Forgets an ability that is not there any more.
    pub fn lose(&mut self, skill: usize) {
        self.all.retain(|trail| trail.skill != skill);
        for (timer, due) in self.dues.iter_mut().enumerate() {
            if due.take_if(|(own, _)| *own == skill).is_some() {
                self.ledger.set(timer, f64::INFINITY);
            }
        }
    }

    /// Returns what an ability remembers, if it takes the character back.
    fn of(&mut self, skill: usize) -> Option<&mut Trail> {
        self.all.iter_mut().find(|trail| trail.skill == skill)
    }

    /// Begins another timer that lets an ability remember where the character is, if it takes that back.
    fn begin(&mut self, skill: usize, now: f64) {
        let Some(beat) = self.of(skill).map(|trail| trail.recall.beat) else {
            return;
        };
        let due = now + beat;
        let timer = self.dues.iter().take_while(|due| due.is_some()).count();
        self.ledger.set(timer, due);
        match self.dues.get_mut(timer) {
            Some(free) => *free = Some((skill, due)),
            None => self.dues.extend([Some((skill, due))]),
        }
    }

    /// Lets its own abilities forget everything as the character gets a place, from where on they remember again also before it is there
    /// (0x141064600, which tells 0x1410532b0 by an event, and 0x14103fd50).
    pub fn forget(&mut self, own: Range<usize>) {
        let trails = self
            .all
            .iter_mut()
            .filter(|trail| own.contains(&trail.skill));
        trails.for_each(Trail::forget);
    }
}

/// Returns a view as angles in degrees around the axes up and to the right, and its tilt.
fn view_of(turn: Rotation) -> [f64; 3] {
    let [roll, pitch, yaw] = turn.degrees();
    [yaw, pitch, roll]
}

impl Arena<'_> {
    /// Returns where the controller of a character looks (0x142e7b140).
    fn turn_of(&self, index: usize) -> Rotation {
        let figure = &self.all[index].figure;
        let [yaw, pitch, roll] = match &figure.mind {
            Mind::Player(hands) => hands.view(),
            Mind::Pilot(_) => figure.rig.lead,
        };
        Rotation::from_degrees(roll, pitch, yaw)
    }

    /// Lets an ability of a character remember where it is, because one of the timers for that runs.
    pub(super) fn remember(&mut self, index: usize, timer: usize) {
        let turn = self.turn_of(index);
        let being = &mut self.all[index];
        let known = (being.figure.middle(), turn, being.health.left);
        let trails = &mut being.trails;
        let Some((skill, due)) = trails.dues[timer] else {
            return;
        };
        let Some(trail) = trails.all.iter_mut().find(|trail| trail.skill == skill) else {
            return;
        };
        let next = due + single(trail.recall.beat);
        trail.remember(known);
        trails.dues[timer] = Some((skill, next));
        trails.ledger.again(timer, next);
    }

    /// Begins the way back of a character, from where it is now (0x1410402a0). Objects of the map notice at once that nothing touches it any more,
    /// and at the end that something does again (0x142a08820).
    pub(super) fn begin_recall(&mut self, index: usize, skill: usize) {
        let being = &mut self.all[index];
        let middle = being.figure.middle();
        if let Some(trail) = being.trails.of(skill) {
            trail.places.extend([middle]);
            trail.path.clear();
            trail.path.extend(trail.places.iter().copied());
        }
        self.refresh(index);
        self.touch(index);
        self.clash(index);
    }

    /// Puts a character to where it is on its way back now. Its controller looks where it did then. The body of a player notices that later,
    /// and that of a bot never does (0x14103fb80 and 0x1433648e0).
    pub(super) fn go_back(&mut self, index: usize, skill: usize, part: f64) {
        let turn = self.turn_of(index);
        let being = &mut self.all[index];
        let Some(trail) = being.trails.of(skill) else {
            return;
        };
        if let Some(place) = along(&trail.path, part) {
            being.figure.put(place);
        }
        if let Some(view) = trail.view(turn, part).map(view_of) {
            being.figure.rig.lead = view;
            if let Mind::Player(hands) = &mut being.figure.mind {
                hands.turn(view);
            }
        }
        self.refresh(index);
        self.clash(index);
    }

    /// Ends the way back of a character, which has the health of that time again (0x14103f5a0).
    pub(super) fn end_recall(&mut self, index: usize, skill: usize) {
        let now = self.time;
        let being = &mut self.all[index];
        if let Some(trail) = being.trails.of(skill) {
            if let Some(health) = trail.oldest().filter(|health| *health > 0.0) {
                being.health.left = health;
            }
            trail.forget();
        }
        being.trails.begin(skill, now);
        being.figure.appear_again();
        self.refresh(index);
        self.touch(index);
        self.clash(index);
    }
}

#[cfg(test)]
mod tests;
