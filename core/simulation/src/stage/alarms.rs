//! All timers of a run, which its engine keeps in one heap (0x143071620, 0x143078ec0 and 0x143065dc0 in Aimbeast).
//!
//! Each part tells when its timers end, and the heap decides about their order. A timer that is set before the timers of a frame run, or while they do, only comes into
//! the heap after them, and counts from the end of the frame (0x1430794a9 to 0x1430796c3). One that comes again and again goes back into the heap at once, after it
//! has come as often as it has to (0x143079198 to 0x143079464).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::{Slot, Stage};
use crate::SIMULATION;
use crate::arena::timers::{Name, Timers};
use crate::zones::actor::Actor;
use crate::zones::agenda::{ARMED, TIMED, TIMERS, Timer as Own};
use logic::beats::{Since, Timer, lasting};
use logic::{Entry, When};
use physics::walls::Rule;

/// A timer of a run, by what it is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Alarm {
    /// One of a recording that leads the player, with its number.
    Reins(usize),
    /// One that counts how the player moves, with its number.
    Stride(usize),
    /// That of the container with a number.
    Container(usize),
    /// That of the event of the scenario with a number.
    Event(usize),
    /// The delay of the next bot (`Spawn Delay Ended` 7736).
    Delay,
    /// That of the spawner itself.
    Spawner,
    /// That of the look at the time that is left (`UpdateTimer`).
    Look,
    /// That of the spawn point with a number, which opens (`AI_Spawn` 981).
    Gate(usize),
    /// That of the weapon of the bot in the slot with a number (`ShootingTimer` 95857).
    Shot(usize),
    /// That for the health of the bot in the slot with a number (`HealthRegen` 62466).
    Heal(usize),
    /// One of the bot in the slot with a number, or of the dead one there, with its place in [`TIMED`].
    Own(usize, usize),
    /// That of the player's weapon (`Full Auto Timer`).
    Weapon,
}

/// How many kinds of timers there are.
const KINDS: usize = 12;

impl Alarm {
    /// Returns the number of its kind, and its own one within that.
    fn name(self) -> Name {
        match self {
            Self::Reins(number) => [0, number],
            Self::Stride(number) => [1, number],
            Self::Container(number) => [2, number],
            Self::Event(number) => [3, number],
            Self::Delay => [4, 0],
            Self::Spawner => [5, 0],
            Self::Look => [6, 0],
            Self::Gate(number) => [7, number],
            Self::Shot(slot) => [8, slot],
            Self::Heal(slot) => [9, slot],
            Self::Own(slot, number) => [10, slot * TIMERS + number],
            Self::Weapon => [11, 0],
        }
    }

    /// Returns the timer with these numbers.
    fn of([kind, number]: Name) -> Self {
        match kind {
            0 => Self::Reins(number),
            1 => Self::Stride(number),
            2 => Self::Container(number),
            3 => Self::Event(number),
            4 => Self::Delay,
            5 => Self::Spawner,
            6 => Self::Look,
            7 => Self::Gate(number),
            8 => Self::Shot(number),
            9 => Self::Heal(number),
            10 => Self::Own(number / TIMERS, number % TIMERS),
            _ => Self::Weapon,
        }
    }
}

/// The heap of all these timers.
#[derive(Debug, Default)]
pub(super) struct Alarms {
    /// The heap.
    timers: Timers,
    /// When each of them ends, as far as the heap knows, by their kinds and numbers.
    known: [Vec<f64>; KINDS],
    /// What their parts have said about that, before the last digits are gone.
    said: [Vec<f64>; KINDS],
    /// The one that has just come again and again, and goes on with that.
    looping: Option<Name>,
    /// Whether the clock of all timers has moved in this frame.
    has_moved: bool,
}

