//! Lets the health of bots grow in steps and their lives end in time, and does what their events ask for.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::Stage;
use super::chain::Task;
use super::customs::Custom;
use super::tally::rounded;
use crate::SIMULATION;
use crate::zones::acts::{Ask, Cue};
use crate::zones::carried::Carried;
use logic::beats::{Delay, Since, ending};
use physics::walls::Rule;

/// Returns the number with which a bot asks for something. Points are whole, and their sign counts for nothing (AB_M_BOT `Update Points`).
pub(super) fn asked(ask: Ask, power: f64) -> f64 {
    match ask {
        Ask::Points | Ask::Fine => rounded(power).abs(),
        _ => power,
    }
}

/// The times of the health of a bot in one of its lives.
#[derive(Debug, Clone, Copy)]
pub(super) struct Vitals {
    /// When the timer for the next step of its health ends, since it appeared.
    pub(super) heals: f64,
    /// The delay in which the last hit keeps the steps away.
    hurts: Delay,
    /// The delay after which its life ends.
    ends: Delay,
    /// Whether its target began at the ground.
    pub(super) is_low: bool,
}

impl Vitals {
    /// Begins a life in a game with frames of some seconds (AB_M_BOT `InitializeBot` 72674).
    pub(super) fn new(custom: Option<&Custom>, beat: f64) -> Self {
        let heals = custom.and_then(|custom| custom.heals);
        let mut ends = Delay::default();
        if let Some(life) = custom.and_then(|custom| custom.life) {
            ends.begin(life);
        }
        Self {
            heals: heals.map_or(f64::INFINITY, |heals| ending(heals.interval, beat)),
            hurts: Delay::default(),
            ends,
            is_low: true,
        }
    }

    /// Notices a hit that takes health away (AB_M_BOT `ReceiveAnyDamage` 47958, 48044).
    pub(super) fn hurt(&mut self) {
        self.hurts.begin_anew(SIMULATION.stage.hurt);
    }

    /// Tells whether the delay of its life waits (AB_M_BOT `StartLifetime` 62689), and that after a hit, and since when.
    pub(super) fn delayed(&self) -> [Since; 2] {
        [self.ends.since(), self.hurts.since()]
    }

    /// Forgets some of these delays, as if they had never begun.
    pub(super) fn halt(&mut self, [life, hurt]: [bool; 2]) {
        if life {
            self.ends = Delay::default();
        }
        if hurt {
            self.hurts = Delay::default();
        }
    }

    /// Lets a frame pass for these delays, and tells which of them are over.
    pub(super) fn count_down(&mut self, frame: f64) -> [bool; 2] {
        [self.ends.pass(frame), self.hurts.pass(frame)]
    }

    /// Returns the health that it gets at a moment, at which the timer for that has ended, and whether that goes on by itself. A step while it is hurt is left out, and only one that is not sets the timer
    /// anew (AB_M_BOT `HealthRegen` 62466).
    fn gain(&mut self, custom: &Custom, (now, beat): (f64, f64)) -> (f64, bool) {
        let Some(heals) = custom.heals else {
            return (0.0, false);
        };
        if self.hurts.waits() {
            self.heals += ending(heals.interval, beat);
            return (0.0, true);
        }
        self.heals = now + ending(heals.interval, beat);
        (heals.amount, false)
    }
}

