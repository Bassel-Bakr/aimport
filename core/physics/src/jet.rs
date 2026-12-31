//! A jetpack that starts and stops by its own times, and minds the floor and the ceiling.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use crate::PHYSICS;
use crate::distances::draw;
use crate::easing::Following;
use crate::heights::dice::Dice;
use contracts::scenario::profiles::Range;
use logic::beats::{Since, begin, ending};

/// When a jetpack starts and stops, and what it does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Jet {
    /// Time until it may start.
    pub interval: Range,
    /// Time until it may stop.
    pub duration: Range,
    /// Chance to start after each time.
    pub starts: f64,
    /// Chance to stop after each time.
    pub stops: f64,
    /// Its acceleration, of which each start draws one.
    pub force: Range,
    /// Time after each start until that is there in full, in the time of the bot. It grows evenly.
    pub ramp: f64,
    /// Highest speed up while it is on, whatever led to it.
    pub speed: f64,
    /// How a fall goes towards no speed, by the share of its speed that it loses in each second. Without one, it does not brake.
    pub braking: Following,
    /// How close the floor has to be so that it starts at once, and the ceiling so that it stops.
    pub clearances: [f64; 2],
    /// Whether it also starts at once when the bot stands on the ground.
    pub grounded: bool,
    /// The jump before each start, if there is one.
    pub jump: Option<Hop>,
    /// How much of its acceleration the bot has in the air while it is on, if that is not the usual part.
    pub control: Option<f64>,
}

/// A jump that comes before the start of a jetpack.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hop {
    /// Its speed.
    pub speed: f64,
    /// Room above the bot that it needs. Without that, the jetpack still starts.
    pub room: f64,
    /// Whether it also comes in the air. If not, the jetpack does not start there and waits anew.
    pub in_air: bool,
    /// Time from the jump to the start.
    pub delay: Range,
}

/// Whether a jetpack is on. It has a timer for each, and the one for the next stop also goes on after the
/// ceiling has stopped it.
#[derive(Debug, Clone)]
pub struct Burner {
    /// Its full acceleration since its last start, if it is on.
    force: Option<f64>,
    /// How far the time line for that has come, as a part of the whole.
    share: f64,
    /// Whether a new try with a jump has just taken all of the force away. That comes back with the next step of the time line, or once the jetpack starts anew (`Jetpack Current Force` 104725 and 51066
    /// in `AB_M_BOT`).
    is_cut: bool,
    /// Whether that part still grows (`Jetpack_Acceleration_TL` in `AB_M_BOT`).
    grows: bool,
    /// Whether it has already grown in this frame.
    has_grown: bool,
    /// When it tries to start.
    start: f64,
    /// When it tries to stop.
    stop: f64,
    /// How much is left until it starts after a jump, which is endless without one. Each frame takes its length from that (0x1408416d0).
    follows: f32,
    /// When that has begun.
    since: Since,
    /// Whether the last try to start it could jump. This decides at the end of the time after the first jump.
    could_jump: bool,
    /// Seconds of a frame of the game, whose timers add these up (0x143078f43).
    beat: f64,
}

/// What a jetpack does with a bot at the end of its movement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Boost {
    /// The speed up of the bot, of which it may have lost some in a fall.
    pub speed: f64,
    /// The speed up with which its next movement begins instead, if there is force.
    pub launch: Option<f64>,
    /// Whether it tries to jump, because the floor lets it start.
    pub jumps: bool,
}

impl Burner {
    /// Tells whether it is on.
    pub fn is_on(&self) -> bool {
        self.force.is_some()
    }

    /// Returns a jetpack that is off and waits for its first start in a game with frames of some seconds.
    pub fn new(jet: &Jet, now: f64, beat: f64, dice: &mut Dice) -> Self {
        Self {
            force: None,
            share: 0.0,
            is_cut: false,
            grows: false,
            has_grown: false,
            start: now + ending(draw(jet.interval, dice), beat),
            stop: f64::INFINITY,
            follows: f32::INFINITY,
            since: None,
            could_jump: true,
            beat,
        }
    }

