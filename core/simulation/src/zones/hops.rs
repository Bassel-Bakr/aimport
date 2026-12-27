//! The timer after which a bot tries to jump by itself (docs/app.md).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::acts::ending;
use super::glide::frame;
use contracts::scenario::profiles::Range;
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

/// The timer of a bot for its next try.
#[derive(Debug)]
pub struct Hopper {
    /// When it tries to jump.
    next: f64,
    /// How often it has jumped since it stood.
    count: u32,
}

impl Default for Hopper {
    fn default() -> Self {
        Self {
            next: f64::INFINITY,
            count: 0,
        }
    }
}

impl Hopper {
    /// Begins the time until the next try anew, if the bot jumps with its pattern.
    pub fn begin(&mut self, hops: Option<&Hops>, now: f64, dice: &mut Dice) {
        self.next = hops.map_or(f64::INFINITY, |hops| {
            let pause = if self.count == 0 {
                hops.pause
            } else {
                hops.air_pause
            };
            now + ending(dice.within(pause))
        });
    }

    /// Notes that the bot has landed.
    pub fn land(&mut self, hops: Option<&Hops>, now: f64, dice: &mut Dice) {
        self.count = 0;
        if hops.is_some_and(|hops| hops.restarts) {
            self.begin(hops, now, dice);
        }
    }

    /// Tells whether the bot can jump before a leap, which needs no room and no timer. It has so many jumps until it lands, and
    /// one of them is lost if it is in the air without any.
    pub fn leap(&mut self, most: u32, stands: bool) -> bool {
        self.count = self.count.max(u32::from(!stands));
        let jumps = self.count < most;
        self.count += u32::from(jumps);
        jumps
    }

    /// Tells whether the bot jumps now. It may stand on a floor, and has some room above its body.
    pub fn step(
        &mut self,
        hops: &Hops,
        stands: bool,
        above: f64,
        now: f64,
        dice: &mut Dice,
    ) -> bool {
        if now < self.next {
            return false;
        }
        let is_lucky = dice.roll() < hops.chance;
        let can_jump = if self.count == 0 {
            stands
        } else {
            self.count < hops.most
        };
        let jumps = is_lucky && above >= hops.room && can_jump;
        self.count += u32::from(jumps);
        let since = if jumps { now + frame() } else { now };
        self.begin(Some(hops), since, dice);
        jumps
    }
}

#[cfg(test)]
mod tests;
