//! The timer after which a bot tries to jump by itself (docs/app.md).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use contracts::scenario::profiles::Range;
use logic::beats::{Delay, Since, ending};
use physics::PHYSICS;
use physics::heights::dice::Dice;

/// How a bot tries to jump with one of its patterns.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hops {
    /// Time until a try.
    pub pause: Range,
    /// Time until a try after a jump, until the bot lands.
    pub air_pause: Range,
    /// Chance of each try.
    pub chance: f64,
    /// Speed up of each jump.
    pub speed: f64,
    /// How many jumps the bot has until it lands.
    pub most: u32,
    /// Room above its body that it needs.
    pub room: f64,
    /// Whether landing begins the time until the next try anew.
    pub restarts: bool,
}

/// The jump key of a character of the engine that moves as a capsule, and its jumps (`ACharacter`, 0x142b33b90, 0x142b33da0 and 0x142b46040 in Aimbeast).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Spring {
    /// The speed up of a jump that something has wanted since the last movement. Two of them are one.
    wanted: Option<f64>,
    /// How often it has jumped since it walked.
    pub count: u32,
    /// Whether its last movement began with a jump. The next one does not count then.
    has_jumped: bool,
}

impl Spring {
    /// Wants a jump with a speed up.
    pub fn press(&mut self, speed: f64) {
        self.wanted = Some(speed);
    }

    /// Begins a movement, and returns the speed up if it jumps. It has so many jumps, and one of them is lost if it falls without any.
    pub fn jumps(&mut self, most: u32, stands: bool) -> Option<f64> {
        let Some(speed) = self.wanted.take() else {
            self.has_jumped = false;
            return None;
        };
        self.count += u32::from(self.count == 0 && !stands);
        let jumps = self.count < most;
        self.count += u32::from(jumps && !self.has_jumped);
        self.has_jumped = jumps;
        jumps.then_some(speed)
    }

    /// Notes that it walks again after it has fallen.
    pub fn land(&mut self) {
        *self = Self::default();
    }
}

/// The timer of a bot for its next try.
#[derive(Debug, Clone, Copy)]
pub struct Hopper {
    /// When it tries to jump.
    next: f64,
    /// The delays without a time after which the time until the next try begins, after a jump and after a landing (85963 and 105979 in `AB_M_BOT`).
    waits: [Delay; 2],
}

impl Default for Hopper {
    fn default() -> Self {
        Self {
            next: f64::INFINITY,
            waits: [Delay::default(); 2],
        }
    }
}

impl Hopper {
    /// Begins the time until the next try anew in a game with frames of some seconds, if the bot jumps with its pattern. It has jumped so often since it walked.
    pub fn begin(
        &mut self,
        hops: Option<&Hops>,
        count: u32,
        (now, beat): (f64, f64),
        dice: &mut Dice,
    ) {
        self.next = hops.map_or(f64::INFINITY, |hops| {
            let pause = if count == 0 {
                hops.pause
            } else {
                hops.air_pause
            };
            now + ending(dice.within(pause), beat)
        });
    }

    /// Returns when the time until the next try ends.
    pub fn due(&self) -> f64 {
        self.next
    }

    /// Tells which of its delays wait, and since when.
    pub(super) fn delayed(&self) -> [Since; 2] {
        self.waits.map(|delay| delay.since())
    }

    /// Lets a frame pass for these delays, and tells which of them are over. The time until the next try begins anew then.
    pub(super) fn count_down(&mut self, frame: f64) -> [bool; 2] {
        self.waits.each_mut().map(|delay| delay.pass(frame))
    }

    /// Goes on with the delays that have begun since the last death.
    pub(super) fn keep(&mut self, last: &Self) {
        self.waits = last.waits;
    }

    /// Forgets some of these delays. A timer that the bot has set by itself goes on.
    pub(super) fn halt(&mut self, which: [bool; 2]) {
        self.waits
            .iter_mut()
            .zip(which)
            .filter(|it| it.1)
            .for_each(|(delay, _)| *delay = Delay::default());
    }

    /// Returns it with its time counted from a moment on.
    pub fn since(self, now: f64) -> Self {
        Self {
            next: self.next - now,
            ..self
        }
    }

    /// Notes that the bot has landed (`Reset Jump Timer`, 105935 in `AB_M_BOT`).
    pub fn land(&mut self, hops: Option<&Hops>) {
        if hops.is_some_and(|hops| hops.restarts) {
            self.waits[1].begin(0.0);
        }
    }

    /// Tells whether it is time for the next try now.
    pub fn is_due(&self, now: f64) -> bool {
        now + PHYSICS.heights.soon >= self.next
    }

    /// Tells whether the bot wants to jump now (`JumpTimerEvent`, 104021 in `AB_M_BOT`). It has jumped so often since it walked, may stand on a floor, and has some
    /// room above its body. If it does not jump, the time until the next try begins at once.
    pub fn wants(
        &mut self,
        hops: &Hops,
        (count, stands): (u32, bool),
        above: f64,
        (now, beat): (f64, f64),
        dice: &mut Dice,
    ) -> bool {
        if !self.is_due(now) {
            return false;
        }
        let is_lucky = dice.chance(hops.chance);
        let can_jump = if count == 0 {
            stands
        } else {
            count < hops.most
        };
        let jumps = is_lucky && above >= hops.room && can_jump;
        if !jumps {
            self.begin(Some(hops), count, (now, beat), dice);
        }
        jumps
    }

    /// Notes that the bot has tried to jump, once the events have answered to that. The time until the next try only begins in the next frame, whatever began meanwhile (85944 to 86017 and 25084 in
    /// `AB_M_BOT`).
    pub fn jump(&mut self) {
        self.next = f64::INFINITY;
        self.waits[0].begin(0.0);
    }
}

#[cfg(test)]
mod tests;
