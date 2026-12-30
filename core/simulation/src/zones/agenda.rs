//! In which order the timers and the delays of a bot of Aimbeast end (docs/app.md).
//!
//! All timers of the game are in one heap (0x143071620 and 0x143078ec0), which is in `core/simulation/src/stage/alarms.rs`. The delays of a bot are in a list whose free places are filled first, the last one that became free before
//! the others, and those that end in the same frame end in the order of their places (0x142d60a50). The next life of a bot goes on with the same list. Only once nothing waits in it as the
//! world ends its delays, before the timers of a frame, the engine throws it away (0x142d57a77 to 0x142d57a86).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::acts::MOST;
use std::array::from_fn;

/// A timer of a bot, by what it is for. The numbers are those that each part gives them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Timer {
    /// That of one of its events.
    Act(usize),
    /// That after which its jetpack tries to start.
    Start,
    /// That after which its jetpack tries to stop.
    Stop,
    /// That of the place to which it walks.
    Goal,
    /// One of its directions to the sides, ahead and back.
    Leg(usize),
    /// One after which it tries to stop, to crouch or to jump several times.
    Try(usize),
    /// That after which it tries to jump.
    Hop,
    /// That of its direction up and down.
    Wing,
    /// One after which it tries to blink or to leap.
    Burst(usize),
    /// That after which it takes another movement profile.
    Profile,
}

/// How many timers a bot has.
pub(crate) const TIMERS: usize = MOST + 16;

/// All timers, in the order in which a new bot sets them (`InitializeBot` 72674, `InitLMP` 73548 and `InitTDS` 73685 in `AB_M_BOT`). A new movement profile sets
/// its own in the same order.
pub(crate) const TIMED: [Timer; TIMERS] = [
    Timer::Act(0),
    Timer::Act(1),
    Timer::Act(2),
    Timer::Act(3),
    Timer::Act(4),
    Timer::Start,
    Timer::Stop,
    Timer::Goal,
    Timer::Leg(1),
    Timer::Leg(0),
    Timer::Leg(3),
    Timer::Leg(2),
    Timer::Try(0),
    Timer::Try(1),
    Timer::Hop,
    Timer::Try(2),
    Timer::Try(3),
    Timer::Wing,
    Timer::Burst(0),
    Timer::Burst(1),
    Timer::Profile,
];

impl Timer {
    /// Tells whether it runs again and again without being set anew.
    pub(super) fn repeats(self) -> bool {
        matches!(self, Self::Try(0..=2))
    }
}

/// A delay of a bot, by what it is for. The numbers are those that each part gives them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Delay {
    /// One of its flight.
    Wing(usize),
    /// One of its blinks and leaps.
    Burst(usize),
    /// That of one of the lists of its recorded movement.
    Take(usize),
    /// One of its walk.
    Leg(usize),
    /// One of its stops, its crouches and its jumps.
    Try(usize),
    /// That between a jump and the start of its jetpack.
    Jet,
    /// One after which it moves with its own speed again, because of an event or of a hit.
    Act(usize),
    /// That of an event that comes as it appears.
    Spawn(usize),
    /// That in which an event does not come again after something that the bot has touched.
    Touch(usize),
    /// That between a jump by its timer or a landing and the begin of the time until the next jump.
    Hop(usize),
    /// One that others know: those of its weapon and of its health, in the order of [`Other`].
    Other(usize),
}

/// A delay of a bot that is not a part of how it moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Other {
    /// That between two shots of a burst (`Burst Interval` 341).
    Pause,
    /// That until its weapon is full again (4052).
    Refill,
    /// That until the player is as fast again as before a hit (`Slow Enemy on Hit Duration` 96705).
    Slow,
    /// That of its life (`LifeTime` 62699).
    Life,
    /// That in which the last hit keeps the steps of its health away (48044).
    Hurt,
}

/// How many of these there are.
pub(crate) const OTHERS: usize = 5;

