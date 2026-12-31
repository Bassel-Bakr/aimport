//! Lets bots appear one after the other by the timer of a game (`AI_Spawner_Manager`).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::alarms::Crew;
use super::customs::Spawning;
use super::fields::Came;
use super::gates::Entrance;
use super::{Living, Shell, Stage, Vitals};
use crate::SIMULATION;
use crate::zones::acts::Ask;
use crate::zones::agenda::Told;
use contracts::scenario::Order;
use contracts::scenario::profiles::Range;
use logic::beats::{ending, lasting};
use physics::walls::Rule;

/// What the timer that lets bots appear knows.
#[derive(Debug)]
pub(super) struct Spawner<'a> {
    /// Its rules.
    rules: &'a Spawning,
    /// When the timer runs next.
    pub(super) next: f64,
    /// Whether it tries once more when the next delays end, because a bot has gone away.
    again: bool,
    /// Whether the next bot is chosen.
    is_chosen: bool,
    /// The kind that was chosen last, or -1 before the first one. The list may not have it if an event chose it.
    pub(super) current: i64,
    /// The kind that chance chose last for a new bot (`Spawn AI` 148).
    pub(super) drawn: i64,
    /// The one that chance chose last for the first bot, if only events choose the others (`Init Events` 8046).
    pub(super) opened: i64,
    /// Whether only events choose the next bot.
    is_led: bool,
    /// Whether the events of the scenario have begun.
    has_begun: bool,
    /// How many bots have been chosen.
    count: usize,
    /// Whether the list for the first round is there. To fill it takes a try of its own (`Spawn AI` 1968 to 2331).
    has_round: bool,
    /// When the time before the next bot ends, while it waits for that.
    pub(super) ready: Option<f64>,
    /// Whether the next bot has waited for its time.
    pub(super) has_waited: bool,
    /// Whether the next bot does not wait.
    skips: bool,
    /// Whether bots appear until none is missing.
    is_open: bool,
}

impl<'a> Spawner<'a> {
    /// Begins a run with frames of some seconds (`Start Spawning AI`).
    pub(super) fn new(rules: &'a Spawning, is_led: bool, beat: f64) -> Self {
        Self {
            rules,
            next: lasting(SIMULATION.stage.timer, beat),
            again: false,
            is_chosen: false,
            current: -1,
            drawn: 0,
            opened: 0,
            is_led,
            has_begun: false,
            count: 0,
            has_round: false,
            ready: None,
            has_waited: false,
            skips: rules.skips_first,
            is_open: false,
        }
    }

    /// Begins the next run at a moment. The last answers of chance stay, and so does the try that is still to come because the last bots have just gone away: its delay ends after the
    /// timer has begun again (`Start Spawning AI` 5971 to 6663, `OnBotDisabled` 7823).
    pub(super) fn begin_anew(self, now: f64, beat: f64) -> Self {
        let fresh = Self::new(self.rules, self.is_led, beat);
        Self {
            next: now + fresh.next,
            again: self.again,
            drawn: self.drawn,
            opened: self.opened,
            ..fresh
        }
    }

    /// Notices that a bot has gone away. Another one before the next try changes nothing (`OnBotDisabled` 10413 and `Delay` 0x142a14cf0).
    pub(super) fn miss(&mut self) {
        self.again = true;
    }

    /// Tells whether it tries once more because a bot has gone away. The spawner never ticks (0x1411cf81a), so its delays end after all characters have
    /// moved and before the first timer, also one that has begun in the same frame (0x142d604c9 and 0x142d60503). It does not once its timer has stopped (15).
    fn recalls(&mut self) -> bool {
        std::mem::take(&mut self.again) && self.runs()
    }

    /// Stops the timers, so that no bot appears any more (`Stop AI Spawner`).
    pub(super) fn stop(&mut self) {
        (self.next, self.ready) = (f64::INFINITY, None);
    }

    /// Tells whether its timer runs, without which no bot appears (`Spawn AI` 3444).
    fn runs(&self) -> bool {
        self.next < f64::INFINITY
    }

    /// Tells whether bots appear if some of them are there (`Spawn AI` 5949).
    fn opens(&mut self, there: usize, all: usize) -> bool {
        let Some(most) = self.rules.threshold else {
            return there < all;
        };
        if there >= all {
            self.is_open = false;
        } else if there as f64 <= most {
            self.is_open = true;
        }
        self.is_open
    }

    /// Returns the time that the next bot has to wait first, if it does.
    fn waits(&self) -> Option<Range> {
        let is_free = self.rules.is_instant || self.has_waited || self.skips;
        self.rules.delay.filter(|_| !is_free)
    }
}

impl<'a, R: Rule> Stage<'a, R> {
    /// Begins the run of the spawner, or lets its delays end, before the timers of a frame.
    pub(super) fn spawn(&mut self, now: f64) {
        if self
            .spawner
            .as_ref()
            .is_some_and(|spawner| !spawner.has_begun)
        {
            if let Some(spawner) = &mut self.spawner {
                spawner.has_begun = true;
            }
            self.begin(now);
        }
        if self.spawner.as_mut().is_some_and(Spawner::recalls) {
            self.beat_once(now);
        }
    }