    /// Returns it for the next life of the bot, which begins after a pause since now. What has begun after its death goes on until then, so the timer that stops it
    /// can begin the wait for a start (`TryStopJetpack` and `InitFlySystem` in `AB_M_BOT`). Also tells after which time it last tried to jump meanwhile. The second jetpack is
    /// that of the next life, whose settings the game has read before its first wait (8622, 8671 and 104475).
    pub fn rest(
        &self,
        [jet, own]: [&Jet; 2],
        stands: bool,
        pause: f64,
        dice: &mut Dice,
    ) -> (Self, Option<f64>) {
        let mut next = Self {
            force: None,
            start: f64::INFINITY,
            follows: f32::INFINITY,
            ..self.clone()
        };
        let (mut last, mut jumped) = (0.0, None);
        loop {
            let due = next
                .start
                .min(next.stop)
                .min(last + f64::from(next.follows));
            if due >= pause {
                break;
            }
            if next.wake(jet, stands, (due, due - last), dice) {
                jumped = Some(due);
            }
            last = due;
        }
        let next = Self {
            force: None,
            start: ending(draw(own.interval, dice), self.beat),
            stop: next.stop - pause,
            follows: next.follows - (pause - last) as f32,
            ..next
        };
        (next, jumped)
    }

    /// Forgets the delay until it starts after a jump, as if that had never begun.
    pub fn halt(&mut self) {
        self.follows = f32::INFINITY;
    }

    /// Returns it after a death, which ends all its times and its force (`Disable Bot` 636 and 1031 in `AB_M_BOT`).
    pub fn cleared(self) -> Self {
        Self {
            force: None,
            start: f64::INFINITY,
            stop: f64::INFINITY,
            follows: f32::INFINITY,
            ..self
        }
    }

    /// Returns it for a life that begins without any settings: it is off, and only the timer goes on that stops it (`InitFlySystem` in `AB_M_BOT`).
    pub fn idle(self) -> Self {
        Self {
            force: None,
            start: f64::INFINITY,
            follows: f32::INFINITY,
            ..self
        }
    }

    /// Returns it with all its times counted from a moment on.
    pub fn since(&self, now: f64) -> Self {
        Self {
            start: self.start - now,
            stop: self.stop - now,
            ..self.clone()
        }
    }

    /// Lets its force grow for a frame with a length before the bot moves, if it does so already.
    pub fn lead(&mut self, jet: &Jet, frame: f64) {
        self.has_grown = false;
        self.grow(jet, frame);
    }

    /// Lets its force grow for a frame with a length, if it has not done so in this one. A start in a frame counts for all of that.
    pub fn grow(&mut self, jet: &Jet, frame: f64) {
        if !self.grows || self.has_grown {
            return;
        }
        self.has_grown = true;
        self.is_cut = false;
        self.share += frame / jet.ramp;
        self.grows = self.share <= 1.0;
        self.share = self.share.min(1.0);
    }

    /// Pushes a bot at the end of its movement, which has some room below and above it and may stand on the ground. A start close to the floor gives force
    /// from the next frame on, and the frame in which the ceiling stops the jetpack still brakes a fall (`Jetpack Apply Force`, 104793 in `AB_M_BOT`). The
    /// delay of a start after a jump already loses this frame, and the other times count from its end, which is now (0x143079612).
    pub fn push(
        &mut self,
        jet: &Jet,
        ([below, above], stands): ([f64; 2], bool),
        speed: f64,
        [now, frame]: [f64; 2],
        dice: &mut Dice,
    ) -> Boost {
        let [floor, ceiling] = jet.clearances;
        let still = Boost {
            speed,
            launch: None,
            jumps: false,
        };
        let Some(force) = self.force else {
            let starts = below < floor || jet.grounded && stands;
            let jumps = starts && self.begin(jet, stands, now, dice);
            return Boost { jumps, ..still };
        };
        let brakes = jet.braking.share > 0.0 && speed < 0.0;
        let speed = if brakes {
            jet.braking.follow(speed, 0.0, frame)
        } else {
            speed
        };
        if above < ceiling {
            self.turn_off(jet, now, dice);
            return Boost { speed, ..still };
        }
        let share = if self.is_cut { 0.0 } else { self.share };
        let launch = (speed + force * share * frame).min(jet.speed);
        Boost {
            speed,
            launch: Some(launch),
            ..still
        }
    }

