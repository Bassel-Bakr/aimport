//! How far down a bot is while it crouches (docs/porting-followup.md, C-022).
//!
//! Its height and its highest speed change together, on a way that takes its time. If the bot changes its mind before the end
//! of that way, it goes back from there.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

#[cfg(test)]
mod tests;

use contracts::scenario::profiles::Low;

/// How far down a bot is.
#[derive(Debug, Clone, Copy, Default)]
pub struct Stance {
    /// How it crouches, or did the last time.
    low: Option<Low>,
    /// Whether it goes down or stays there.
    is_down: bool,
    /// Whether it has ever begun to go down. Its way does not move before that.
    has_begun: bool,
    /// Which share of the time for the whole way was over at the last look.
    share: f64,
    /// When it last looked.
    now: f64,
}

impl Stance {
    /// Goes on until a time, and hears how the bot crouches with its pattern and whether it holds the key for that.
    pub fn step(&mut self, low: Option<Low>, is_held: bool, now: f64) {
        self.share = self.share_at(now);
        self.now = now;
        self.is_down = is_held && low.is_some();
        self.has_begun |= self.is_down;
        self.low = low.or(self.low);
    }

    /// Returns which part of the way down is behind it at a time after the last look.
    pub fn depth(&self, now: f64) -> f64 {
        self.low
            .map_or(0.0, |low| low.lowering.depth(self.share_at(now)))
    }

    /// Returns which part of the way down was behind it at the last look.
    pub fn lowered(&self) -> f64 {
        self.depth(self.now)
    }

    /// Returns the part of its height that the bot has at a time after the last look.
    pub fn height(&self, now: f64) -> f64 {
        self.part(now, |low| low.height)
    }

    /// Returns the part of its highest speed that the bot has now.
    pub fn speed(&self) -> f64 {
        self.part(self.now, |low| low.speed)
    }

    /// Returns the speed that the bot has now if it has none while it stands.
    pub fn own_speed(&self) -> f64 {
        self.low
            .map_or(0.0, |low| low.own_speed * low.lowering.depth(self.share))
    }

    /// Returns the part of its acceleration that the bot has now, which changes at once with the key.
    pub fn acceleration(&self) -> f64 {
        let low = self.low.filter(|_| self.is_down);
        low.map_or(1.0, |low| low.acceleration)
    }

    /// Returns the acceleration that the bot has now if it has none while it stands (0x141042dc0 in KovaaKs).
    pub fn own_acceleration(&self) -> f64 {
        self.low
            .filter(|_| self.is_down)
            .map_or(0.0, |low| low.own_acceleration)
    }

    /// Returns the part of something that the bot has at a time, from the one that it has when it is all the way down.
    fn part(&self, now: f64, lowest: impl Fn(&Low) -> f64) -> f64 {
        self.low.as_ref().map_or(1.0, |low| {
            let depth = low.lowering.depth(self.share_at(now));
            1.0 + (lowest(low) - 1.0) * depth
        })
    }

    /// Returns which share of the time for the whole way is over at a time after the last look. With a time below 0, the way goes backwards:
    /// up while the bot crouches, and down after that (0x143051fe0 in KovaaKs).
    fn share_at(&self, now: f64) -> f64 {
        let time = self.low.map_or(0.0, |it| it.lowering.time);
        let way = (now - self.now) / time;
        match (self.has_begun, self.is_down) {
            (false, _) => self.share,
            (_, is_down) if time == 0.0 => f64::from(u8::from(is_down)),
            (_, true) => (self.share + way).clamp(0.0, 1.0),
            (_, false) => (self.share - way).clamp(0.0, 1.0),
        }
    }
}
