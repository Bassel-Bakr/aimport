//! Decides when bots turn around in their room, frame by frame.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use crate::PHYSICS;
use std::borrow::Borrow;

use super::Walker;
use crate::distances::draw;
use crate::heights::dice::Dice;
use crate::obstacles::Outline;
use crate::walking::{Body, Own, dot, moved, way_to};
use contracts::scenario::profiles::{Range, WallTurn};

/// A side of the bot, or an end of its way ahead and back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// Its left, or ahead.
    Left,
    /// Its right, or back.
    Right,
}

impl Side {
    /// Both sides.
    pub const ALL: [Self; 2] = [Self::Left, Self::Right];

    /// Returns the other side.
    pub fn opposite(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }

    /// Returns the side to which a bot moves by its keys, or will after a pause.
    pub fn of(own: &Own) -> Self {
        if own.is_back { Self::Right } else { Self::Left }
    }

    /// Returns how far a way to this side leads to the right, or back.
    pub(super) fn sign(self) -> f64 {
        match self {
            Self::Left => -1.0,
            Self::Right => 1.0,
        }
    }
}

/// What a bot is about to do in a frame.
#[derive(Debug)]
pub struct View<'a, O> {
    /// The time.
    pub now: f64,
    /// When its pause is over, or was.
    pub rests: f64,
    /// Where it moves by its keys, or will after a pause.
    pub side: Side,
    /// Its whole speed, with that up or down.
    pub speed: f64,
    /// How much its keys lead it away from the wall that it touches, if it does.
    pub leads_away: Option<f64>,
    /// Its body.
    pub body: &'a Body,
    /// Where its right is, or its back.
    pub right: [f64; 2],
    /// Its radius.
    pub radius: f64,
    /// What is near.
    pub near: &'a [O],
}

impl<O: Borrow<Outline>> View<'_, O> {
    /// Returns how far its surface is from something solid on one side, if that is less than some
    /// distance.
    pub fn gap(&self, side: Side, most: f64) -> Option<f64> {
        if self.body.free >= most {
            return None;
        }
        let way = self.right.map(|part| part * side.sign());
        let edge = moved(self.body.place, way, self.radius);
        let gaps = self
            .near
            .iter()
            .map(|outline| way_to(outline.borrow(), edge, way));
        let gap = gaps.fold(f64::INFINITY, f64::min);
        (gap < most).then_some(gap)
    }
}

/// Decides when a bot turns around between left and right besides its own times, or between ahead and back.
pub trait Rule {
    /// Whether other bots push it to the side. They push it up and down with every rule.
    const IS_PUSHED: bool;

    /// Whether it also counts during a pause, which begins anew then.
    const DURING_PAUSES: bool;

    /// Returns how far from its surface the bot looks for walls.
    fn reach(&self) -> f64;

    /// Hears that the bot turns around by its own time.
    fn turned(&mut self, now: f64);

    /// Tells whether the bot may turn to a side by its own time.
    fn allows(&self, side: Side) -> bool;

    /// Returns the side to which the bot turns, if it does, and when it did that since the last frame. The side stays
    /// the same if only its pause begins anew.
    fn turn(&mut self, view: &View<impl Borrow<Outline>>, dice: &mut Dice) -> Option<(Side, f64)>;
}

/// The rule of a bot that turns around some time after it was slow, or after it touched a wall to which
/// its keys lead.
#[derive(Debug)]
pub struct Turning {
    /// When it does that, if it does.
    walls: Option<WallTurn>,
    /// Its highest speed.
    speed: f64,
    /// From when on it cares about being slow, which comes by chance after its start.
    grace: f64,
    /// When it turns around, if it is about to do that.
    pending: f64,
    /// When the last pause was over that it knows of.
    rested: f64,
}

impl Turning {
    /// Returns the rules of a bot.
    pub(super) fn both(walker: &Walker) -> [Self; 2] {
        Self::pair(walker.walls, walker.movement.speed)
    }

    /// Returns the rules of a bot with a highest speed. It only turns around by its own times ahead and
    /// back.
    pub fn pair(walls: Option<WallTurn>, speed: f64) -> [Self; 2] {
        [walls, None].map(|walls| Self {
            walls,
            speed,
            grace: f64::NEG_INFINITY,
            pending: f64::INFINITY,
            rested: 0.0,
        })
    }

