//! How the engine of both games counts time: delays, and timers that come again and again (docs/game-logic.md).
//!
//! A delay takes each frame off what is left, in numbers of 32 bits, so rounding decides whether it ends a frame later. A timer compares an
//! end with a clock of 64 bits, to which frames of 32 bits are added.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use std::fmt;
use std::num::NonZeroU64;
use std::sync::atomic::{AtomicU64, Ordering};

/// When something has begun to wait, if it does: a number that is higher than those of all that has begun before.
pub type Since = Option<NonZeroU64>;

/// The number of what begins next.
static NEXT: AtomicU64 = AtomicU64::new(1);

/// Returns the number of something that begins to wait now. Only the order of these counts, so all runs of a program can share them.
pub fn begin() -> Since {
    NonZeroU64::new(NEXT.fetch_add(1, Ordering::Relaxed))
}

/// Something that waits for a time (0x1408416d0 in Aimbeast). It counts from the next frame on in which its owner ends delays. Two of them are equal, and look the same, if the same time is left of them,
/// because they get another number in each run.
#[derive(Clone, Copy, Default)]
pub struct Delay {
    /// How much is left of the time, if it waits.
    left: Option<f32>,
    /// When it has begun.
    since: Since,
}

impl fmt::Debug for Delay {
    fn fmt(&self, text: &mut fmt::Formatter) -> fmt::Result {
        text.debug_tuple("Delay").field(&self.left).finish()
    }
}

impl PartialEq for Delay {
    fn eq(&self, other: &Self) -> bool {
        self.left == other.left
    }
}

impl Delay {
    /// Begins to wait, unless it waits already (`Delay`, 0x142a14cf0).
    pub fn begin(&mut self, time: f64) {
        if !self.waits() {
            self.begin_anew(time);
        }
    }

    /// Begins to wait anew (`RetriggerableDelay`).
    pub fn begin_anew(&mut self, time: f64) {
        (self.left, self.since) = (Some(time as f32), begin());
    }

    /// Tells whether it waits.
    pub fn waits(&self) -> bool {
        self.left.is_some()
    }

    /// Returns when it has begun, if it waits.
    pub fn since(&self) -> Since {
        self.since.filter(|_| self.waits())
    }

    /// Lets a frame pass, and tells whether it has waited long enough. Then it waits no more.
    pub fn pass(&mut self, frame: f64) -> bool {
        self.left = self.left.map(|left| left - frame as f32);
        let is_over = self.left.is_some_and(|left| left <= 0.0);
        if is_over {
            self.left = None;
        }
        is_over
    }
}

/// The clock of all timers of a game (0x143078f43 in Aimbeast).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Watch(f64);

impl Watch {
    /// Lets a frame pass.
    pub fn pass(&mut self, frame: f64) {
        self.0 += f64::from(frame as f32);
    }
}

/// Returns after which time a timer ends in a game with frames of some seconds, which it only does once that is over. One without a time never does.
pub fn ending(time: f64, frame: f64) -> f64 {
    if time > 0.0 {
        lasting(time, frame)
    } else {
        f64::INFINITY
    }
}

/// Returns how long a time of the game is in ours. The game keeps it and the length of each frame with 32 bits and adds the frames up (0x143078f43 to
/// 0x143078f58). So its frames are a bit longer than 1/60 s, and a time of some whole frames is over with the last of these and not only a frame later.
pub fn lasting(time: f64, frame: f64) -> f64 {
    f64::from(time as f32) * frame / f64::from(frame as f32)
}

/// The clock of all timers of a game as somebody sees it who has a time of its own and frames that all have the same length. It only moves as the timers of a frame
/// begin to run, so whatever is set in a frame counts from its end (0x14307188a to 0x1430718e6, 0x143079612 in Aimbeast).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Clock {
    /// Seconds of a frame.
    frame: f64,
    /// When the frame ends that is played now, or the last one that somebody has told about.
    end: f64,
    /// Whether it has moved in that frame.
    has_moved: bool,
}