impl Alarms {
    /// Learns when a timer ends, or that it never does. One with another end was set anew, unless it goes on by itself.
    fn note(&mut self, alarm: Alarm, end: f64) {
        let name = alarm.name();
        let [kind, number] = name;
        let (known, said) = (&mut self.known[kind], &mut self.said[kind]);
        if known.len() <= number {
            known.resize(number + 1, f64::INFINITY);
            said.resize(number + 1, f64::INFINITY);
        }
        if end == said[number] {
            return;
        }
        said[number] = end;
        let end = whole(end);
        if end == known[number] {
            return;
        }
        known[number] = end;
        let when = if self.looping == Some(name) {
            When::Again(end)
        } else {
            When::At(end)
        };
        self.timers.note(Entry { name, when });
    }

    /// Tells whether all timers of a kind, from the one with a number on, end when their parts have said it last. The heap has nothing to learn from them then.
    fn is_said(&self, first: Alarm, ends: impl ExactSizeIterator<Item = f64>) -> bool {
        let [kind, number] = first.name();
        let said = self.said[kind].get(number..number + ends.len());
        said.is_some_and(|said| ends.zip(said).all(|(end, said)| end == *said))
    }

    /// Returns when a timer ends, as far as the heap knows.
    fn end_known(&self, alarm: Alarm) -> f64 {
        let [kind, number] = alarm.name();
        self.known[kind]
            .get(number)
            .copied()
            .unwrap_or(f64::INFINITY)
    }

    /// Takes the first timer out of the heap that has ended before a moment (0x143079108).
    fn next(&mut self, now: f64) -> Option<Alarm> {
        self.timers.next(before(now)).map(Alarm::of)
    }

    /// Notices that a timer has come, and whether it goes on by itself. If its part has not taken it, it is still there in the next frame.
    fn come(&mut self, alarm: Alarm, goes_on: bool, end: f64) {
        let name = alarm.name();
        self.looping = goes_on.then_some(name);
        let [kind, number] = name;
        if whole(end) == self.known[kind][number] {
            self.known[kind][number] = f64::NAN;
            self.said[kind][number] = f64::NAN;
        }
    }
}

/// Returns a time without the last digits, in which sums differ that are the same in the game.
fn whole(time: f64) -> f64 {
    let grain = SIMULATION.stage.grain;
    if time.is_finite() {
        (time / grain).round() * grain
    } else {
        time
    }
}

/// Returns a time that is a bit before another one, so that nothing counts which ends just then.
pub(crate) fn before(time: f64) -> f64 {
    whole(time) - SIMULATION.stage.grain / 2.0
}

/// Returns when a timer ends that counts frames of 32 bits, in the time of the simulation with frames of some seconds.
pub(crate) fn end(timer: &Timer, frame: f64) -> f64 {
    timer
        .end()
        .map_or(f64::INFINITY, |end| end * frame / f64::from(frame as f32))
}

