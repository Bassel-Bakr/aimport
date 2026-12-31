//! How new directions of a bot lead to each other at once (`Add Movement Dodge Cooldowns` in `AB_M_BOT`, docs/app.md).
//!
//! In the game, these are calls inside of calls. Here, what is still to be done is in a list, and what was added last is done first. So the order is that of the calls, and
//! no number says how many of them there can be.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::Actor;
use crate::zones::acts::{Axis, Cue, MOST};
use physics::walls::Rule;

/// Something that is still to be done because of a new direction.
#[derive(Debug, Clone, Copy)]
pub(super) enum Link {
    /// Lets a direction that has just been taken delay the others.
    Take,
    /// Delays the next direction on a level axis by a time, or lets it come at once.
    Legs(Axis, f64),
    /// Does the same with the next one up or down.
    Wings(f64),
    /// Lets the events answer to a new direction up or down, if there is one.
    Turn,
    /// Lets the events answer to one that an event has just given the bot.
    Sent,
    /// Lets the next event come, while the bot stands or not.
    Act(bool),
    /// Notices that the bot lands again.
    Land,
    /// Lets the events go on that have waited since something before that.
    Free([bool; MOST]),
    /// Does what is left of a new direction up or down after its events.
    Answer(f64),
    /// Ends that direction once the others have answered to it.
    Finish,
    /// Goes where the walk leads now.
    Tread,
    /// Begins the delay with a number after which the bot can turn away from the same side again.
    Wait(usize),
}

/// How many kinds of these there are.
const LINKS: usize = 11;

/// The new directions of one moment.
#[derive(Debug, Default)]
pub(super) struct Links {
    /// What is still to be done.
    list: Vec<(Link, f64)>,
    /// Whether somebody goes through that now.
    runs: bool,
    /// How many directions have already delayed the others.
    count: u32,
    /// Whether the level directions lead to each other without an end.
    is_endless: bool,
}

impl Links {
    /// Begins with places for all that a new direction of each of the three kinds can lead to once. Only chains that go on by chance need more.
    pub fn new() -> Self {
        let mut links = Self::default();
        links.list.reserve(3 * LINKS);
        links
    }
}