/// How many of these its weapon has, which come first.
pub(crate) const ARMED: usize = 3;

/// What the parts of a bot say about their delays.
pub(crate) struct Told {
    /// Those of its walk.
    pub legs: [bool; 12],
    /// Those of its flight.
    pub wings: [bool; 3],
    /// Those of its blinks and leaps.
    pub bursts: [bool; 3],
    /// Those of its stops, crouches and jumps.
    pub tries: [bool; 3],
    /// Those of its recorded movement.
    pub take: [bool; 9],
    /// That of its jetpack.
    pub jet: bool,
    /// Those of its events: those after which it moves again, those of its spawn, and those after a touch.
    pub acts: ([bool; MOST + 1], [bool; MOST], [bool; MOST]),
    /// Those around its jumps by a timer.
    pub hops: [bool; 2],
    /// Those of others.
    pub others: [bool; OTHERS],
}

impl Told {
    /// Returns to each part what is said about its delays, which are in the order of [`DELAYED`].
    pub fn apart(flags: [bool; DELAYS]) -> Self {
        let has = |delay: Delay| {
            DELAYED
                .iter()
                .zip(flags)
                .any(|(other, flag)| flag && *other == delay)
        };
        Self {
            legs: from_fn(|number| has(Delay::Leg(number))),
            wings: from_fn(|number| has(Delay::Wing(number))),
            bursts: from_fn(|number| has(Delay::Burst(number))),
            tries: from_fn(|number| has(Delay::Try(number))),
            take: from_fn(|number| has(Delay::Take(number))),
            jet: has(Delay::Jet),
            acts: (
                from_fn(|number| has(Delay::Act(number))),
                from_fn(|number| has(Delay::Spawn(number))),
                from_fn(|number| has(Delay::Touch(number))),
            ),
            hops: from_fn(|number| has(Delay::Hop(number))),
            others: from_fn(|number| has(Delay::Other(number))),
        }
    }

    /// Returns what all parts say in the order of [`DELAYED`], which takes each of them from where [`Told::apart`] puts it. That happens several times in each frame.
    #[inline]
    pub fn all(&self) -> [bool; DELAYS] {
        let [l0, l1, l2, l3, l4, l5, l6, l7, l8, l9, l10, l11] = self.legs;
        let [w0, w1, w2] = self.wings;
        let [b0, b1, b2] = self.bursts;
        let [y0, y1, y2] = self.tries;
        let [k0, k1, k2, k3, k4, k5, k6, k7, k8] = self.take;
        let ([a0, a1, a2, a3, a4, a5], [s0, s1, s2, s3, s4], [t0, t1, t2, t3, t4]) = self.acts;
        let [h0, h1] = self.hops;
        let [pause, refill, slow, life, hurt] = self.others;
        [
            pause, refill, s0, s1, s2, s3, s4, w0, life, b0, b1, k0, k1, k2, k3, k4, k5, k6, k7,
            k8, h1, w1, w2, l0, l1, l2, l3, l4, l5, l6, l7, l8, l9, l10, l11, self.jet, b2, y0, y1,
            y2, h0, a0, a1, a2, a3, a4, a5, t0, t1, t2, t3, t4, hurt, slow,
        ]
    }
}

/// How many delays a bot has.
pub(crate) const DELAYS: usize = 34 + 3 * MOST + OTHERS;

