//! What comes of a bot that goes away or of the end of a run (docs/app.md). One can lead to the other again and again: the events for a death can end the run, which puts
//! bots back into the pool, whose events come then too. In the game, these are calls inside of calls.
//!
//! Here, what is still to be done is in a list, and what was added last is done first. So the order is that of the calls, but nothing lies on the stack of the program.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::Stage;
use super::events::{Feat, News};
use super::vitals::asked;
use crate::zones::acts::{Ask, Wish};
use physics::walls::Rule;

/// Something that is still to be done. The numbers are those of slots, if nothing else is said.
#[derive(Debug, Clone, Copy)]
pub(super) enum Task {
    /// Does what a bot or a dead one has asked for, one thing after the other.
    Grant(usize),
    /// Does what a bot or a dead one has asked for because the timer of its event with a number has ended.
    Serve(usize, usize),
    /// Lets that timer go on after it has ended the life.
    Wind(usize, usize),
    /// Closes spawn points, and ends the life of a bot, or once more that of a dead one.
    Die(usize),
    /// Does the same without closing any spawn point (AB_M_BOT `Disable Bot` 395).
    Disable(usize),
    /// Lets a dead bot end all that waits, and then everybody hear of its death.
    Bury(usize),
    /// Lets the events of a dead bot come after the last one, which the game has bound before the spawner or after it.
    Mourn(usize, (u32, usize), bool),
    /// Puts a dead bot into the pool.
    Pool(usize),
    /// Lets the spawner try once more.
    Miss,
    /// Forgets a dead bot if nothing brings it back.
    Clear(usize),
    /// Tells everybody some news.
    Tell(News),
    /// Lets the events of the scenario happen that these start, from the one with a number on.
    Notice(News, usize),
    /// Lets the event of the scenario with a number happen by its chance.
    Chance(usize),
    /// Does what the event with a number says, from a place of its list on. The last number is the kind that chance has drawn last for that event, which all that it does
    /// shares (`Execute Event` 158 to 1117 and 4071).
    Happen(usize, usize, i64),
    /// Takes the bots away that the event with a number does not spare at a place of its list. They are in the list of the doomed from the first to the second number, and
    /// the third one is next.
    Destroy([usize; 2], [usize; 3]),
    /// Ends the run.
    End,
    /// Puts the bots back into the pool from a place of their list on, inside of so many others that go away.
    Reset(usize, usize),
    /// Puts whoever is at a place of that list now into the pool too, or nobody.
    Keep(usize),
    /// Reckons the score.
    Reckon,
}

/// How many kinds of these there are. No bot has more than one of each waiting if it goes away once, so this is how many places a run needs for each of them. Only bots
/// that die again and again need more.
pub(super) const TASKS: usize = 19;

impl<'a, R: Rule> Stage<'a, R> {
    /// Does something at a moment, with all that comes of it.
    pub(super) fn run(&mut self, task: Task, now: f64) {
        self.run_both([task], now);
    }

    /// Does several things one after the other, the last one first, each with all that comes of it.
    pub(super) fn run_both<const COUNT: usize>(&mut self, tasks: [Task; COUNT], now: f64) {
        let first = self.todo.len();
        self.todo.extend(tasks.map(|task| (task, now)));
        while self.todo.len() > first {
            if let Some((task, now)) = self.todo.pop() {
                self.go_through(task, now);
            }
        }
    }

    /// Notes something that comes next. What is noted last is done first.
    fn plan(&mut self, task: Task, now: f64) {
        self.todo.extend([(task, now)]);
    }

    /// Does the next part of something, and notes what comes of it and what is left.
    fn go_through(&mut self, task: Task, now: f64) {
        match task {
            Task::Grant(index) => self.grant(index, now),
            Task::Serve(index, number) => self.serve_one(index, number, now),
            Task::Wind(index, number) => {
                if let Some(ghost) = &mut self.slots[index].ghost {
                    ghost.actor.wind(number, now - ghost.born);
                }
            }
            Task::Die(index) => {
                self.shut(index, now);
                self.disable(index, now);
            }
            Task::Disable(index) => self.disable(index, now),
            Task::Bury(index) => self.bury(index, now),
            Task::Mourn(index, last, is_early) => self.mourn(index, last, is_early, now),
            Task::Pool(index) => self.pool_again(index, now),
            Task::Miss => self.spawner.iter_mut().for_each(|spawner| spawner.miss()),
            Task::Clear(index) => self.clear(index, now),
            Task::Tell(news) => self.tell_all(news, now),
            Task::Notice(news, first) => self.notice_from(news, first, now),
            Task::Chance(number) => {
                if self.dice.chance(self.events()[number].chance) {
                    self.plan(Task::Happen(number, 0, 0), now);
                }
            }
            Task::Happen(number, place, drawn) => self.happen([number, place], drawn, now),
            Task::Destroy(feat, places) => self.destroy(feat, places, now),
            Task::End => self.end_session(now),
            Task::Reset(place, outer) => self.reset_pool(place, outer, now),
            Task::Keep(place) => self.keep(place),
            Task::Reckon => self.reckon(),
        }
    }

