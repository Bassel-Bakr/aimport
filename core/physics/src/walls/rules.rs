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
    /// Which part of its highest speed it has while it crouches, or 1.
    pub pace: f64,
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

    /// Goes on with what the rule of the last pattern was about to do.
    fn resume(&mut self, _: Self)
    where
        Self: Sized,
    {
    }

    /// Returns what it is about to do, if that goes on when the bot dies.
    fn timers(&self) -> Option<Timers> {
        None
    }

    /// Lets that go on from one time to another while the bot is dead and stands still.
    fn idle(&self, _: &mut Timers, _: [f64; 2], _: &mut Dice) {}

    /// Goes on with it at the beginning of the next life.
    fn recall(&mut self, _: Timers) {}

    /// Hears how much the last keys of the bot lead it away from the walls that it touches, if it does, and since when.
    fn feel(&mut self, _leads_away: Option<f64>, _since: f64, _: &mut Dice) {}

    /// Hears that the bot turns around by its own time.
    fn turned(&mut self, now: f64);

    /// Tells whether the bot may turn to a side by its own time.
    fn allows(&self, side: Side) -> bool;

    /// Returns the side to which the bot turns, if it does, and when it did that since the last frame. The side stays
    /// the same if only its pause begins anew.
    fn turn(&mut self, view: &View<impl Borrow<Outline>>, dice: &mut Dice) -> Option<(Side, f64)>;
}

/// What the rule of a bot for walls is about to do. That goes on while the bot is dead.
#[derive(Debug, Clone, Copy)]
pub struct Timers {
    /// When it looks the next time whether the bot is slow. It does that in a beat that begins by chance.
    pub(super) look: f64,
    /// When the time is over in which it does not look, if that goes on. A bot that has just appeared looks all the same.
    pub(super) ready: f64,
    /// When the bot turns around because it was slow, if it is about to do that.
    pub(super) slowed: f64,
    /// When it turns around because of a wall that it touched, if it is about to do that.
    pub(super) touched: f64,
}

impl Timers {
    /// Returns those of a bot that never moved.
    fn new() -> Self {
        Self {
            look: f64::NEG_INFINITY,
            ready: f64::INFINITY,
            slowed: f64::INFINITY,
            touched: f64::INFINITY,
        }
    }

    /// Returns them for a clock that begins later.
    pub fn since(self, start: f64) -> Self {
        Self {
            look: self.look - start,
            ready: self.ready - start,
            slowed: self.slowed - start,
            touched: self.touched - start,
        }
    }

    /// Returns the first beat after a time. One at that time is too early, because the frames of the game make every time a
    /// bit longer.
    fn beat_after(&self, time: f64) -> f64 {
        let look = PHYSICS.walls.look;
        let beats = (time + PHYSICS.heights.soon - self.look) / look;
        self.look + (beats.floor() + 1.0) * look
    }

    /// Begins the beat by chance if it has not begun yet, and leaves out what came before a time.
    fn begin(&mut self, now: f64, dice: &mut Dice) {
        if self.look == f64::NEG_INFINITY {
            self.look = now + PHYSICS.walls.look * dice.roll();
            self.skip();
        } else if self.look < now {
            self.look = self.beat_after(now);
        }
    }

    /// Does not look for a while from a time on.
    fn wait(&mut self, from: f64) {
        self.ready = from + PHYSICS.walls.grace;
        self.skip();
    }

    /// Leaves out the beats in which it does not look, once the beat has begun.
    fn skip(&mut self) {
        let is_early = self.look <= self.ready + PHYSICS.heights.soon;
        if is_early && self.ready < f64::INFINITY && self.look > f64::NEG_INFINITY {
            self.look = self.beat_after(self.ready);
        }
    }

    /// Tells whether the time in which it does not look is over before another time. One at the same time comes first.
    fn is_ready_before(&self, time: f64) -> bool {
        self.ready + PHYSICS.heights.soon < time
    }

    /// Ends the time in which it does not look. If that began in the last life, the bot also forgets that it was slow since.
    fn recover(&mut self, now: f64) {
        if now < self.ready {
            return;
        }
        if self.slowed < f64::INFINITY && self.is_ready_before(self.slowed) {
            self.slowed = f64::INFINITY;
            self.look = self.beat_after(self.ready);
        }
        self.ready = f64::INFINITY;
    }

    /// Lets the bot appear. It forgets that it was slow, and looks from the next beat on.
    fn appear(&mut self) {
        self.slowed = f64::INFINITY;
        for time in [&mut self.touched, &mut self.ready] {
            if *time <= 0.0 {
                *time = f64::INFINITY;
            }
        }
        if self.look > f64::NEG_INFINITY {
            self.look = self.beat_after(0.0);
        }
    }
}