/// All delays, in the order in which a new bot begins them (`InitializeBot` 72750 to 73101), and then in that in which it looks around and does what the timers want.
pub(super) const DELAYED: [Delay; DELAYS] = [
    Delay::Other(Other::Pause as usize),
    Delay::Other(Other::Refill as usize),
    Delay::Spawn(0),
    Delay::Spawn(1),
    Delay::Spawn(2),
    Delay::Spawn(3),
    Delay::Spawn(4),
    Delay::Wing(0),
    Delay::Other(Other::Life as usize),
    Delay::Burst(0),
    Delay::Burst(1),
    Delay::Take(0),
    Delay::Take(1),
    Delay::Take(2),
    Delay::Take(3),
    Delay::Take(4),
    Delay::Take(5),
    Delay::Take(6),
    Delay::Take(7),
    Delay::Take(8),
    Delay::Hop(1),
    Delay::Wing(1),
    Delay::Wing(2),
    Delay::Leg(0),
    Delay::Leg(1),
    Delay::Leg(2),
    Delay::Leg(3),
    Delay::Leg(4),
    Delay::Leg(5),
    Delay::Leg(6),
    Delay::Leg(7),
    Delay::Leg(8),
    Delay::Leg(9),
    Delay::Leg(10),
    Delay::Leg(11),
    Delay::Jet,
    Delay::Burst(2),
    Delay::Try(0),
    Delay::Try(1),
    Delay::Try(2),
    Delay::Hop(0),
    Delay::Act(0),
    Delay::Act(1),
    Delay::Act(2),
    Delay::Act(3),
    Delay::Act(4),
    Delay::Act(5),
    Delay::Touch(0),
    Delay::Touch(1),
    Delay::Touch(2),
    Delay::Touch(3),
    Delay::Touch(4),
    Delay::Other(Other::Hurt as usize),
    Delay::Other(Other::Slow as usize),
];

/// The delays of a bot in their list.
#[derive(Debug, Clone)]
pub(crate) struct Queue {
    /// The number of the delay at each place.
    places: [Option<usize>; DELAYS],
    /// The place of each delay.
    seats: [Option<usize>; DELAYS],
    /// Which delays have a place.
    waits: [bool; DELAYS],
    /// The free places before the last one that was ever used, in the order in which they became free.
    holes: [usize; DELAYS],
    /// How many of these there are.
    free: usize,
    /// How many places were ever used.
    used: usize,
}

impl Default for Queue {
    fn default() -> Self {
        Self {
            places: [None; DELAYS],
            seats: [None; DELAYS],
            waits: [false; DELAYS],
            holes: [0; DELAYS],
            free: 0,
            used: 0,
        }
    }
}

impl Queue {
    /// Learns which of all delays wait. Those that have begun get a place, and then those that somebody has stopped lose theirs, because the engine only takes these out with its
    /// next step (0x142d573f0).
    pub fn note(&mut self, waits: [bool; DELAYS]) {
        if waits == self.waits {
            return;
        }
        for number in 0..DELAYS {
            if waits[number] && self.seats[number].is_none() {
                self.enter(number);
            }
        }
        for (number, waits) in waits.into_iter().enumerate() {
            if let Some(place) = self.seats[number].filter(|_| !waits) {
                self.leave(place);
            }
        }
    }

    /// Tells whether nothing waits in the list, although something has.
    pub fn is_left(&self) -> bool {
        self.used > 0 && self.free == self.used
    }

    /// Gives a delay the place that became free last, or a new one.
    fn enter(&mut self, number: usize) {
        let place = if self.free > 0 {
            self.free -= 1;
            self.holes[self.free]
        } else {
            self.used += 1;
            self.used - 1
        };
        (self.places[place], self.seats[number]) = (Some(number), Some(place));
        self.waits[number] = true;
    }

    /// Frees a place.
    fn leave(&mut self, place: usize) {
        if let Some(number) = self.places[place].take() {
            self.seats[number] = None;
            self.waits[number] = false;
        }
        self.holes[self.free] = place;
        self.free += 1;
    }

    /// Takes all delays out of the list that are over, and returns them in the order of their places. They all leave it before the first one does
    /// anything (0x142d60c70 to 0x142d60e39).
    pub fn end(&mut self, over: [bool; DELAYS]) -> [Option<Delay>; DELAYS] {
        let mut ended = [None; DELAYS];
        for place in 0..self.used {
            if let Some(number) = self.places[place].filter(|number| over[*number]) {
                ended[place] = Some(DELAYED[number]);
                self.leave(place);
            }
        }
        ended
    }
}

#[cfg(test)]
mod tests;
