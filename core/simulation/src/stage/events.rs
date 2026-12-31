//! Lets the events of a scenario do what they say (`AI_Spawner_Manager` `Execute Event`).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::chain::Task;
use super::{Stage, amount};
use crate::zones::acts::Ask;
use contracts::scenario::profiles::Range;
use logic::beats::ending;
use physics::walls::Rule;

/// What happens in a scenario besides what its bots do by themselves.
#[derive(Debug, Clone, Default)]
pub struct Events {
    /// The events, in their order.
    pub all: Vec<Event>,
    /// Whether only they choose the next bot once the first one is chosen.
    pub is_ruling: bool,
    /// Whether the first bot is that of the list then, and not one that chance chooses.
    pub begins_in_order: bool,
}

/// Something that happens in a scenario.
#[derive(Debug, Clone)]
pub struct Event {
    /// What starts it.
    pub cue: Cue,
    /// The chance that it does something then.
    pub chance: f64,
    /// What it does, one after the other.
    pub feats: Vec<Feat>,
}

/// What starts an event of a scenario.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Cue {
    /// The begin of the run.
    Start,
    /// A timer, again and again. Its time is drawn anew each time.
    Timer(Range),
    /// So many whole seconds that are left.
    Left(f64),
    /// So many kills of the player.
    Kills(f64),
    /// Each kill of the player.
    Kill,
    /// So many bots that are left after one has gone away.
    Bots(f64),
    /// Each miss of the player.
    Miss,
}

/// What an event of a scenario does.
#[derive(Debug, Clone, PartialEq)]
pub enum Feat {
    /// It takes all bots away but those of these kinds.
    Destroy(Vec<usize>),
    /// The next bot is the one after the last one in the list.
    Forward,
    /// The next bot is the one before the last one in the list.
    Back,
    /// Chance chooses another bot.
    Random,
    /// The next bot is this one, if the list has it.
    Choose(i64),
    /// So many bots are there at the same time from now on.
    Count(i64),
    /// The player gets these points.
    Points(f64),
    /// The player loses these points.
    Fine(f64),
    /// The player gets the weapon with this number (`Execute Event` 1249).
    Arm(usize),
}

/// What has just happened in a run.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum News {
    /// So many whole seconds are left.
    Left(f64),
    /// The player has killed so many bots.
    Kills(u32),
    /// A bot has gone away, and so many are left.
    Bots(usize),
    /// The player has missed.
    Miss,
}

impl Cue {
    /// Tells whether some news starts an event.
    pub(super) fn hears(self, news: News) -> bool {
        match (self, news) {
            (Self::Kill, News::Kills(_)) | (Self::Miss, News::Miss) => true,
            (Self::Left(number), News::Left(left)) => number == left,
            (Self::Kills(number), News::Kills(kills)) => number == f64::from(kills),
            (Self::Bots(number), News::Bots(bots)) => number == bots as f64,
            _ => false,
        }
    }
}

