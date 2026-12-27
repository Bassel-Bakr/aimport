//! Bots that move from one end of their distance to the other.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::{Rule, Way, draw, first_way, time_of};
use crate::PHYSICS;
use crate::heights::dice::Dice;
use crate::walking::Own;
use contracts::scenario::profiles::{Half, Pattern, Range, Rests, Swing};

/// How a bot notices that it is beyond one end of its distance.
#[derive(Debug, Clone, Copy)]
struct Notice {
    /// When it looks at that end again.
    looks: f64,
    /// When it chooses its way because it was beyond that end.
    chooses: f64,
}

impl Notice {
    /// Notices nothing yet.
    const NONE: Self = Self {
        looks: f64::NEG_INFINITY,
        chooses: f64::INFINITY,
    };

    /// Tells whether the bot chooses its way now. If it is beyond the end, it does so after a delay.
    fn chooses(&mut self, now: f64, is_beyond: bool, delay: f64) -> bool {
        if is_beyond && is_over(now, self.looks) {
            (self.looks, self.chooses) = (f64::INFINITY, now + delay);
        }
        let chooses = is_over(now, self.chooses);
        if chooses {
            (self.looks, self.chooses) =
                (now + PHYSICS.distances_crossing.after_turn, f64::INFINITY);
        }
        chooses
    }
}

/// Tells whether a time has come.
fn is_over(now: f64, time: f64) -> bool {
    now + PHYSICS.distances_crossing.early >= time
}

/// How a bot keeps its distance if it moves from one end of it to the other.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sweep {
    /// The ends of the distance.
    pub ends: Range,
    /// The chance of a pause before it turns around between ahead and back.
    pub chance: f64,
    /// The time of such a pause.
    pub pause: Range,
    /// How it rests on its way, if it does.
    pub rests: Option<Rests>,
    /// Seconds from the moment in which it is beyond an end until it turns around.
    pub delay: f64,
}

impl Sweep {
    /// Returns how a bot with a pattern keeps its distance, and its own movement ahead and back, if it moves from one
    /// end of it to the other.
    pub fn of(pattern: &Pattern) -> Option<(Self, Swing)> {
        let (ends, passage) = pattern.distance.zip(pattern.crossing)?;
        pattern.forward?;
        let sweep = Self {
            ends,
            chance: passage.chance,
            pause: passage.pause,
            rests: passage.rests,
            delay: passage.delay,
        };
        Some((sweep, passage.own))
    }
}

/// The rule of a bot that sweeps. Outside of its distance, it turns around to it. It remembers which end
/// it left last, and only turns around at the other one from then on.
#[derive(Debug)]
pub struct Crossing {
    /// How it keeps its distance.
    sweep: Sweep,
    /// Its own movement ahead and back.
    swing: Swing,
    /// Where it has to move since it last was outside, if it ever was.
    pub returns: Option<Way>,
    /// Where it moves now.
    pub way: Way,
    /// Where it moves after its pause.
    next: Way,
    /// Whether it rests, until it chooses again.
    is_resting: bool,
    /// When the time for its way or its pause is over.
    pub until: f64,
    /// Whether it was outside of its distance at the last look.
    is_outside: bool,
    /// How it notices that it is too close and too far away.
    notices: [Notice; 2],
    /// The chance for everything.
    dice: Dice,
}

impl Crossing {
    /// Begins a run. A bot that never turns around by itself rests until it is outside of its distance.
    pub fn new(sweep: Sweep, swing: Swing, mut dice: Dice) -> Self {
        let way = first_way(&mut dice);
        let time = draw(time_of(&swing, way), &mut dice);
        let is_resting = sweep.rests.is_some_and(|rests| !rests.turns);
        Self {
            sweep,
            swing,
            returns: None,
            way: if is_resting { Way::Level } else { way },
            next: way,
            is_resting,
            until: if is_resting { f64::INFINITY } else { time },
            is_outside: false,
            notices: [Notice::NONE; 2],
            dice,
        }
    }

    /// Takes a way, and draws the time for it.
    pub fn go(&mut self, now: f64, way: Way) {
        self.way = way;
        self.is_resting = false;
        self.until = now + draw(time_of(&self.swing, way), &mut self.dice);
    }

    /// Rests for as long as a way takes.
    fn rest(&mut self, now: f64, like: Way) {
        (self.way, self.is_resting) = (Way::Level, true);
        self.until = now + draw(time_of(&self.swing, like), &mut self.dice);
    }

    /// Chooses to go this way, or to rest first.
    fn choose(&mut self, now: f64, way: Way) {
        let Some(rests) = self.sweep.rests.filter(|_| self.returns.is_some()) else {
            return self.turn(now, way);
        };
        let [ahead, back] = rests.again;
        let again = if way == Way::Ahead { ahead } else { back };
        if self.is_resting {
            if !self.is_outside && self.dice.roll() < again {
                self.rest(now, way);
            } else {
                self.go(now, way);
            }
        } else if self.way == way || !rests.turns {
            let like = first_way(&mut self.dice);
            self.rest(now, like);
        } else {
            self.turn(now, way);
        }
    }

    /// Looks at the distance, and remembers where the bot has to move if it is outside of it. Returns that then.
    fn look(&mut self, away: f64) -> Option<Way> {
        let Range { min, max } = self.sweep.ends;
        let is_outside = away < min || away > max;
        let way = is_outside.then_some(if away > max { Way::Ahead } else { Way::Back });
        self.returns = way.or(self.returns);
        way
    }

    /// Returns how many times the bot chooses its way because of its distance: some time after it was outside, and as soon as
    /// it is back. Both can happen at the same moment.
    fn choices(&mut self, now: f64, away: f64) -> usize {
        let way = self.look(away);
        let is_back = self.is_outside && way.is_none();
        self.is_outside = way.is_some();
        let [near, far] = &mut self.notices;
        let near = near.chooses(now, way == Some(Way::Back), self.sweep.delay);
        let far = far.chooses(now, way == Some(Way::Ahead), self.sweep.delay);
        [is_back, near, far].into_iter().filter(|it| *it).count()
    }

    /// Leads a bot that repeats a recording. Once it was outside of its distance, it moves from one end to the other without a
    /// pause, wherever its recording leads.
    pub fn lead(&mut self, now: f64, away: f64, own: &mut Own) {
        self.look(away);
        let half = match self.returns {
            None | Some(Way::Level) => return,
            Some(Way::Ahead) => Half::There,
            Some(Way::Back) => Half::Back,
        };
        own.hold(Some(half), now);
    }

    /// Takes a way, maybe after a pause if it is another one. During a pause, it does nothing.
    fn turn(&mut self, now: f64, way: Way) {
        if self.way == Way::Level {
            return;
        }
        if way != self.way && self.dice.roll() < self.sweep.chance {
            self.way = Way::Level;
            self.next = way;
            self.until = now + draw(self.sweep.pause, &mut self.dice);
        } else {
            self.go(now, way);
        }
    }
}

impl Rule for Crossing {
    fn way(&mut self, _: usize, now: f64, away: f64) -> Way {
        for _ in 0..self.choices(now, away) {
            if let Some(way) = self.returns {
                self.choose(now, way);
            }
        }
        if is_over(now, self.until) {
            if self.way == Way::Level && !self.is_resting {
                self.go(now, self.next);
            } else {
                self.choose(now, self.returns.unwrap_or(self.way.opposite()));
            }
        }
        self.way
    }
}