    /// Lets the bots that timers have let appear take the steps that they still take in the same frame. Two groups of steps come after the timers, and
    /// what these switch on is among them (0x142d60503, then 0x142d60613 and 0x142d60644, and 0x1430762bb).
    pub(super) fn arise(&mut self, now: f64, crew: &mut impl Crew<'a, R>) {
        for index in 0..self.slots.len() {
            self.free(index, crew);
            let steps = self.slots[index]
                .bot
                .as_mut()
                .and_then(|living| living.steps.take());
            if let Some(steps) = steps {
                self.take_steps(index, steps, now, crew);
            }
        }
    }

    /// Takes the delays out of their list that a bot was waiting for when a timer of this frame ended its life. Those of the same kind that have been asked for since
    /// then have never begun (0x142a14d55).
    fn free(&mut self, index: usize, crew: &mut impl Crew<'a, R>) {
        crew.free(index);
        let slot = &mut self.slots[index];
        let Some(stuck) = slot.stuck.take() else {
            return;
        };
        if let Some(living) = &mut slot.bot {
            living.actor.lose_delays(stuck);
            let [.., life, hurt] = Told::apart(stuck).others;
            living.vitals.halt([life, hurt]);
        } else if let Some(ghost) = &mut slot.ghost {
            ghost.actor.lose_delays(stuck);
        }
    }

    /// Lets a bot that has just appeared take these steps. Only one of its own takes time off its delays (0x142a4d170).
    fn take_steps(
        &mut self,
        index: usize,
        steps: [bool; 2],
        now: f64,
        crew: &mut impl Crew<'a, R>,
    ) {
        let [_, ticks] = steps;
        let counts = ticks && !self.slots[index].has_passed;
        let delays = if counts {
            self.count_down(index, crew)
        } else {
            (self.others(index, crew), Default::default())
        };
        let Some(living) = &mut self.slots[index].bot else {
            return;
        };
        let others = self
            .blockers
            .iter()
            .enumerate()
            .filter(|(other, _)| *other != index);
        living
            .actor
            .meet(others.filter_map(|(_, blocker)| *blocker));
        living.actor.arise(steps, delays, counts);
        if ticks {
            self.end_delays(index, now, crew);
        }
        if let Some(living) = &mut self.slots[index].bot {
            living.actor.end_arising(ticks);
        }
    }

    /// Makes a kind the next bot (`Execute Event` 3866).
    pub(super) fn choose(&mut self, kind: i64) {
        if let Some(spawner) = &mut self.spawner {
            spawner.current = kind;
            spawner.is_chosen = true;
        }
    }

    /// Returns how many bots are there.
    pub(super) fn there(&self) -> usize {
        self.spawned.len()
    }

    /// Runs the timer once. Without delays, it tries several times: after each try, it compares how many there have been with how many bots are
    /// missing now. So about half of them appear at once (`Spawn AI` 1267 to 1963).
    pub(super) fn beat_once(&mut self, now: f64) {
        let all = self.most;
        let there = self.there();
        let Some(spawner) = &mut self.spawner else {
            return;
        };
        if !spawner.opens(there, all) {
            return;
        }
        if !spawner.rules.is_instant {
            self.attempt(now);
            return;
        }
        let mut number = 1;
        while number <= all.saturating_sub(self.there()) {
            self.attempt(now);
            number += 1;
        }
    }

    /// Stops the spawner and the events of the scenario, which only hear about bots that go away then (`Stop AI Spawner`).
    pub(super) fn stop_spawning(&mut self) {
        self.timers.fill(f64::INFINITY);
        if let Some(spawner) = &mut self.spawner {
            spawner.stop();
        }
    }

    /// Chooses the next bot if there is none, and lets it appear or wait first. Only one waits at a time. In rounds, it also chooses if only events
    /// should, because the game asks for the rounds first (`Spawn AI` L85 to L89). With more weights than bots, some of these are left after the first round, so no other one begins
    /// and the run does not end. The game finds no bot in its empty list then, and has the number -1 for that (2453 to 2702).
    fn attempt(&mut self, now: f64) {
        let kinds = self.bots.kinds.len();
        let Some(spawner) = &mut self.spawner else {
            return;
        };
        let has_rounds = self.bots.order == Order::Rounds;
        if !spawner.is_chosen && (has_rounds || !spawner.is_led) {
            if has_rounds && !spawner.has_round {
                spawner.has_round = true;
                return;
            }
            if has_rounds && spawner.rules.weights > kinds && spawner.count >= kinds {
                self.choose(-1);
                return self.attempt(now);
            }
            let is_over = spawner.count > 0 && spawner.count.is_multiple_of(kinds);
            if spawner.rules.ends_round && is_over {
                self.stop_spawning();
                self.answer(Ask::End, 0.0);
                return;
            }
            spawner.count += 1;
            let last = kinds as i64 - 1;
            let next = match self.bots.order {
                Order::InTurn if spawner.current == last => 0,
                Order::InTurn => spawner.current + 1,
                Order::Random => self.drawn_next(),
                Order::Fixed | Order::Rounds => self.choice.next(0, &mut self.dice) as i64,
            };
            self.choose(next);
        }
        let Some(spawner) = &mut self.spawner else {
            return;
        };
        if spawner.ready.is_some() {
            return;
        }
        if let Some(Range { min, max }) = spawner.waits() {
            let time = self.delays.span([min, max.max(min)]);
            spawner.ready = Some(now + ending(time, self.beat));
            return;
        }
        self.place(now);
    }