    /// Tells whether something makes the bot turn around.
    fn is_stopped<O>(&self, view: &View<O>, dice: &mut Dice) -> bool {
        let Some(walls) = self.walls else {
            return false;
        };
        let Some(share) = walls.speed else {
            return view.leads_away.is_some_and(|away| away < 0.0);
        };
        let limit = share * self.speed;
        let is_whole = share >= 1.0 && view.speed <= limit * (1.0 + PHYSICS.walls.rounding);
        view.now >= self.grace
            && (view.speed < limit * (1.0 - PHYSICS.walls.rounding)
                || (is_whole && dice.roll() < PHYSICS.walls.rounded))
    }

    /// Tells whether being slow makes it turn around, and not only a wall.
    fn looks(&self) -> bool {
        self.walls.is_some_and(|walls| walls.speed.is_some())
    }

    /// Forgets that it is about to turn around, and does not care about being slow for a while from a time on. The first
    /// look after that comes by chance.
    fn settle(&mut self, from: f64, dice: &mut Dice) {
        self.pending = f64::INFINITY;
        if self.looks() {
            self.grace = from + PHYSICS.walls.grace + PHYSICS.walls.look * dice.roll();
        }
    }

    /// Hears that the pause of a bot is over, if nothing made it begin anew before.
    fn rest(&mut self, view: &View<impl Borrow<Outline>>, dice: &mut Dice) {
        let is_over = view.rests != self.rested && view.now >= view.rests;
        if is_over && self.pending >= view.rests {
            self.rested = view.rests;
            self.settle(view.rests, dice);
        }
    }
}

impl Rule for Turning {
    const IS_PUSHED: bool = true;

    const DURING_PAUSES: bool = true;

    fn reach(&self) -> f64 {
        0.0
    }

    fn turned(&mut self, _: f64) {}

    fn allows(&self, _: Side) -> bool {
        true
    }

    fn turn(&mut self, view: &View<impl Borrow<Outline>>, dice: &mut Dice) -> Option<(Side, f64)> {
        if self.looks() && self.grace == f64::NEG_INFINITY {
            self.grace = view.now + PHYSICS.walls.look * dice.roll();
        }
        if self.pending == f64::INFINITY && self.is_stopped(view, dice) {
            let delay = self.walls.map_or(Range::default(), |walls| walls.delay);
            let looked = self.grace.max(view.now - PHYSICS.clock.frame);
            let noticed = if self.looks() { looked } else { view.now };
            self.pending = noticed + draw(delay, dice).max(PHYSICS.walls.soonest);
        }
        self.rest(view, dice);
        if view.now < self.pending {
            return None;
        }
        let side = if self.pending < view.rests {
            view.side
        } else {
            view.side.opposite()
        };
        let since = self.pending.max(view.now - PHYSICS.clock.frame);
        self.settle(since, dice);
        Some((side, since))
    }
}

/// Returns how much the keys of a body for the sides and for ahead and back lead it away from the wall that
/// it touches, if it does. In a pause to the side, the way before that one still counts.
pub fn leads_away(
    body: &Body,
    [sides, ends]: [&Own; 2],
    [front, right]: [[f64; 2]; 2],
    now: f64,
) -> Option<f64> {
    let normal = body.touches?;
    let ahead = match ends.is_back {
        _ if ends.swing.is_none() => 0.0,
        false => 1.0,
        true => -1.0,
    };
    let side = match Side::of(sides) {
        next if now < sides.rests => next.opposite(),
        side => side,
    };
    Some(side.sign() * dot(right, normal) + ahead * dot(front, normal))
}

/// Lets a bot take its next direction if its own time is over, as far as its rule allows that. The next time begins at
/// once and not only at the frame, so that a bot does not turn around less often than it should.
pub fn end_time<R: Rule>(own: &mut Own, rule: &mut R, now: f64, dice: &mut Dice) {
    if now < own.until {
        return;
    }
    let turns = rule.allows(Side::of(own).opposite());
    let since = own.until.max(now - PHYSICS.clock.frame);
    if turns {
        own.next(since, dice);
    } else {
        own.go(since, own.is_back, false, dice);
    }
    rule.turned(now);
}

/// Turns a bot around if its rule wants that for what it sees.
pub fn obey<R: Rule>(
    own: &mut Own,
    rule: &mut R,
    view: &View<impl Borrow<Outline>>,
    dice: &mut Dice,
) {
    let turn = rule.turn(view, dice);
    if let Some((side, since)) = turn.filter(|_| R::DURING_PAUSES || view.now >= own.rests) {
        let is_back = side == Side::Right;
        if R::DURING_PAUSES {
            own.stop(since, is_back, dice);
        } else {
            own.go(since, is_back, is_back != own.is_back, dice);
        }
    }
}
