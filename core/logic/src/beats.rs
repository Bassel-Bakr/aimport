//! How the engine of both games counts time: delays, and timers that come again and again (docs/game-logic.md).
//!
//! A delay takes each frame off what is left, in numbers of 32 bits, so rounding decides whether it ends a frame later. A timer compares an
//! end with a clock of 64 bits, to which frames of 32 bits are added.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

/// Something that waits for a time (0x1408416d0 in Aimbeast). It counts from the next frame on in which its owner ends delays.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Delay(Option<f32>);

impl Delay {
    /// Begins to wait, unless it waits already (`Delay`, 0x142a14cf0).
    pub fn begin(&mut self, time: f64) {
        self.0 = self.0.or(Some(time as f32));
    }

    /// Begins to wait anew (`RetriggerableDelay`).
    pub fn begin_anew(&mut self, time: f64) {
        self.0 = Some(time as f32);
    }

    /// Loses a time at once, without ending because of that.
    pub fn lose(&mut self, time: f64) {
        self.0 = self.0.map(|left| left - time as f32);
    }

    /// Tells whether it waits.
    pub fn waits(&self) -> bool {
        self.0.is_some()
    }

    /// Lets a frame pass, and tells whether it has waited long enough. Then it waits no more.
    pub fn pass(&mut self, frame: f64) -> bool {
        self.0 = self.0.map(|left| left - frame as f32);
        let is_over = self.0.is_some_and(|left| left <= 0.0);
        if is_over {
            self.0 = None;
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
