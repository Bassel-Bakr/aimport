//! Plays the leaps of a bot of Aimbeast (`AB_M_BOT`, entries `Leap ATimer` and `Leap`).
//!
//! The bot first waits for a whole interval. Each time that its timer ends, it starts anew, and the
//! bot leaps by a chance: it tries a plain jump, and [`DELAY`] later its whole speed is set. An
//! interval of 0 only delays the first leap by a frame, but as a timer, it never ends. So such a bot
//! leaps once.

use super::aimbeast::{Records, heading};
use super::dashes::Draws;
use super::flights::{FRAME, Way};

/// Time in seconds from the jump of a leap until the leap itself.
const DELAY: f64 = 0.2;

/// Longest time without another one, for what never happens.
const NEVER: f64 = f64::INFINITY;

/// How a bot leaps.
#[derive(Debug, Clone)]
pub(super) struct Leap {
    /// Shortest and longest time between two of them.
    interval: [f64; 2],
    /// Share of the times in which it does.
    chance: f64,
    /// Lowest and highest speed up.
    up: [f64; 2],
    /// Where it leads besides up.
    pub(super) way: Way,
}

/// When a bot leaps.
#[derive(Debug)]
pub(super) struct Clock {
    /// When the timer ends.
    next: f64,
    /// When the speed is set after the jump.
    launch: f64,
}

/// What a leap does now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Step {
    /// The bot tries to jump.
    Jump,
    /// It gets this speed up.
    Launch(f64),
}

/// Reads the leaps of a bot that its timer starts and that have a direction.
pub(super) fn read(bot: &Records) -> Option<Leap> {
    let is_one = bot.flag("EnableLeap?") && !bot.flag("LeapOnHit?");
    let heading = heading(bot, "Leap").filter(|_| is_one)?;
    let both = |names: [&str; 2]| names.map(|name| bot.number(name, 0.0));
    let [min, max] = both(["LeapInterval", "LeapIntervalMax"]);
    let distance = both(["LeapDistanceMin", "LeapDistanceMax"]);
    Some(Leap {
        interval: [
            min,
            if bot.flag("LeapRandomizeInterval") {
                max
            } else {
                min
            },
        ],
        chance: bot.number("LeapChance", 0.0),
        up: both(["Leap Z Boost Min", "Leap Z Boost Max"]),
        way: Way {
            heading,
            speed: (distance[0] + distance[1]) / 2.0,
        },
    })
}

impl Clock {
    /// Returns the clock of a new bot.
    pub(super) fn new(leap: Option<&Leap>, draws: &mut Draws) -> Self {
        Self {
            next: leap.map_or(NEVER, |it| draws.in_range(it.interval).max(FRAME)),
            launch: NEVER,
        }
    }

    /// Returns what the leap does now, if it does something.
    pub(super) fn step(&mut self, leap: &Leap, now: f64, draws: &mut Draws) -> Option<Step> {
        if now >= self.launch {
            self.launch = NEVER;
            return Some(Step::Launch(draws.in_range(leap.up)));
        }
        if now < self.next {
            return None;
        }
        let interval = draws.in_range(leap.interval);
        self.next = if interval > 0.0 {
            now + interval.max(FRAME)
        } else {
            NEVER
        };
        let is_free = self.launch == NEVER;
        (draws.next() < leap.chance && is_free).then(|| {
            self.launch = now + DELAY;
            Step::Jump
        })
    }
}