impl<'a, R: Rule> Stage<'a, R> {
    /// Returns what the rules of the game say about a kind of bot.
    pub(crate) fn custom(&self, kind: usize) -> Option<&'a Custom> {
        self.customs?.bots.get(kind)
    }

    /// Lets a step of the health of a bot come, because the timer for that has ended, and tells whether that goes on by itself.
    pub(super) fn heal(&mut self, index: usize, now: f64) -> bool {
        let Some(living) = &mut self.slots[index].bot else {
            return false;
        };
        let customs = self
            .customs
            .and_then(|customs| customs.bots.get(living.kind));
        let (gain, goes_on) = customs.map_or((0.0, false), |custom| {
            living.vitals.gain(custom, (now - living.born, self.beat))
        });
        if living.actor.is_hurt() {
            living.actor.mend(gain);
        }
        goes_on
    }

    /// Does what the events of a bot have asked for at the end of a frame. A dead one can still have a timer of its events.
    pub(super) fn go_on(&mut self, index: usize, now: f64) {
        let slot = &mut self.slots[index];
        if let Some(ghost) = &mut slot.ghost {
            ghost.actor.stir(now - ghost.born);
        }
        if slot.bot.is_some() {
            self.settle(index, now);
        }
    }

    /// Does what the events of a bot have asked for, and tells whether that has ended its life.
    pub(super) fn settle(&mut self, index: usize, now: f64) -> bool {
        let lives = self.slots[index].bot.is_some();
        self.run(Task::Grant(index), now);
        lives && self.slots[index].bot.is_none()
    }

    /// Does what a bot or a dead one has asked for because the timer of its event with a number has ended.
    pub(super) fn serve(&mut self, index: usize, number: usize, now: f64) {
        self.run(Task::Serve(index, number), now);
    }

    /// Lets a bot go away without a kill, after its events for that. If one of these takes it away already, it goes away twice (AB_M_BOT 6600 to 6650 and
    /// 51222 to 51241).
    pub(super) fn despawn(&mut self, index: usize, now: f64) {
        let Some(living) = &mut self.slots[index].bot else {
            return;
        };
        living.actor.part(Cue::Despawn, now - living.born);
        self.run_both([Task::Die(index), Task::Grant(index)], now);
    }

    /// Takes a bot away that died, and decides when the next one appears.
    pub(super) fn remove(&mut self, index: usize, now: f64) {
        if self.slots[index].bot.is_some() {
            self.run(Task::Die(index), now);
        }
    }

    /// Ends the life of a dead bot once more: it closes spawn points again, its events for that come again, and it is in the pool once more, so that chance
    /// finds it more often there (AB_M_BOT `Disable Bot`, `OnBotDisabled` 10413).
    pub(super) fn die_again(&mut self, index: usize, now: f64) {
        self.run(Task::Die(index), now);
    }

    /// Does what the events of a dead bot have asked for without a timer.
    pub(super) fn settle_dead(&mut self, index: usize, now: f64) {
        self.run(Task::Grant(index), now);
    }

    /// Lets a dead bot end all that waits, and notes what its next life takes over, unless it has died before.
    pub(super) fn depart(&mut self, index: usize, now: f64) {
        let slot = &mut self.slots[index];
        let Some(ghost) = &mut slot.ghost else {
            return;
        };
        ghost.actor.depart(now - ghost.born);
        if slot.carried.is_none() {
            let kind = if ghost.shell.is_blank {
                usize::MAX
            } else {
                ghost.kind
            };
            slot.carried = ghost.actor.carried(kind, [now - ghost.born, now]);
            slot.carried
                .iter_mut()
                .for_each(|carried| carried.frame = self.turn);
        }
    }

    /// Tells its next life how a dead bot is now. What has begun since its death is over by then, or goes on.
    pub(super) fn hand_over(&mut self, index: usize, now: f64) {
        let slot = &mut self.slots[index];
        if let (Some(ghost), Some(carried)) = (&slot.ghost, &mut slot.carried) {
            let next = ghost.actor.carried(carried.kind, [now - ghost.born, now]);
            *carried = next.map_or_else(
                || carried.clone(),
                |next| Carried {
                    frame: carried.frame,
                    ..next
                },
            );
        }
    }

    /// Forgets a dead bot if nothing brings it back.
    pub(super) fn clear(&mut self, index: usize, now: f64) {
        if self.spawner.is_none() || self.slots[index].is_out {
            self.hand_over(index, now);
            self.slots[index].ghost = None;
        }
    }
}

#[cfg(test)]
mod tests;