    /// Does all that it is time for at the end of a frame of the game with a length, and tells whether it tries to jump.
    pub fn wake(
        &mut self,
        jet: &Jet,
        stands: bool,
        (now, frame): (f64, f64),
        dice: &mut Dice,
    ) -> bool {
        let late = now + PHYSICS.heights.soon;
        if self.count_down(frame) {
            self.follow(jet, now, dice);
        }
        let mut jumps = false;
        for _ in 0..2 {
            if late < self.stop.min(self.start) {
                break;
            }
            if self.stop <= self.start {
                self.try_to_stop(jet, now, dice);
            } else {
                jumps |= self.try_to_start(jet, stands, now, dice);
            }
        }
        jumps
    }

    /// Returns when its timers end: that for its next start, and that for its next stop.
    pub fn ends(&self) -> [f64; 2] {
        [self.start, self.stop]
    }

    /// Tells whether it waits for the end of the delay between a jump and its start, and since when.
    pub fn delayed(&self) -> Since {
        self.since.filter(|_| self.follows < f32::INFINITY)
    }

    /// Lets a frame pass for that delay, and tells whether it is over (0x1408416d0).
    pub fn count_down(&mut self, frame: f64) -> bool {
        self.follows -= frame as f32;
        let is_over = self.follows <= 0.0;
        if is_over {
            self.follows = f32::INFINITY;
        }
        is_over
    }

    /// Starts some time after a jump, unless the last try to start could not jump (4899 in `AB_M_BOT`).
    pub fn follow(&mut self, jet: &Jet, now: f64, dice: &mut Dice) {
        if self.could_jump {
            self.turn_on(jet, now, dice);
        } else {
            self.turn_off(jet, now, dice);
        }
    }

    /// Stops it by chance, or waits for the next try (`TryStopJetpack`, 105512 in `AB_M_BOT`).
    pub fn try_to_stop(&mut self, jet: &Jet, now: f64, dice: &mut Dice) {
        self.stop = f64::INFINITY;
        if dice.chance(jet.stops) {
            self.turn_off(jet, now, dice);
        } else {
            self.stop = now + ending(draw(jet.duration, dice), self.beat);
        }
    }

    /// Starts it by chance, or waits for the next try, and tells whether it tries to jump (`TryActivateJetpack`, 104634 in `AB_M_BOT`).
    pub fn try_to_start(&mut self, jet: &Jet, stands: bool, now: f64, dice: &mut Dice) -> bool {
        self.start = f64::INFINITY;
        if dice.chance(jet.starts) {
            return self.begin(jet, stands, now, dice);
        }
        self.start = now + ending(draw(jet.interval, dice), self.beat);
        false
    }

    /// Starts it at once, or some time after a jump, and tells whether it tries to jump. It waits anew if the bot cannot jump because it is in the air. A jump
    /// before the end of that time does not change it, and neither does a try that cannot jump, but whether it starts then depends on the
    /// last try (105722 in `AB_M_BOT`).
    fn begin(&mut self, jet: &Jet, stands: bool, now: f64, dice: &mut Dice) -> bool {
        self.start = f64::INFINITY;
        match jet.jump {
            None => {
                self.could_jump = true;
                self.turn_on(jet, now, dice);
                false
            }
            Some(hop) if !hop.in_air && !stands => {
                self.could_jump = false;
                self.turn_off(jet, now, dice);
                false
            }
            Some(hop) => {
                (self.could_jump, self.is_cut) = (true, true);
                let delay = draw(hop.delay, dice) as f32;
                if self.follows == f32::INFINITY {
                    (self.follows, self.since) = (delay, begin());
                }
                true
            }
        }
    }

    /// Starts it (4959 to 5075 in `AB_M_BOT`).
    fn turn_on(&mut self, jet: &Jet, now: f64, dice: &mut Dice) {
        (self.force, self.is_cut) = (Some(draw(jet.force, dice)), false);
        self.stop = now + ending(draw(jet.duration, dice), self.beat);
        self.grows = jet.ramp > 0.0;
        self.share = if self.grows { 0.0 } else { 1.0 };
    }

    /// Stops it. It waits for its next start from now on.
    fn turn_off(&mut self, jet: &Jet, now: f64, dice: &mut Dice) {
        self.force = None;
        self.start = now + ending(draw(jet.interval, dice), self.beat);
    }
}

#[cfg(test)]
mod tests;