impl Clock {
    /// Returns one for somebody who appears as the timers of a frame of some seconds run.
    pub fn new(frame: f64) -> Self {
        Self {
            frame,
            end: 0.0,
            has_moved: true,
        }
    }

    /// Notices that a frame begins that ends at a moment.
    pub fn begin_frame(&mut self, end: f64) {
        (self.end, self.has_moved) = (end, false);
    }

    /// Moves on, because the timers of the frame begin to run.
    pub fn go_on(&mut self) {
        self.has_moved = true;
    }

    /// Counts its time from a later moment on.
    pub fn shift(&mut self, time: f64) {
        self.end -= time;
    }

    /// Returns after how long a timer with a time ends.
    pub fn lasts(&self, time: f64) -> f64 {
        lasting(time, self.frame)
    }

    /// Returns from when on a timer counts that somebody sets at a moment.
    pub fn begins(&self, now: f64) -> f64 {
        self.end.max(now)
    }

    /// Returns what it shows at a moment. That is the moment itself if nobody has told about its frame.
    fn shows(&self, now: f64) -> f64 {
        let is_told = (now - self.end) / self.frame < 0.5;
        match (is_told, self.has_moved) {
            (true, true) => self.end,
            (true, false) => self.end - self.frame,
            (false, _) => now,
        }
    }

    /// Returns how much of its time a timer has left at a moment that ends at another one: its end minus the clock, rounded to 32 bits, or its whole time if it
    /// was set in this frame (0x1430715e0 in Aimbeast). The frames are counted, so that nothing else is rounded.
    pub fn left(&self, now: f64, time: f64, end: f64) -> f64 {
        let since = self.shows(now) - (end - self.lasts(time));
        let frames = (since / self.frame).round().max(0.0);
        let left = f64::from(time as f32) - frames * f64::from(self.frame as f32);
        f64::from(left as f32)
    }
}

/// A timer that comes again and again (0x143071620 and 0x143078ec0 in Aimbeast).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Timer {
    /// When it comes next, if it runs.
    end: Option<f64>,
    /// The time from one end to the next.
    rate: f32,
    /// How often it has been set or ended, so that everybody can see whether it still is the same one.
    number: u32,
}

impl Timer {
    /// Returns one that does not run.
    pub fn new() -> Self {
        Self {
            end: None,
            rate: 0.0,
            number: 0,
        }
    }

    /// Sets it anew. It counts from the time that the clock shows at the end of this frame. Without a time, it only ends (0x142a18700).
    pub fn set(&mut self, watch: &Watch, time: f64) {
        self.clear();
        let rate = time as f32;
        if rate > 0.0 {
            (self.end, self.rate) = (Some(watch.0 + f64::from(rate)), rate);
        }
    }

    /// Ends it.
    pub fn clear(&mut self) {
        (self.end, self.number) = (None, self.number.wrapping_add(1));
    }

    /// Tells whether it runs.
    pub fn runs(&self) -> bool {
        self.end.is_some()
    }

    /// Returns when it comes next by its clock, if it runs.
    pub fn end(&self) -> Option<f64> {
        self.end
    }

    /// Returns how long ago its end was and how often it comes now, if its time is over (0x143079198 to 0x1430791bb).
    pub fn due(&self, watch: &Watch) -> Option<(f64, u32)> {
        let late = watch.0 - self.end.filter(|end| watch.0 > *end)?;
        Some((late, (late / f64::from(self.rate)) as f32 as u32 + 1))
    }

    /// Goes on after it has come so often (0x14307938f to 0x1430793a8).
    pub fn go_on(&mut self, count: u32) {
        let way = f64::from(count as f32 * self.rate);
        self.end = self.end.map(|end| end + way);
    }
}

impl Default for Timer {
    /// Returns one that does not run.
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