impl<'a, R: Rule> Stage<'a, R> {
    /// Returns the events of the scenario. Without any spawn point, the game begins none of them (`Start Spawning AI` 6082 to 6116).
    pub(super) fn events(&self) -> &'a [Event] {
        let customs = self
            .customs
            .filter(|customs| !customs.gates.points.is_empty());
        customs.map_or(&[], |customs| &customs.events.all)
    }

    /// Begins them with the run. The first bot is already chosen then if only they choose the others (`Init Events` 7878).
    pub(super) fn begin(&mut self, now: f64) {
        self.containers.begin(self.changing(), now);
        if self.customs.is_some_and(|customs| customs.events.is_ruling) {
            let first = self.first();
            self.choose(first);
        }
        for (number, event) in self.events().iter().enumerate() {
            match event.cue {
                Cue::Start => self.run(Task::Chance(number), now),
                Cue::Timer(range) => self.timers[number] = now + self.pause(range),
                _ => {}
            }
        }
    }

    /// Returns the kind of the first bot if only events choose the others (`Init Events` L343). If the draw chooses nothing, that is the last answer at this place, also one from the
    /// run before (8046 to 8078).
    fn first(&mut self) -> i64 {
        if self
            .customs
            .is_some_and(|customs| customs.events.begins_in_order)
        {
            0
        } else {
            let last = self.spawner.as_ref().map_or(0, |spawner| spawner.opened);
            let drawn = self.drawn(last);
            if let Some(spawner) = &mut self.spawner {
                spawner.opened = drawn;
            }
            drawn
        }
    }

    /// Draws the time until a timer ends (`Get Event Timer Duration`).
    fn pause(&mut self, range: Range) -> f64 {
        ending(self.delays.span([range.min, range.max]), self.beat)
    }

    /// Lets the timer of the event with a number end (`Event_Timer_1` 8110).
    pub(super) fn tick(&mut self, number: usize, now: f64) {
        let event = &self.events()[number];
        if let Cue::Timer(range) = event.cue {
            self.timers[number] = now + self.pause(range);
        }
        self.run(Task::Chance(number), now);
    }

    /// Lets all events happen that some news starts.
    pub(crate) fn notice(&mut self, news: News, now: f64) {
        self.run(Task::Tell(news), now);
    }

    /// Does what an event says, which has drawn a kind last, but for what takes all bots away.
    pub(super) fn act(&mut self, feat: &Feat, drawn: &mut i64, now: f64) {
        let last = self.bots.kinds.len() as i64 - 1;
        let current = self.spawner.as_ref().map_or(-1, |spawner| spawner.current);
        match feat {
            Feat::Destroy(_) => {}
            Feat::Forward => self.choose(if current == last { 0 } else { current + 1 }),
            Feat::Back => self.choose(if current == 0 { last } else { current - 1 }),
            Feat::Random => {
                let other = self.other([current, last], drawn);
                self.choose(other);
            }
            Feat::Choose(kind) if *kind <= last => self.choose(*kind),
            Feat::Choose(_) => {}
            Feat::Count(count) => self.limit(*count, now),
            Feat::Arm(arm) if !self.is_deserted => self.arm = *arm,
            Feat::Arm(_) => {}
            Feat::Points(points) => self.answer(Ask::Points, *points),
            Feat::Fine(points) => self.answer(Ask::Fine, *points),
        }
    }

    /// Draws a kind by the weights of all of them (`Get Random Weight`). If there are more weights than bots, the number can belong to none. If the draw chooses
    /// nothing, that is the last answer at the same place of the Blueprint.
    fn drawn(&mut self, last: i64) -> i64 {
        let drawn = self.customs.map_or(Some(0), |customs| {
            customs.spawning.lots.draw(&mut self.dice)
        });
        drawn.map_or(last, |drawn| drawn as i64)
    }

    /// Draws the kind of the next bot by the weights (`Spawn AI` 148).
    pub(super) fn drawn_next(&mut self) -> i64 {
        let last = self.spawner.as_ref().map_or(0, |spawner| spawner.drawn);
        let drawn = self.drawn(last);
        if let Some(spawner) = &mut self.spawner {
            spawner.drawn = drawn;
        }
        drawn
    }

    /// Draws another kind than the current one, of which the last one has a number too. If the weights choose that again, each other one is as likely (`Execute Event`
    /// 3964). The event has drawn a kind before, which stays if this draw chooses nothing (4071).
    fn other(&mut self, [current, last]: [i64; 2], before: &mut i64) -> i64 {
        if last < 1 {
            return 0;
        }
        let drawn = self.drawn(*before);
        *before = drawn;
        if drawn != current {
            return drawn;
        }
        let is_listed = current <= last;
        let other = self.dice.pick(last as usize + usize::from(!is_listed)) as i64;
        other + i64::from(is_listed && other >= current)
    }

    /// Lets so many bots be there at the same time. The last ones go away without a death if there are more, and then those that have
    /// been dead for the shortest time. All of them close spawn points as if they died, also the dead ones. New ones take their places when there
    /// are more again. If an empty place of the list of the dead goes away, all of them do (`Array_RemoveItem` at 1701). A number below 0 lets no bot be there, and stays as it is: the next larger one brings as many new bots as the difference to it (`Update Bots Number` L1178 to L1241).
    pub(super) fn limit(&mut self, asked: i64, now: f64) {
        let last = std::mem::replace(&mut self.asked, asked);
        let count = amount(asked);
        let there = self.spawned.len();
        if asked < last {
            for place in count..there {
                self.shut(self.spawned[place], now);
            }
            let first = count.saturating_sub(there);
            for place in first..self.pool.len() {
                if let Some(index) = self.pool[place] {
                    self.shut(index, now);
                }
            }
            (count..there).for_each(|place| self.destroy_one(self.spawned[place]));
            for place in first..self.pool.len() {
                if let Some(index) = self.pool[place] {
                    self.destroy_one(index);
                }
            }
            self.spawned.truncate(count);
            let loses_gaps = self.pool.iter().skip(first).any(Option::is_none);
            self.pool
                .retain(|entry| entry.map_or(!loses_gaps, |index| !self.slots[index].is_out));
        } else {
            self.enlist(amount(asked - last));
        }
        self.most = count;
    }

    /// Takes the bot of a slot out of the world for good. The game destroys it, so it leaves what it touches (0x142d50ceb, 0x142a32e60, 0x142b8140f).
    fn destroy_one(&mut self, index: usize) {
        if let Some(living) = &mut self.slots[index].bot {
            living.actor.leave_all(&mut self.doors);
        }
        self.slots[index].dismiss();
        self.vanish(index);
        self.unmark(index);
    }

    /// Lets some more new bots wait for their first life.
    fn enlist(&mut self, count: usize) {
        let slots = self
            .slots
            .iter_mut()
            .enumerate()
            .filter(|(_, slot)| slot.is_out);
        for (index, slot) in slots.take(count) {
            slot.is_out = false;
            self.pool.extend([Some(index)]);
        }
    }
}