    /// Lets the chosen bot appear at the next spawn point, or tries again later (`Spawn AI` 3296). The point comes first, also for a number that
    /// belongs to no bot, and only if nobody is there does chance take a bot from the pool (`Spawn Bot From Pool` L1121). An empty place there lets nobody appear in this try. Such a number lets that one appear
    /// without a file.
    pub(super) fn place(&mut self, now: f64) {
        let current = self.spawner.as_ref().map(|spawner| spawner.current);
        let kind = current.and_then(|kind| usize::try_from(kind).ok());
        let kind = kind.filter(|kind| *kind < self.bots.kinds.len());
        let gate = self.next_gate(current.unwrap_or(-1), kind, now);
        let Some(gate) = gate.filter(|gate| !self.is_taken(*gate)) else {
            return;
        };
        if !self.spawner.as_ref().is_some_and(Spawner::runs) {
            return;
        }
        let number = self.dice.pick(self.pool.len());
        let Some(index) = self.pool.get(number).copied().flatten() else {
            return;
        };
        let slot = &mut self.slots[index];
        slot.husk = None;
        let last = slot.bot.as_ref().or(slot.ghost.as_ref());
        let is_empty = kind.is_none();
        let Some(kind) = kind.or(last.map(|last| last.kind)) else {
            if self.come_empty(index, gate, now) {
                self.end_try();
            }
            return;
        };
        self.hand_over(index, now);
        let file = (!is_empty).then_some(kind);
        let is_new = self.slots[index].bulk.begin(file);
        let entrance = match self.entrance(index, kind, is_empty) {
            Ok(entrance) => entrance,
            Err(build) => return self.strand(index, gate, (file, build), now),
        };
        self.leave_life(index, now);
        if let Some(carried) = self.slots[index].carried.as_mut().filter(|_| is_empty) {
            carried.kind = kind;
        }
        let Entrance { area, step, .. } = entrance;
        let Some(mut living) = self.arrive(index, kind, entrance, now) else {
            return;
        };
        if is_empty {
            self.empty(index, &mut living);
        }
        living.actor.is_solid = self.slots[index].bulk.is_solid;
        if is_new {
            self.slots[index].bulk.switch = self.bots.kinds[kind]
                .profile
                .as_ref()
                .is_some_and(|bot| bot.value.blocks);
        }
        let height = living.actor.middle().z - area.position.z - step.z;
        living.vitals.is_low = self.begins_low(kind, height);
        let last = self.slots[index].carried.as_ref();
        living.steps = Some(last.map_or([true; 2], |last| last.steps(self.turn.0)));
        let slot = &mut self.slots[index];
        slot.ghost
            .iter()
            .for_each(|ghost| living.actor.look_on(&ghost.actor));
        (slot.last, slot.was_low) = (living.number, living.vitals.is_low);
        slot.shell = living.shell;
        slot.bot = Some(living);
        slot.gate = Some(gate);
        slot.ghost = None;
        self.blockers[index] = slot.blocker();
        self.spawned.extend([index]);
        self.pool.retain(|other| *other != Some(index));
        self.rise(index, now);
        self.cross(index, Came::Appears, now);
        self.close_behind(index, gate, now);
        self.end_try();
    }

    /// Lets a bot live without a file. If its last life had one, it goes on as that has left it. Otherwise the game begins that life as usual, with all settings that the
    /// bot still knows, and with the body that it has read last (AB_M_BOT `Respawn Bot At Location & Initiate` 661 to 2054).
    fn empty(&self, index: usize, living: &mut Living<'a, R>) {
        let slot = &self.slots[index];
        living.shell = Shell {
            is_blank: true,
            is_hidden: slot.shell.is_hidden || !slot.shell.is_blank,
            ..slot.shell
        };
        if let Some(guise) = slot.shell.guise.and_then(|kind| self.roles[kind].as_ref()) {
            living.actor.dress_as(guise, None, 0.0);
        }
        let last = slot.ghost.as_ref().filter(|_| !slot.shell.is_blank);
        if let Some((last, carried)) = last.zip(slot.carried.as_ref()) {
            living.actor.hollow(&last.actor, carried);
            living.vitals = Vitals::new(None, self.beat);
        }
    }

    /// Lets the spawner choose the next bot, because this one has appeared (`Spawn AI` 3879 to 4176).
    fn end_try(&mut self) {
        if let Some(spawner) = &mut self.spawner {
            spawner.is_chosen = false;
            spawner.has_waited = false;
            spawner.skips = false;
        }
    }
}