    /// Does the next thing that a bot or a dead one has asked for. What has led to all of that still comes to each of its events if one of them has ended its life, because the
    /// game goes through a copy of their list (0x140873730).
    fn grant(&mut self, index: usize, now: f64) {
        let slot = &mut self.slots[index];
        let living = slot.bot.as_mut().or(slot.ghost.as_mut());
        let wish = living.and_then(|living| living.actor.asked());
        slot.is_granting = wish.is_some();
        let Some(wish) = wish else {
            return;
        };
        self.plan(Task::Grant(index), now);
        if self.fulfil(index, wish, now) {
            self.plan(Task::Die(index), now);
        }
    }

    /// Does what the timer of an event wants. If that ends the life, the game sets the timer again after all of it, so that it runs on in the dead bot (AB_M_BOT 95747,
    /// then 88667).
    fn serve_one(&mut self, index: usize, number: usize, now: f64) {
        let slot = &mut self.slots[index];
        let living = slot.bot.as_mut().or(slot.ghost.as_mut());
        let wish = living.and_then(|living| living.actor.rung(number));
        if wish.is_some_and(|wish| self.fulfil(index, wish, now)) {
            self.plan(Task::Wind(index, number), now);
            self.plan(Task::Die(index), now);
        }
    }

    /// Does what a bot or a dead one has asked for at once, and tells whether that ends its life. The run hears about all that is not for the bot itself.
    fn fulfil(&mut self, index: usize, Wish { ask, power, .. }: Wish, now: f64) -> bool {
        let slot = &mut self.slots[index];
        match ask {
            Ask::Vanish => return true,
            Ask::Mend => {
                let living = slot.bot.as_mut().or(slot.ghost.as_mut());
                return living
                    .is_some_and(|living| living.actor.is_mortal() && living.actor.mend(power));
            }
            Ask::Hurt => self.blows.extend([(index, power)]),
            Ask::Bonus | Ask::Penalty | Ask::End | Ask::Points | Ask::Fine => {
                if self.asks_end(ask, asked(ask, power)) {
                    self.plan(Task::End, now);
                }
            }
        }
        false
    }

    /// Ends the life of a bot, or once more that of a dead one. One that has never had a file has nothing that could end, but the spawner hears of it too (`Spawn AI` 3724 in
    /// `AI_Spawner_Manager`, `Disable Bot` 1510 in `AB_M_BOT`).
    fn disable(&mut self, index: usize, now: f64) {
        if self.slots[index].husk.take().is_some() {
            return self.plan(Task::Pool(index), now);
        }
        self.take_away(index, now);
        self.plan(Task::Clear(index), now);
        if self.slots[index].ghost.is_some() {
            self.plan(Task::Bury(index), now);
        }
    }

    /// Lets a dead bot end all that waits, after what it has still asked for, if nobody goes through that already. Then its events for that come in the order in which the game has bound them, and so does the spawner, which puts it into the pool.
    /// One of these events can end its life once more, and then all of that comes before the next one does (AB_M_BOT `Disable Bot` 1510, `OnBotDisabled` 10413,
    /// 0x140873730).
    fn bury(&mut self, index: usize, now: f64) {
        let slot = &mut self.slots[index];
        let ghost = slot.ghost.as_mut().filter(|_| !slot.is_granting);
        if let Some(wish) = ghost.and_then(|ghost| ghost.actor.asked()) {
            self.plan(Task::Bury(index), now);
            self.fulfil(index, wish, now);
            return;
        }
        self.depart(index, now);
        self.plan(Task::Mourn(index, (0, 0), false), now);
        self.plan(Task::Pool(index), now);
        self.plan(Task::Mourn(index, (0, 0), true), now);
    }

    /// Lets the next event of a dead bot come, which can end its life once more.
    fn mourn(&mut self, index: usize, last: (u32, usize), is_early: bool, now: f64) {
        let Some(ghost) = &mut self.slots[index].ghost else {
            return;
        };
        let Some(next) = ghost.actor.mourner(last, is_early) else {
            return;
        };
        let wish = ghost.actor.mourn(next, now - ghost.born);
        self.plan(Task::Mourn(index, next, is_early), now);
        let is_fatal = wish.is_some_and(|wish| self.fulfil(index, wish, now));
        let ghost = self.slots[index].ghost.as_mut().filter(|_| is_fatal);
        if ghost.is_some_and(|ghost| ghost.actor.dies_again(next)) {
            self.shut(index, now);
            self.plan(Task::Bury(index), now);
        }
    }

    /// Puts a bot that has gone away into the pool, tells the events how many are left, and lets the spawner try once more. A bot that has been there
    /// already is there several times then (`OnBotDisabled` 10413).
    fn pool_again(&mut self, index: usize, now: f64) {
        if self.spawner.is_none() {
            return;
        }
        self.pool.extend([Some(index)]);
        self.spawned.retain(|other| *other != index);
        self.plan(Task::Miss, now);
        self.plan(Task::Tell(News::Bots(self.there())), now);
    }

