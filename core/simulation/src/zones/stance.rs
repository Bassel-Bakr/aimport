//! How far down a bot is while it crouches (docs/porting-followup.md, C-022).
//!
//! Its height and its highest speed change together, on a way that takes its time. If the bot changes its mind before the end
//! of that way, it goes back from there.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

#[cfg(test)]
mod tests;

use contracts::scenario::profiles::Crouching;

/// How far down a bot is.
#[derive(Debug, Clone, Copy, Default)]
pub struct Stance {
    /// How it crouches, or did the last time.
    crouching: Option<Crouching>,
    /// Whether it goes down or stays there.
    is_down: bool,
    /// Which share of the time for the whole way was over at the last look.
    share: f64,
    /// When it last looked.
    now: f64,
}

impl Stance {
    /// Goes on until a time, and hears how the bot crouches with its pattern and whether it holds the key for that.
    pub fn step(&mut self, crouching: Option<Crouching>, is_held: bool, now: f64) {
        self.share = self.share_at(now);
        self.now = now;
        self.is_down = is_held && crouching.is_some();
        self.crouching = crouching.or(self.crouching);
    }

    /// Returns the part of its height that the bot has at a time after the last look.
    pub fn height(&self, now: f64) -> f64 {
        self.part(now, |crouching| crouching.height)
    }

    /// Returns the part of its highest speed that the bot has now.
    pub fn speed(&self) -> f64 {
        self.part(self.now, |crouching| crouching.speed)
    }

    /// Returns the part of its acceleration that the bot has now, which changes at once with the key.
    pub fn acceleration(&self) -> f64 {
        let crouching = self.crouching.filter(|_| self.is_down);
        crouching.map_or(1.0, |crouching| crouching.acceleration)
    }

    /// Returns the part of something that the bot has at a time, from the one that it has when it is all the way down.
    fn part(&self, now: f64, lowest: impl Fn(&Crouching) -> f64) -> f64 {
        self.crouching.as_ref().map_or(1.0, |crouching| {
            let depth = crouching.lowering.depth(self.share_at(now));
            1.0 + (lowest(crouching) - 1.0) * depth
        })
    }

    /// Returns which share of the time for the whole way is over at a time after the last look.
    fn share_at(&self, now: f64) -> f64 {
        let time = self.crouching.map_or(0.0, |it| it.lowering.time);
        let end = if self.is_down { 1.0 } else { 0.0 };
        if time > 0.0 {
            let way = (now - self.now) / time;
            (self.share + way.copysign(end - 0.5)).clamp(0.0, 1.0)
        } else {
            end
        }
    }
}
