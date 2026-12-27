//! The keys with which a bot jumps, crouches and flies up and down, from one of its patterns or lives to the next.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use contracts::scenario::profiles::Pattern;
use physics::heights::dice::Dice;
use physics::keys::{Key, Place};
use physics::walking::Own;

/// What a bot does with its keys.
#[derive(Debug, Clone, Copy)]
pub(super) struct Keys {
    /// The one for jumping.
    pub jump: Key,
    /// The one for crouching.
    pub crouch: Key,
    /// How it flies up and down.
    pub upward: Own,
}

/// The dice for what a bot does with its keys: for jumping and flying, and for crouching.
pub(super) type Pair<'a> = [&'a mut Dice; 2];

impl Keys {
    /// Lets them go and begins anew with a pattern (docs/porting-followup.md, C-023).
    pub fn restart(&mut self, pattern: &Pattern, now: f64, [height, _]: Pair) {
        self.crouch.restart(now);
        restart(&mut self.jump, &mut self.upward, pattern, now, height);
    }

    /// Goes on with them until a time without a body.
    pub fn idle(&mut self, pattern: &Pattern, time: f64, [height, stoops]: Pair) {
        if let Some(jumps) = pattern.jumps {
            let how = (jumps.interval, jumps.held);
            self.jump.idle(Place::First, how, time, height);
        }
        if let Some(crouching) = pattern.crouching {
            let how = (crouching.interval, crouching.held);
            self.crouch.idle(Place::Second, how, time, stoops);
        }
        if pattern.upright().is_none() {
            self.upward.idle(time, height);
        }
    }

    /// Returns them with times that count from another moment on.
    pub fn since(self, now: f64) -> Self {
        Self {
            jump: self.jump.since(now),
            crouch: self.crouch.since(now),
            upward: self.upward.since(now),
        }
    }
}

/// Lets the keys go with which a bot jumps and flies, and begins anew with a pattern.
pub(super) fn restart(
    jump: &mut Key,
    upward: &mut Own,
    pattern: &Pattern,
    now: f64,
    dice: &mut Dice,
) {
    jump.restart(now);
    if pattern.upright().is_none() {
        upward.restart(pattern.upward, now, dice);
    }
}