/// Who else has timers in this heap and delays of bots: the weapon of the player, a recording that leads the player, and the weapons of bots.
pub(crate) trait Crew<'a, R: Rule> {
    /// Tells when one of these timers ends, or that it never does.
    fn end(&self, stage: &Stage<'a, R>, alarm: Alarm) -> f64;

    /// Lets the clocks of these timers go on for a frame, before the first of them ends.
    fn pass(&mut self, stage: &mut Stage<'a, R>);

    /// Does what one of these timers does at its end, and tells whether it goes on by itself.
    fn ring(&mut self, stage: &mut Stage<'a, R>, alarm: Alarm, now: f64) -> bool;

    /// Gives the player the weapon at once that an event has chosen.
    fn arm(&mut self, stage: &mut Stage<'a, R>, now: f64);

    /// Hears what any timer has changed.
    fn follow(&mut self, stage: &mut Stage<'a, R>, now: f64);

    /// Tells which delays of the weapon of the bot in a slot wait, and since when.
    fn delayed(&self, slot: usize) -> [Since; ARMED];

    /// Lets a frame pass for these, also if no bot is there, and tells which of them are over.
    fn count_down(&mut self, stage: &Stage<'a, R>, slot: usize) -> [bool; ARMED];

    /// Does what the weapon has waited for with one of these delays.
    fn go_on(&mut self, stage: &mut Stage<'a, R>, slot: usize, delay: usize);

    /// Takes the delays of the weapon in a slot out of their list that a timer of this frame has ended with its bot.
    fn free(&mut self, slot: usize);

    /// Lets the player take the own step of a frame that begins at a moment, after all have moved and before any bot does that.
    fn act(&mut self, stage: &mut Stage<'a, R>, now: f64);
}

/// Nobody, where only bots play.
impl<'a, R: Rule> Crew<'a, R> for () {
    fn end(&self, _: &Stage<'a, R>, _: Alarm) -> f64 {
        f64::INFINITY
    }

    fn pass(&mut self, _: &mut Stage<'a, R>) {}

    fn ring(&mut self, _: &mut Stage<'a, R>, _: Alarm, _: f64) -> bool {
        false
    }

    fn arm(&mut self, _: &mut Stage<'a, R>, _: f64) {}

    fn follow(&mut self, _: &mut Stage<'a, R>, _: f64) {}

    fn delayed(&self, _: usize) -> [Since; ARMED] {
        [None; ARMED]
    }

    fn count_down(&mut self, _: &Stage<'a, R>, _: usize) -> [bool; ARMED] {
        [false; ARMED]
    }

    fn go_on(&mut self, _: &mut Stage<'a, R>, _: usize, _: usize) {}

    fn free(&mut self, _: usize) {}

    fn act(&mut self, _: &mut Stage<'a, R>, _: f64) {}
}

impl<'a, R: Rule> Stage<'a, R> {
    /// Returns when a timer of its own ends.
    fn end(&self, alarm: Alarm) -> f64 {
        let never = f64::INFINITY;
        let spawner = self.spawner.as_ref();
        match alarm {
            Alarm::Stride(number) => self.begun() + self.tally.stride_ends(number, self.beat),
            Alarm::Container(number) => self.containers.rings(number),
            Alarm::Event(number) => self.timers[number],
            Alarm::Delay => spawner.and_then(|spawner| spawner.ready).unwrap_or(never),
            Alarm::Spawner => spawner.map_or(never, |spawner| spawner.next),
            Alarm::Look => self.clock_ends(),
            Alarm::Gate(number) => self.locks[number].opens,
            Alarm::Heal(slot) => self.slots[slot]
                .bot
                .as_ref()
                .map_or(never, |living| living.born + living.vitals.heals),
            Alarm::Own(slot, number) => self.own_ends(slot)[number],
            Alarm::Reins(_) | Alarm::Shot(_) | Alarm::Weapon => never,
        }
    }

    /// Returns when the timers of the bot in a slot end. A dead one only has those that have begun since its death.
    fn own_ends(&self, slot: usize) -> [f64; TIMERS] {
        let slot = &self.slots[slot];
        match (&slot.bot, &slot.ghost) {
            (Some(living), _) => living.actor.ends().map(|end| living.born + end),
            (None, Some(ghost)) => ghost.actor.ends().map(|end| ghost.born + end),
            (None, None) => [f64::INFINITY; TIMERS],
        }
    }

    /// Tells the heap when all timers end, those first that a run begins first (`T_HUD` 6621 to 6822, `AI_Spawner_Manager` 6594 to 6663, AB_M_BOT 72750 to 72778).
    pub(crate) fn hear(&mut self, crew: &impl Crew<'a, R>) {
        let bots = 0..self.slots.len();
        (0..REINS).for_each(|number| self.hear_from(crew, Alarm::Reins(number)));
        (0..STRIDES).for_each(|number| self.hear_from(crew, Alarm::Stride(number)));
        (0..self.containers.count())
            .for_each(|number| self.hear_from(crew, Alarm::Container(number)));
        let events = self.timers.iter().copied();
        if !self.alarms.is_said(Alarm::Event(0), events) {
            (0..self.timers.len()).for_each(|number| self.hear_from(crew, Alarm::Event(number)));
        }
        [Alarm::Delay, Alarm::Spawner, Alarm::Look]
            .into_iter()
            .for_each(|alarm| self.hear_from(crew, alarm));
        let opens = self.locks.iter().map(|lock| lock.opens);
        if !self.alarms.is_said(Alarm::Gate(0), opens) {
            (0..self.locks.len()).for_each(|number| self.hear_from(crew, Alarm::Gate(number)));
        }
        for slot in bots {
            [Alarm::Shot(slot), Alarm::Heal(slot)]
                .into_iter()
                .for_each(|alarm| self.hear_from(crew, alarm));
            self.hear_order(slot);
            self.hear_own(slot);
        }
        self.hear_from(crew, Alarm::Weapon);
        self.alarms.looping = None;
    }

    /// Tells the heap which timers the bot in a slot, or the dead one there, has set for its directions and its place, in the order in which it did that (0x143071907).
    fn hear_order(&mut self, slot: usize) {
        let Self { slots, alarms, .. } = self;
        let Slot { bot, ghost, .. } = &slots[slot];
        if let Some(living) = bot.as_ref().or(ghost.as_ref()) {
            living.actor.take_order(|number, end| {
                alarms.note(Alarm::Own(slot, number), living.born + end);
            });
        }
    }

    /// Tells the heap when the timers of the bot in a slot end, if any of them has changed.
    fn hear_own(&mut self, slot: usize) {
        let ends = self.own_ends(slot);
        if self.alarms.is_said(Alarm::Own(slot, 0), ends.into_iter()) {
            return;
        }
        for (number, end) in ends.into_iter().enumerate() {
            self.alarms.note(Alarm::Own(slot, number), end);
        }
    }

    /// Tells the heap when one of the timers ends.
    fn hear_from(&mut self, crew: &impl Crew<'a, R>, alarm: Alarm) {
        let end = self.end_of(crew, alarm);
        self.alarms.note(alarm, end);
    }

    /// Returns when one of the timers ends, whosever it is.
    fn end_of(&self, crew: &impl Crew<'a, R>, alarm: Alarm) -> f64 {
        match alarm {
            Alarm::Reins(_) | Alarm::Shot(_) | Alarm::Weapon => crew.end(self, alarm),
            _ => self.end(alarm),
        }
    }

    /// Notices that a frame begins, in which no timers have run yet.
    pub(super) fn begin_timers(&mut self) {
        self.alarms.timers.begin();
        self.alarms.has_moved = false;
        for living in self.slots.iter_mut().flat_map(Slot::all) {
            living.actor.begin_frame(self.until - living.born);
        }
    }

    /// Moves the clock of all timers to the end of the frame, before the first of them ends (0x143078f43 to 0x143078f58).
    fn move_clock(&mut self) {
        self.alarms.has_moved = true;
        for living in self.slots.iter_mut().flat_map(Slot::all) {
            living.actor.move_clock();
        }
    }

    /// Tells a bot that has just appeared at a moment which frame it is, and whether the clock of the timers has already moved in that.
    pub(super) fn join_frame(&self, actor: &mut Actor<'a, R>, now: f64) {
        actor.begin_frame(self.until - now);
        if self.alarms.has_moved {
            actor.move_clock();
        }
    }

    /// Lets all timers of a frame end that are over at a moment, in the order of the heap. How often one comes that goes on by itself is decided before it does: the
    /// whole part of how often its time fits into what it is late, in numbers of 32 bits, and once more (0x143079198 to 0x1430791bb).
    pub(super) fn run_timers(&mut self, crew: &mut impl Crew<'a, R>, now: f64) {
        self.move_clock();
        crew.pass(self);
        crew.follow(self, now);
        self.hear(crew);
        while let Some(alarm) = self.alarms.next(now) {
            let end = self.alarms.end_known(alarm);
            self.come(crew, alarm, now);
            let rate = whole(self.end_of(crew, alarm)) - end;
            let late = whole(now) - end;
            let more = if rate.is_finite() && rate > 0.0 {
                f64::from((late / rate) as f32).trunc()
            } else {
                0.0
            };
            while self
                .alarms
                .timers
                .repeats(end + more * rate + SIMULATION.stage.grain / 2.0)
            {
                self.come(crew, alarm, now);
            }
        }
        self.alarms.timers.settle();
        self.hear(crew);
    }

    /// Lets one of the timers come, and tells the heap what that has done with all of them.
    fn come(&mut self, crew: &mut impl Crew<'a, R>, alarm: Alarm, now: f64) {
        let goes_on = match alarm {
            Alarm::Reins(_) | Alarm::Shot(_) | Alarm::Weapon => crew.ring(self, alarm, now),
            _ => self.ring(crew, alarm, now),
        };
        crew.follow(self, now);
        let end = self.end_of(crew, alarm);
        self.alarms.come(alarm, goes_on, end);
        self.hear(crew);
    }

    /// Does what a timer of its own does at its end, and tells whether that goes on by itself.
    fn ring(&mut self, crew: &mut impl Crew<'a, R>, alarm: Alarm, now: f64) -> bool {
        match alarm {
            Alarm::Stride(number) => return self.ring_stride(number),
            Alarm::Container(number) => {
                self.containers
                    .tick(self.changing(), number, now, &mut self.dice);
                return true;
            }
            Alarm::Heal(slot) => return self.heal(slot, now),
            Alarm::Spawner => {
                if let Some(spawner) = &mut self.spawner {
                    spawner.next += lasting(SIMULATION.stage.timer, self.beat);
                }
                self.beat_once(now);
                return true;
            }
            Alarm::Delay => {
                if let Some(spawner) = &mut self.spawner {
                    spawner.ready = None;
                    spawner.has_waited = true;
                }
                self.place(now);
            }
            Alarm::Event(number) => self.attend(crew, now, |stage| stage.tick(number, now)),
            Alarm::Look => {
                self.attend(crew, now, Self::tell_clock);
                self.look_at_end();
            }
            Alarm::Gate(number) => self.locks[number].open(),
            Alarm::Own(slot, number) => return self.ring_own(crew, [slot, number], now),
            Alarm::Reins(_) | Alarm::Shot(_) | Alarm::Weapon => {}
        }
        false
    }

    /// Lets a timer of the bot in a slot come, or of the dead one there, and tells whether that goes on by itself.
    fn ring_own(
        &mut self,
        crew: &mut impl Crew<'a, R>,
        [index, number]: [usize; 2],
        now: f64,
    ) -> bool {
        if matches!(TIMED[number], Own::Burst(_)) {
            self.renew_targets(index);
        }
        let slot = &mut self.slots[index];
        let is_dead = slot.bot.is_none();
        let goes_on = match (&mut slot.bot, &mut slot.ghost) {
            (Some(living), _) => living.actor.ring(number, now - living.born),
            (None, Some(ghost)) => match TIMED[number] {
                Own::Act(number) => {
                    ghost.actor.ring_dead(number, now - ghost.born);
                    false
                }
                _ => ghost.actor.ring(number, now - ghost.born),
            },
            (None, None) => false,
        };
        if let Own::Act(number) = TIMED[number] {
            self.attend(crew, now, |stage| stage.serve(index, number, now));
        }
        if is_dead {
            self.attend(crew, now, |stage| stage.settle_dead(index, now));
        } else if self.slots[index].bot.is_some() {
            self.attend(crew, now, |stage| stage.settle(index, now));
        }
        goes_on
    }
}

/// How many timers a recording has.
pub(crate) const REINS: usize = 5;

/// How many timers count how the player moves.
pub(super) const STRIDES: usize = 4;

#[cfg(test)]
mod tests;