/// The rule of a bot that turns around some time after it was slow, or after it touched a wall to which
/// its keys lead.
#[derive(Debug)]
pub struct Turning {
    /// When it does that, if it does.
    walls: Option<WallTurn>,
    /// Its highest speed.
    speed: f64,
    /// What it is about to do.
    timers: Timers,
    /// When it last turned around, or ended a pause.
    settled: f64,
    /// When the last pause was over that it knows of.
    rested: f64,
    /// Since when the bot touches the wall for which it is about to turn around.
    felt: f64,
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
            timers: Timers::new(),
            settled: f64::NEG_INFINITY,
            rested: 0.0,
            felt: f64::NEG_INFINITY,
        })
    }

    /// Looks whether the bot is slow if it is time for that, and decides when it turns around for that. It does not look before
    /// the first frame of a life, in which no bot has moved yet.
    fn watch(&mut self, share: f64, view: &View<impl Borrow<Outline>>, dice: &mut Dice) {
        let last = view.now - PHYSICS.clock.frame;
        let begins = if last < 0.0 { view.now } else { last };
        self.timers.begin(begins, dice);
        let looked = self.timers.look;
        if view.now < looked || self.timers.slowed < f64::INFINITY {
            return;
        }
        self.timers.look = self.timers.beat_after(view.now);
        let limit = share * self.speed * view.pace * view.body.share;
        let is_whole = share >= 1.0 && view.speed <= limit * (1.0 + PHYSICS.walls.rounding);
        if view.speed < limit * (1.0 - PHYSICS.walls.rounding)
            || (is_whole && dice.roll() < PHYSICS.walls.rounded)
        {
            self.timers.slowed = looked + self.delay(dice);
        }
    }

    /// Returns how long it takes the bot to turn around.
    fn delay(&self, dice: &mut Dice) -> f64 {
        let delay = self.walls.map_or(Range::default(), |walls| walls.delay);
        draw(delay, dice).max(PHYSICS.walls.soonest)
    }

    /// Hears that the pause of a bot is over, if nothing made it begin anew before. The bot is not about to turn around
    /// then, and does not look for a while.
    fn rest(&mut self, view: &View<impl Borrow<Outline>>) {
        let is_over = view.rests != self.rested && view.now >= view.rests;
        if is_over && self.timers.slowed.min(self.timers.touched) >= view.rests {
            self.timers.slowed = f64::INFINITY;
            if self.felt < view.rests {
                self.timers.touched = f64::INFINITY;
            }
            (self.rested, self.settled) = (view.rests, view.rests);
            self.timers.wait(view.rests);
        }
    }

    /// Returns when the bot turns around, if it does that now.
    fn pending(&mut self, now: f64) -> Option<f64> {
        let Timers {
            slowed, touched, ..
        } = self.timers;
        let since = slowed.min(touched);
        if now < since {
            return None;
        }
        let since = since.max(now - PHYSICS.clock.frame);
        if touched <= slowed {
            self.timers.touched = f64::INFINITY;
        } else {
            self.timers.slowed = f64::INFINITY;
            self.timers.wait(since);
        }
        self.settled = since;
        Some(since)
    }
}

impl Rule for Turning {
    const IS_PUSHED: bool = true;

    const DURING_PAUSES: bool = true;

    fn reach(&self) -> f64 {
        0.0
    }

    fn resume(&mut self, last: Self) {
        *self = Self {
            walls: self.walls,
            speed: self.speed,
            ..last
        };
    }

    fn timers(&self) -> Option<Timers> {
        Some(self.timers)
    }

    fn idle(&self, timers: &mut Timers, [from, until]: [f64; 2], dice: &mut Dice) {
        let share = self.walls.and_then(|walls| walls.speed);
        let looks = share.is_some_and(|share| share > 0.0);
        if looks {
            timers.begin(from, dice);
        }
        loop {
            let is_slow = timers.slowed < f64::INFINITY;
            let next = match is_slow {
                true => timers.slowed,
                false if looks => timers.look,
                false => f64::INFINITY,
            };
            if timers.is_ready_before(next.min(until)) {
                timers.recover(until);
            } else if next > until {
                return;
            } else if is_slow {
                timers.slowed = f64::INFINITY;
                timers.wait(next);
            } else {
                timers.slowed = timers.look + self.delay(dice);
            }
        }
    }

    fn recall(&mut self, mut timers: Timers) {
        timers.appear();
        self.timers = timers;
    }

    fn feel(&mut self, leads_away: Option<f64>, since: f64, dice: &mut Dice) {
        let turns = self.walls.is_some_and(|walls| walls.speed.is_none());
        let leads_there = leads_away.is_some_and(|away| away < 0.0);
        if turns && leads_there && self.timers.touched == f64::INFINITY {
            self.felt = since.max(self.settled);
            self.timers.touched = self.felt + self.delay(dice);
        }
    }

    fn turned(&mut self, _: f64) {}

    fn allows(&self, _: Side) -> bool {
        true
    }

    fn turn(&mut self, view: &View<impl Borrow<Outline>>, dice: &mut Dice) -> Option<(Side, f64)> {
        if self.timers.is_ready_before(self.timers.look) {
            self.timers.recover(view.now);
        }
        if let Some(share) = self.walls.and_then(|walls| walls.speed) {
            self.watch(share, view, dice);
        }
        self.timers.recover(view.now);
        self.rest(view);
        let is_early = self.timers.slowed.min(self.timers.touched) < view.rests;
        let since = self.pending(view.now)?;
        let side = if is_early {
            view.side
        } else {
            view.side.opposite()
        };
        Some((side, since))
    }
}

/// Returns how much the keys of a body for the sides and for ahead and back lead it away from the wall that
/// it touches, if it does. In a corner, that is the one to which they lead it most. In a pause to the side, the way before
/// that one still counts.
pub fn leads_away(
    body: &Body,
    [sides, ends]: [&Own; 2],
    [front, right]: [[f64; 2]; 2],
    now: f64,
) -> Option<f64> {
    let ahead = match ends.is_back {
        _ if ends.swing.is_none() => 0.0,
        false => 1.0,
        true => -1.0,
    };
    let side = match Side::of(sides) {
        next if now < sides.rests => next.opposite(),
        side => side,
    };
    let walls = body.touches.iter().flatten();
    walls
        .map(|normal| side.sign() * dot(right, *normal) + ahead * dot(front, *normal))
        .reduce(f64::min)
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
