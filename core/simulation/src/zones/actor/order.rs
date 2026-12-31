//! In which order a bot sets its timers in a frame, which decides between those that end together (docs/app.md, "Equal ends").
//!
//! Its walk and its flight set some for each other in one moment, and the place to which it walks is chosen before or after that. They write that down. All others come after these, in the order
//! of [`TIMED`]: what an event does comes before its next timer (88667 and 95747 in `AB_M_BOT`), and so do the directions of a movement profile before all but its place (73548, 97022).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::Actor;
use crate::zones::agenda::{TIMED, Timer};
use crate::zones::legs::Legs;
use crate::zones::wings::Wings;
use logic::{Entry, Ledger, When};
use physics::walls::Rule;

/// The number of its walk in the list.
const WALK: usize = 0;

/// The number of its flight there.
const FLIGHT: usize = 1;

/// The number of what it writes down itself, with the places of the timers in [`TIMED`].
const OWN: usize = 2;

impl<R: Rule> Actor<'_, R> {
    /// Writes down from now on in which order it sets these timers.
    pub(crate) fn keep_order(&mut self) {
        self.ledger = Ledger::new();
        self.share_order();
    }

    /// Lets its walk and its flight write into its list, also if they are new.
    pub(super) fn share_order(&mut self) {
        let Self {
            legs,
            wings,
            ledger,
            ..
        } = self;
        if let Some(legs) = legs {
            legs.memory().write_to(ledger.of(WALK));
        }
        if let Some(wings) = wings {
            wings.memory().write_to(ledger.of(FLIGHT));
        }
    }

    /// Writes down that the time has begun after which it chooses the place to which it walks.
    pub(super) fn tell_goal(&self) {
        let places = TIMED.iter().zip(self.ends()).enumerate();
        for (place, (_, end)) in places.filter(|(_, (timer, _))| **timer == Timer::Goal) {
            self.ledger.of(OWN).set(place, end);
        }
    }

    /// Tells one after the other which of these timers it has set or stopped since the last time, by their places in [`TIMED`], and when they end then.
    pub(crate) fn take_order(&self, mut tell: impl FnMut(usize, f64)) {
        self.ledger.take(|Entry { name, when }| {
            let [part, number] = name;
            let timer = match part {
                WALK => self
                    .legs
                    .as_ref()
                    .and_then(|legs: &Legs| legs.timer(number))
                    .map(Timer::Leg),
                FLIGHT => self
                    .wings
                    .as_ref()
                    .filter(|wings: &&Wings| wings.is_timer(number))
                    .map(|_| Timer::Wing),
                _ => TIMED.get(number).copied(),
            };
            let place = TIMED.iter().position(|other| Some(*other) == timer);
            if let (Some(place), When::At(end) | When::Again(end)) = (place, when) {
                tell(place, end);
            }
        });
    }
}