impl<R: Rule> Actor<'_, R> {
    /// Lets a new direction on one axis of its movement delay the next ones of the others, or join them at once, if its game does that. Each of these does the
    /// same again before the next axis is looked at. What is left of a turn away from a wall comes after all of that (6667 and 6681 in `AB_M_BOT`).
    pub(super) fn cool(&mut self, now: f64) {
        self.plan_wait(now);
        self.link(Link::Take, now);
    }

    /// Notes that the bot still has to do what is left of a turn, if it has just turned.
    fn plan_wait(&mut self, now: f64) {
        let turned = self.legs.as_mut().and_then(|legs| legs.turned.take());
        if let Some(number) = turned {
            self.plan(Link::Wait(number), now);
        }
    }

    /// Notices that its flight has another direction, and what that leads to.
    pub(super) fn turn_upright(&mut self, now: f64) {
        self.link(Link::Turn, now);
    }

    /// Notices that an event has given its flight another direction. The events answer to that first, and only then does it delay the others (24214 and 24190 in `AB_M_BOT`).
    pub(super) fn turn_by_act(&mut self, now: f64) {
        self.link(Link::Sent, now);
    }

    /// Lets the events answer to a new direction up or down, and then does what is left of that. Those that have waited for their turn since something else has happened come after all of it.
    fn answer_upright(&mut self, now: f64) {
        if let Some(wings) = &mut self.wings {
            let rest = wings.hold();
            let held = self.acts.hear_within(Cue::Upright, now);
            self.plan(Link::Answer(rest), now);
            self.plan(Link::Free(held), now);
            self.plan(Link::Land, now);
            self.plan(Link::Act(self.stood), now);
        }
    }

    /// Lets what leads to other directions be followed by its walk.
    pub(super) fn cool_and_tread(&mut self, now: f64) {
        if self.links.runs {
            self.plan(Link::Tread, now);
            self.plan_wait(now);
            self.plan(Link::Take, now);
        } else {
            self.cool(now);
            self.tread();
        }
    }

    /// Does something with all that comes of it. If that comes of something else itself, it is only noted.
    fn link(&mut self, link: Link, now: f64) {
        self.plan(link, now);
        if self.links.runs {
            return;
        }
        self.links.runs = true;
        while let Some((link, now)) = self.links.list.pop() {
            self.follow_link(link, now);
        }
        (self.links.runs, self.links.count, self.links.is_endless) = (false, 0, false);
    }

    /// Notes something that comes next. What is noted last is done first.
    fn plan(&mut self, link: Link, now: f64) {
        self.links.list.extend([(link, now)]);
    }

    /// Does the next part of something.
    fn follow_link(&mut self, link: Link, now: f64) {
        match link {
            Link::Take => self.lead_others(now),
            Link::Legs(axis, time) => {
                if let Some(legs) = &mut self.legs {
                    legs.cool(axis, time, now, &mut self.chances.walk);
                    self.plan(Link::Take, now);
                }
            }
            Link::Wings(time) => {
                if let Some(wings) = &mut self.wings {
                    wings.cool(time, now, &mut self.chances.flight);
                    self.plan(Link::Turn, now);
                }
            }
            Link::Turn => {
                self.plan(Link::Take, now);
                if self.wings.as_mut().is_some_and(|wings| wings.has_turned()) {
                    self.answer_upright(now);
                }
            }
            Link::Sent => {
                self.plan(Link::Take, now);
                self.answer_upright(now);
            }
            Link::Act(stands) => {
                if let Some(done) = self.next_act(now, stands) {
                    self.plan(Link::Act(stands), now);
                    self.fall_by_act(now);
                    self.perform(done, now);
                }
            }
            Link::Land => self.land_again(),
            Link::Free(held) => self.acts.let_go(held),
            Link::Answer(rest) => {
                if let Some(wings) = &mut self.wings {
                    wings.answer(rest, now, &mut self.chances.flight);
                }
            }
            Link::Finish => {
                if let Some(wings) = &mut self.wings {
                    wings.finish(now, &mut self.chances.flight);
                }
            }
            Link::Tread => self.tread(),
            Link::Wait(number) => {
                if let Some(legs) = &mut self.legs {
                    legs.wait(number, now, &mut self.chances.walk);
                }
            }
        }
    }

    /// Notes what the directions that have just been taken do to the others: a level one first to the other level one and then to the flight, and one of the flight to both
    /// level ones. If the level ones lead to each other without an end, they do not do that any more. The game would close by that.
    fn lead_others(&mut self, now: f64) {
        let level = self.legs.as_mut().and_then(|legs| legs.cooled.take());
        let upright = self.wings.as_mut().and_then(|wings| wings.cooled.take());
        if upright.is_some() {
            self.plan(Link::Finish, now);
        }
        if (level.is_none() && upright.is_none()) || self.never_ends(now) {
            return;
        }
        if let Some(time) = upright {
            self.plan(Link::Legs(Axis::Along, time), now);
            self.plan(Link::Legs(Axis::Aside, time), now);
        }
        if let Some((axis, time)) = level {
            let other = if axis == Axis::Aside {
                Axis::Along
            } else {
                Axis::Aside
            };
            self.plan(Link::Wings(time), now);
            self.plan(Link::Legs(other, time), now);
        }
    }

    /// Counts one more direction that delays the others, and tells whether its level directions lead to each other without an end. That takes some time to find out, so
    /// it only looks whenever the chain is twice as long as the last time. The flight cannot lead on without an end, because it takes no other direction before the others have
    /// answered to its last one (`is_turning` in `constants/aimbeast/flight.json`).
    fn never_ends(&mut self, now: f64) -> bool {
        self.links.count += 1;
        let is_time = self.links.count > 1 && self.links.count.is_power_of_two();
        if let Some(legs) = self.legs.as_ref().filter(|_| is_time) {
            self.links.is_endless |=
                !legs.can_end(Axis::Aside, now) && !legs.can_end(Axis::Along, now);
        }
        self.links.is_endless
    }
}