    /// Tells the containers some news, and then the events of the scenario. After the end of the run, these only hear about bots that go away (`Unbind Scenario Events
    /// Dispatchers` 9797 to 9948 and `OnBotDisabled` 7800 in `AI_Spawner_Manager`).
    fn tell_all(&mut self, news: News, now: f64) {
        self.containers.hear(self.changing(), news, &mut self.dice);
        if !self.is_over() || matches!(news, News::Bots(_)) {
            self.plan(Task::Notice(news, 0), now);
        }
    }

    /// Lets the next event of the scenario happen that some news starts.
    fn notice_from(&mut self, news: News, first: usize, now: f64) {
        let next = self.events()[first..]
            .iter()
            .position(|event| event.cue.hears(news));
        if let Some(next) = next {
            self.plan(Task::Notice(news, first + next + 1), now);
            self.plan(Task::Chance(first + next), now);
        }
    }

    /// Does the next thing that an event of the scenario says, which has drawn a kind last.
    fn happen(&mut self, [number, place]: [usize; 2], mut drawn: i64, now: f64) {
        let Some(feat) = self.events()[number].feats.get(place) else {
            return;
        };
        let next = self.todo.len();
        self.plan(Task::Happen(number, place + 1, drawn), now);
        if let Feat::Destroy(_) = feat {
            let first = self.doomed.len();
            self.doomed.extend_from_slice(&self.spawned);
            self.plan(
                Task::Destroy([number, place], [first, self.doomed.len(), first]),
                now,
            );
        } else {
            self.act(feat, &mut drawn, now);
            self.todo[next].0 = Task::Happen(number, place + 1, drawn);
        }
    }

    /// Takes the next bot away but those of some kinds and those without a file, which have no name, in the order in which they appeared. The game closes the spawn points of
    /// each of them twice. It goes through a copy of its list, so one that this has already taken away meanwhile, because it does the same once so many bots are left, dies
    /// once more (`Execute Event` 1689 and L886 to L918).
    fn destroy(&mut self, [number, feat]: [usize; 2], [first, end, place]: [usize; 3], now: f64) {
        if place >= end {
            return self.doomed.truncate(first);
        }
        self.plan(Task::Destroy([number, feat], [first, end, place + 1]), now);
        let Some(Feat::Destroy(spared)) = self.events()[number].feats.get(feat) else {
            return;
        };
        let index = self.doomed[place];
        let slot = &self.slots[index];
        let bot = slot.bot.as_ref().or(slot.ghost.as_ref());
        if !slot.is_lost
            && bot.is_some_and(|living| !living.shell.is_blank && !spared.contains(&living.kind))
        {
            self.shut(index, now);
            self.plan(Task::Die(index), now);
        }
    }

    /// Stops the timers, takes bots away, reckons the score of the run and stops the weapon of the player. All of that happens again each time that something ends the run
    /// once more in the same frame (`EndSession` 8777 to 9348 in `T_HUD`).
    fn end_session(&mut self, now: f64) {
        self.tally.stop();
        self.timers.fill(f64::INFINITY);
        if let Some(spawner) = &mut self.spawner {
            spawner.stop();
        }
        self.plan(Task::Reckon, now);
        self.plan(Task::Reset(0, self.leaving.len()), self.until);
    }

    /// Puts the next bot of the list back into the pool, which takes it out of the list. So this leaves out every other one (`Reset Bots Pool` 344 to 1026 in
    /// `AI_Spawner_Manager`). A bot whose events for that always end the run once more only goes away once here, because the game would never come to an end with it.
    fn reset_pool(&mut self, place: usize, outer: usize, now: f64) {
        self.leaving.truncate(outer);
        let Some(index) = self.spawned.get(place).copied() else {
            return self.spawned.clear();
        };
        self.plan(Task::Reset(place + 1, outer), now);
        self.plan(Task::Keep(place), now);
        if !(self.leaving.contains(&index) && self.always_ends(index)) {
            self.leaving.extend([index]);
            self.plan(Task::Disable(index), now);
        }
    }

    /// Puts the bot into the pool that has moved up to a place of the list since the one there has gone. It lives on. At the end of the list, that leaves an empty place in the pool, and so does a
    /// bot that the game has destroyed (`Reset Bots Pool` 630 to 689, `Array_Get` behind the end of a list).
    fn keep(&mut self, place: usize) {
        let next = self.spawned.get(place).copied();
        let is_there = |index: &usize| !self.slots[*index].is_lost && !self.slots[*index].is_out;
        self.pool.extend([next.filter(is_there)]);
    }

    /// Tells whether the death of the bot in a slot always ends the run.
    fn always_ends(&self, index: usize) -> bool {
        let slot = &self.slots[index];
        let bot = slot.bot.as_ref().or(slot.ghost.as_ref());
        bot.is_some_and(|living| living.actor.always_ends())
    }

    /// Reckons the score at the end of a run, and stops the weapon of the player.
    fn reckon(&mut self) {
        self.tally.reckon();
        self.halted = Some(self.arm);
    }
}

#[cfg(test)]
mod tests;
