//! Lets the bots of a stage appear, live and die, frame by frame.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::alarms::Crew;
use super::chain::Task;
use super::customs::Armed;
use super::events::News;
use super::fields::Came;
use super::gates::Entrance;
use super::strides::{Pace, Step};
use super::{Blow, Living, Shell, Slot, Stage, Vitals};
use crate::SIMULATION;
use crate::zones::actor::Actor;
use crate::zones::agenda::{ARMED, Delay, OTHERS, Other, Others};
use crate::zones::hero::Hero;
use geometry::space::Point;
use logic::beats::Since;
use physics::PHYSICS;
use physics::distances::draw;
use physics::heights::dice::Dice;
use physics::walls::Rule;
use std::array::from_fn;

impl<'a, R: Rule> Stage<'a, R> {
    /// Ends the delays of the teleporters and of the spawner at the end of a frame, then all timers that are over, also those of others, and last lets the bots take the
    /// steps that have appeared by these.
    pub(crate) fn fill(&mut self, now: f64, crew: &mut impl Crew<'a, R>) {
        self.until = now;
        self.turn.1 = true;
        self.doors.pass(self.beat);
        self.spawn(now);
        self.run_timers(crew, now);
        self.end_frame(now);
        self.arise(now, crew);
    }

    /// Lets a bot of a kind appear in an area, at one of the places of the list.
    pub(super) fn arrive(
        &mut self,
        index: usize,
        kind: usize,
        entrance: Entrance<'a>,
        now: f64,
    ) -> Option<Living<'a, R>> {
        let role = self.roles[kind].as_ref()?;
        let past = self.slots[index].past;
        let past = past.filter(|(last, _)| *last == kind);
        let past = past.map(|(_, past)| past);
        self.call(index, kind, now);
        let carried = self.slots[index].carried.as_ref();
        let tries = SIMULATION.stage.tries;
        let seed = self.seed.wrapping_add(self.count.wrapping_mul(tries));
        let Entrance { area, step, build } = entrance;
        let place = (Some((area, step)), Some(build), self.player);
        let actor = Actor::inside(
            role,
            seed,
            self.manners,
            self.can_wait,
            past,
            place,
            carried,
        );
        Some(self.enter(index, kind, actor, now))
    }

    /// Counts a bot of a kind that is about to appear, and tells the last one of its slot how long it was dead.
    fn call(&mut self, index: usize, kind: usize, now: f64) {
        self.count += 1;
        let seed = self
            .seed
            .wrapping_add(self.count)
            .wrapping_mul(PHYSICS.distances.spread);
        if let Some(last) = &mut self.slots[index].carried {
            last.rest(kind, now, &mut Dice(seed));
        }
    }

    /// Begins the life of a bot that has appeared at one of the places of the list.
    fn enter(
        &mut self,
        index: usize,
        kind: usize,
        mut last: Actor<'a, R>,
        now: f64,
    ) -> Living<'a, R> {
        if self.slots[index].was_used {
            last.come_back();
        }
        self.join_frame(&mut last, now);
        last.keep_order();
        Living {
            number: self.count,
            kind,
            born: now,
            is_awake: !self.can_wait,
            vitals: Vitals::new(self.custom(kind), self.beat),
            shell: Shell::default(),
            steps: None,
            actor: last,
        }
    }

    /// Tells all bots where the middle of the player is, and that their body is gone if it is.
    pub fn face(&mut self, hero: &Hero) {
        self.player = Some(hero.place());
        let player = (!hero.is_gone()).then(|| hero.place());
        let (up, bots) = (
            hero.up(),
            self.slots.iter_mut().filter_map(|slot| slot.bot.as_mut()),
        );
        bots.for_each(|bot| {
            bot.actor.face(player);
            bot.actor.lean_player(up);
        });
    }

    /// Notes the bodies of all bots that others cannot move through.
    pub(super) fn note_blockers(&mut self) {
        for (blocker, slot) in self.blockers.iter_mut().zip(&self.slots) {
            *blocker = slot.blocker();
        }
    }

    /// Tells all bots how fast the player moves, and how fast the physics found them to move and to turn in the frame before, which who jumps off them takes
    /// along. It only finds out about a frame after all have moved.
    pub fn tell_speed(&mut self, speed: Point, known: (Point, f64)) {
        let bots = self.slots.iter_mut().filter_map(|slot| slot.bot.as_mut());
        bots.for_each(|bot| bot.actor.tell_speed(speed, known));
    }

    /// Tells the player about the targets of all bots, and about the bodies of those that nobody can move through.
    pub fn warn(&self, hero: &mut Hero) {
        hero.meet(self.slots.iter().filter_map(Slot::blocker));
        let bots = self.slots.iter().filter_map(|slot| slot.bot.as_ref());
        hero.mind(bots.filter_map(|bot| bot.actor.barrier()));
    }

    /// Tells the bots that the player has touched while they moved, right after that, and does what their events ask for before anybody else moves.
    pub fn nudge(&mut self, hero: &Hero, now: f64) {
        self.touched.clear();
        let orders = (0..).map_while(|number| hero.pushed(number));
        let solid = || {
            self.slots
                .iter()
                .enumerate()
                .filter(|(_, slot)| slot.blocker().is_some())
        };
        self.touched
            .extend(orders.filter_map(|order| solid().nth(order).map(|(index, _)| index)));
        for place in 0..self.touched.len() {
            let index = self.touched[place];
            if let Some(living) = &mut self.slots[index].bot {
                living.actor.nudge(now - living.born);
                self.settle(index, now + self.beat);
            }
        }
    }

    /// Tells a bot that is still there what it has touched while it moved, and then the others that it has touched. All that it came to has done before
    /// what it does (0x142bac380, 0x142b7f570).
    fn push(&mut self, index: usize, now: f64) {
        if let Some(living) = &mut self.slots[index].bot {
            living.actor.touch(now - living.born);
        }
        for place in 0..self.touched.len() {
            if let Some(living) = &mut self.slots[self.touched[place]].bot {
                living.actor.nudge(now - living.born);
            }
        }
    }

    /// Notes which others a bot has touched while it moved. They hear about that even if what it came to has taken it away meanwhile.
    fn note_touched(&mut self, index: usize) {
        self.touched.clear();
        let Some(mover) = &self.slots[index].bot else {
            return;
        };
        let orders = (0..).map_while(|number| mover.actor.pushed(number));
        let others = || {
            self.blockers
                .iter()
                .enumerate()
                .filter(|(other, blocker)| *other != index && blocker.is_some())
        };
        self.touched
            .extend(orders.filter_map(|order| others().nth(order).map(|(other, _)| other)));
    }

    /// Tells all bots which keys the player holds: ahead, back, left and right.
    pub fn heed(&mut self, held: [bool; 4]) {
        let bots = self.slots.iter_mut().filter_map(|slot| slot.bot.as_mut());
        bots.for_each(|bot| bot.actor.heed(held));
    }

    /// Lets all bots live for a frame until its timers. First all of them move, then the player takes the step after that, and then each bot, one after the other, with its
    /// own delays (0x142bf2720, 0x142b93610, 0x1411e1ac0, 0x142a4d170). They may die after a time.
    pub(crate) fn step(&mut self, now: f64, life: Option<f64>, crew: &mut impl Crew<'a, R>) {
        self.open(now + self.beat);
        self.begin_frame();
        for index in 0..self.slots.len() {
            self.move_one(index, now);
        }
        crew.act(self, now);
        for index in 0..self.slots.len() {
            self.act_one(index, now, life, crew);
        }
        for index in 0..self.slots.len() {
            self.tell_targets(index);
        }
    }

    /// Lets all bots do what they still do in a frame after all timers.
    fn end_frame(&mut self, now: f64) {
        for index in 0..self.slots.len() {
            if let Some(living) = &mut self.slots[index].bot {
                living.actor.end_frame(now - living.born);
                self.settle(index, now);
            }
        }
    }

    /// Lets the time lines of the sizes of all bots run for a frame, which begins at a moment, and does what their ends ask for. All of that comes before anybody moves
    /// (0x142bf2720, 0x143073d30).
    pub(crate) fn grow(&mut self, now: f64) {
        for index in 0..self.slots.len() {
            if let Some(living) = &mut self.slots[index].bot {
                living.actor.hurry_up(self.left);
                living.actor.change_ahead(now - living.born);
                self.settle(index, now + self.beat);
            }
        }
    }

    /// Notes where all bots are as a frame begins.
    fn begin_frame(&mut self) {
        self.note_blockers();
        for (target, slot) in self.targets.iter_mut().zip(&self.slots) {
            *target = slot.bot.as_ref().and_then(|living| living.actor.barrier());
        }
    }

    /// Lets the bot at a place of the list move for a frame. How fast a body moves and turns in it, the physics only tells others in the next one
    /// (0x142e8c9d0, and 0x18011a8a0 of `PhysX3_x64.dll`).
    fn move_one(&mut self, index: usize, now: f64) {
        let beat = self.beat;
        self.slots[index].has_fallen = false;
        self.lose(index);
        let Some(living) = &mut self.slots[index].bot else {
            return;
        };
        let others = self.blockers.iter().enumerate();
        let others = others.filter(|(other, _)| *other != index);
        living
            .actor
            .meet(others.filter_map(|(_, blocker)| *blocker));
        let age = now - living.born;
        let is_solid = living.actor.blocker().is_some();
        self.gather_bodies(Some(index), is_solid);
        let Some(living) = &mut self.slots[index].bot else {
            return;
        };
        let is_dead = living.actor.live_until_moved(&self.bodies, age);
        self.slots[index].has_fallen = is_dead;
        self.note_touched(index);
        self.settle(index, now + beat);
        if !is_dead {
            self.cross(index, Came::Moved, now + beat);
        }
        self.push(index, now);
        self.settle_moved(index, now + beat);
        self.note_place(index);
    }

    /// Does what the events of a bot have asked for that has just moved, and of those that it has touched. One that dies by that takes no step of its own in this frame
    /// (`Disable Bot` 505 in `AB_M_BOT`).
    fn settle_moved(&mut self, index: usize, end: f64) {
        self.settle(index, end);
        for place in 0..self.touched.len() {
            self.settle(self.touched[place], end);
        }
    }

    /// Lets the bot at a place of the list, or the dead one there, take its own step in a frame, after all have moved.
    fn act_one(&mut self, index: usize, now: f64, life: Option<f64>, crew: &mut impl Crew<'a, R>) {
        let end = now + self.beat;
        self.tell_targets(index);
        if let Some(living) = &self.slots[index].bot {
            let is_over = life.is_some_and(|life| now - living.born >= life);
            self.live_on(index, now, crew);
            if self.slots[index].bot.is_some() && (self.slots[index].has_fallen || is_over) {
                self.remove(index, now);
            }
        } else {
            self.wait_dead(index, crew);
        }
        self.go_on(index, end);
        self.note_place(index);
    }

    /// Tells a bot where the targets of the others are now, before which its blinks end (`CapsuleTraceSingle`, 83809 in `AB_M_BOT`).
    fn tell_targets(&mut self, index: usize) {
        let targets = self
            .targets
            .iter()
            .enumerate()
            .filter(|(other, _)| *other != index);
        if let Some(living) = &mut self.slots[index].bot {
            living.actor.mind(targets.filter_map(|(_, target)| *target));
        }
    }

    /// Tells the bot in a slot, or the dead one there, where the targets of all others are now, if something else than its own step lets it blink. A dead one has none
    /// any more (`Disable Bot` 479 in `AB_M_BOT`).
    pub(super) fn renew_targets(&mut self, index: usize) {
        for (target, slot) in self.targets.iter_mut().zip(&self.slots) {
            *target = slot.bot.as_ref().and_then(|living| living.actor.barrier());
        }
        let targets = self
            .targets
            .iter()
            .enumerate()
            .filter(|(other, _)| *other != index);
        let slot = &mut self.slots[index];
        if let Some(living) = slot.bot.as_mut().or(slot.ghost.as_mut()) {
            living.actor.mind(targets.filter_map(|(_, target)| *target));
        }
    }

    /// Notes where the body and the target of a bot are now.
    fn note_place(&mut self, index: usize) {
        let before = self.blockers[index];
        let now = self.slots[index].blocker();
        self.blockers[index] = now.map(|body| before.map_or(body, |before| body.after(&before)));
        self.targets[index] = self.slots[index]
            .bot
            .as_ref()
            .and_then(|living| living.actor.barrier());
    }

    /// Lets a bot take its own step in a frame that begins at a moment, after its movement. All of its delays that are over leave their list first, and then each does what
    /// it is for, in the order of their places there (0x142d60a50).
    fn live_on(&mut self, index: usize, now: f64, crew: &mut impl Crew<'a, R>) {
        let end = now + self.beat;
        let delays = self.count_down(index, crew);
        if let Some(living) = &mut self.slots[index].bot {
            living.actor.live_on(now - living.born, delays);
        }
        self.settle(index, end);
        self.end_delays(index, end, crew);
    }

    /// Lets a frame pass for the delays of a bot that others know, and tells which of them waited and which are over, in the order of [`Other`].
    pub(super) fn count_down(&mut self, index: usize, crew: &mut impl Crew<'a, R>) -> Others {
        let waits = self.others(index, crew);
        let [pause, refill, slow] = crew.count_down(self, index);
        let living = self.slots[index].bot.as_mut();
        let [life, hurt] = living.map_or([false; 2], |living| living.vitals.count_down(self.beat));
        (waits, [pause, refill, slow, life, hurt])
    }

    /// Does what a bot has waited for with all delays that are over in a frame, until its end.
    pub(super) fn end_delays(&mut self, index: usize, end: f64, crew: &mut impl Crew<'a, R>) {
        loop {
            let waits = self.others(index, crew);
            let Some(living) = &mut self.slots[index].bot else {
                return self.go_on_dead(index, end, crew);
            };
            let Some(delay) = living.actor.next_delay(waits) else {
                return living.actor.end_delayed();
            };
            match delay {
                Delay::Other(number) if number < ARMED => crew.go_on(self, index, number),
                Delay::Other(number) if number == Other::Life as usize => self.despawn(index, end),
                _ => living.actor.go_on_after(delay, end - living.born),
            }
            self.settle(index, end);
        }
    }

    /// Does what a bot has waited for with delays that were over in the frame in which it went away, because these had already left their list (0x142d60a50).
    fn go_on_dead(&mut self, index: usize, end: f64, crew: &mut impl Crew<'a, R>) {
        loop {
            let waits = self.others(index, crew);
            let Some(ghost) = &mut self.slots[index].ghost else {
                return;
            };
            let Some(delay) = ghost.actor.next_delay(waits) else {
                return;
            };
            let age = end - ghost.born;
            match delay {
                Delay::Other(number) if number < ARMED => crew.go_on(self, index, number),
                Delay::Other(number) if number == Other::Life as usize => {
                    self.die_again(index, end)
                }
                Delay::Spawn(number) => {
                    ghost.actor.spawn_dead(number, age);
                    self.settle_dead(index, end);
                }
                _ => {
                    ghost.actor.go_on_after(delay, age);
                    self.settle_dead(index, end);
                }
            }
        }
    }

    /// Lets a frame pass for what a dead bot has begun since its death (0x142d572c0). The mark that its delays have been counted goes with its entry if none is left
    /// (0x142d57a77 to 0x142d57a86).
    fn wait_dead(&mut self, index: usize, crew: &mut impl Crew<'a, R>) {
        let end = self.until;
        let delays = self.count_down(index, crew);
        if let Some(ghost) = &mut self.slots[index].ghost {
            ghost.actor.pass_dead(delays);
        }
        self.settle_dead(index, end);
        self.go_on_dead(index, end, crew);
        let waits = self.slots[index]
            .ghost
            .as_ref()
            .is_some_and(|ghost| ghost.actor.is_waiting());
        self.slots[index].has_passed = waits || crew.delayed(index).iter().any(Option::is_some);
    }

    /// Tells which delays of a bot wait that others know, and since when, in the order of [`Other`].
    pub(super) fn others(&self, index: usize, crew: &impl Crew<'a, R>) -> [Since; OTHERS] {
        let [pause, refill, slow] = crew.delayed(index);
        let living = self.slots[index].bot.as_ref();
        let [life, hurt] = living.map_or([None; 2], |living| living.vitals.delayed());
        [pause, refill, slow, life, hurt]
    }

    /// Lets a shot without damage hit each bot that has been there for some time.
    pub fn wake(&mut self, now: f64, time: f64) {
        for index in 0..self.slots.len() {
            let sleeps = |living: &Living<R>| !living.is_awake && now - living.born >= time;
            if !self.slots[index].bot.as_ref().is_some_and(sleeps) {
                continue;
            }
            self.renew_targets(index);
            if let Some(living) = &mut self.slots[index].bot {
                living.is_awake = true;
                living.actor.hit(0.0, now - living.born);
            }
        }
    }

    /// Returns the weapon that the player has now, if the rules of the game say something about it.
    pub(crate) fn armed(&self) -> Option<&'a Armed> {
        self.customs?.arms.get(self.arm)
    }

    /// Lets a shot hit the bot with a number, if that is still there.
    pub fn hit(&mut self, index: usize, number: u64, damage: f64, now: f64) {
        let slow = self.armed().and_then(|armed| armed.slow);
        self.count(index, number, (damage, false));
        if self.wound(index, number, (damage, slow), now) {
            self.notice(News::Kills(self.kills), now);
            self.look_at_kills();
            self.finish(index, now);
        }
    }

    /// Lets a hit take health from the bot with a number, and tells whether that kills it. The kill counts at once, but the bot only goes away after the
    /// events for that. The hit first slows the bot down, if the weapon does that, and a death ends this again (AB_C_Trainer `Hit` 36539, 36788, AB_M_BOT
    /// `Disable Bot` 1431). The events of a bot that lives on do what they do before the next hit. A bot that is already gone takes the hit of an explosion too, and can die once more, because the game does
    /// not ask whether it is still there (AB_M_BOT 59480 to 47941).
    pub(crate) fn wound(
        &mut self,
        index: usize,
        number: u64,
        (damage, slow): (f64, Option<[f64; 2]>),
        now: f64,
    ) -> bool {
        if index < self.slots.len() {
            self.renew_targets(index);
        }
        let slot = self.slots.get_mut(index);
        let living = slot.and_then(|slot| slot.bot.as_mut().or(slot.ghost.as_mut()));
        let Some(living) = living.filter(|living| living.number == number) else {
            return false;
        };
        let age = now - living.born;
        if let Some(slow) = slow {
            living.actor.slow(slow, age);
        }
        if living.actor.is_mortal() {
            living.vitals.hurt();
        }
        let is_dead = living.actor.hit(damage, age);
        let (kind, lived) = (living.kind, self.until.max(now) - living.born);
        if is_dead {
            self.count_kill(kind, lived);
        } else {
            self.settle(index, now);
        }
        is_dead
    }

    /// Counts a kill of a kind of bot that has lived for some time. The clock of the world has already gone on for the whole frame when something happens in it
    /// (0x142d5fe8f, 0x142a15a20).
    fn count_kill(&mut self, kind: usize, lived: f64) {
        self.kills += 1;
        let points = self.customs.and_then(|customs| customs.points.as_ref());
        let worth = self
            .custom(kind)
            .map(|custom| custom.worth)
            .unwrap_or_default();
        if let Some(points) = points {
            self.tally.kill(points, &worth, lived);
        }
    }

    /// Lets a hit without damage only slow the bot with a number down. The game does nothing else then, so the bot does not notice it (0x142c8b8a8).
    pub(crate) fn graze(&mut self, index: usize, number: u64, slow: Option<[f64; 2]>, now: f64) {
        let living = self.slots.get_mut(index).and_then(|slot| slot.bot.as_mut());
        if let Some((living, slow)) = living.filter(|living| living.number == number).zip(slow) {
            living.actor.slow(slow, now - living.born);
        }
    }

    /// Takes a bot away that the player has killed, after the events for that (AB_M_BOT 47860 to 47941). If a shot that came out of these events has already
    /// done so, it goes away once more. If one of these events has destroyed it, the game still tells the others that it has gone (`OnBotDisabled` 10413 to 7800 in `AI_Spawner_Manager`).
    pub(crate) fn finish(&mut self, index: usize, now: f64) {
        let is_destroyed = self.slots.get(index).is_some_and(|slot| slot.is_out);
        if is_destroyed && self.spawner.is_some() {
            let left = Task::Tell(News::Bots(self.there()));
            return self.run_both([Task::Miss, left], now);
        }
        self.run(Task::Die(index), now);
    }

    /// Counts a hit of the player on the bot with a number, before that hit does anything (AB_C_Trainer `Hit` 34408 to 36467, `CalculateHit` 48379).
    pub(crate) fn count(&mut self, index: usize, number: u64, (damage, is_head): (f64, bool)) {
        let points = self.customs.and_then(|customs| customs.points.as_ref());
        self.mark = Some(index);
        let slot = self.slots.get(index);
        let living = slot.and_then(|slot| slot.bot.as_ref().or(slot.ghost.as_ref()));
        let living = living.filter(|living| living.number == number);
        if let Some((points, living)) = points.zip(living) {
            let worth = self
                .custom(living.kind)
                .map(|custom| custom.worth)
                .unwrap_or_default();
            self.tally.hit(points, &worth, is_head, damage);
        }
    }

    /// Lets a hit of the player push the bot with a number, after all else that it does. If it has killed the bot, its next life begins
    /// with the push. For a ray, only the height decides at which the target of the bot began, and for what flies, whether the bot is on
    /// the ground (`ApplyKnockback` in `AB_C_Trainer` 4219 and in `AB_Projectile`).
    pub(crate) fn shove(&mut self, index: usize, number: u64, blow: &Blow) {
        let armed = self.customs.and_then(|customs| customs.arms.get(blow.arm));
        let Some(armed) = armed else { return };
        let Some(slot) = self.slots.get_mut(index).filter(|slot| slot.last == number) else {
            return;
        };
        let stands = match (&slot.bot, &slot.carried) {
            (Some(living), _) => living.actor.stands(),
            (None, Some(carried)) => carried.stood,
            (None, None) => return,
        };
        let speed = armed.push[usize::from(!if blow.flies { stands } else { slot.was_low })];
        if speed == 0.0 && !blow.flies {
            return;
        }
        let way = blow.way;
        let part = if armed.fades { 1.0 - blow.share } else { 1.0 };
        let push = if way.length() > 0.0 {
            way * (speed * part / way.length())
        } else {
            Point::default()
        };
        if let Some(living) = &mut slot.bot {
            living.actor.shove(push);
        } else if let Some(ghost) = &mut slot.ghost {
            ghost.actor.shove(push);
        } else if let Some(carried) = &mut slot.carried {
            carried.launch(carried.speed + push, blow.at);
        }
    }

    /// Returns what the score gives for how the player moves, if there is one.
    pub(super) fn pace(&self) -> Option<&'a Pace> {
        Some(&self.customs?.points.as_ref()?.pace)
    }

    /// Hears the keys that the player holds in a frame.
    pub(crate) fn stride(&mut self, held: [bool; 4]) {
        let step = self.stepped();
        if let Some(pace) = self.pace() {
            self.tally.stride(pace, held, &step);
        }
    }

    /// Notes with which speed over the ground and which full one the player has moved last, and how often the player has died.
    pub(crate) fn tread(&mut self, speed: [f64; 2], deaths: u32) {
        (self.walk, self.deaths) = (speed, deaths);
    }

    /// Returns how the player and the last bot that was hit move now.
    fn stepped(&self) -> Step {
        Step {
            beat: self.beat,
            speed: self.walk,
            mate: self.mark(),
            deaths: self.deaths,
        }
    }

    /// Lets a timer come that counts how the player moves, and tells whether it goes on by itself.
    pub(super) fn ring_stride(&mut self, number: usize) -> bool {
        let step = self.stepped();
        self.pace()
            .is_some_and(|pace| self.tally.ring(number, pace, &step))
    }

    /// Returns where the last bot goes that the player has hit: ahead and to the right. A dead one keeps its last direction until the
    /// next life of its place (AB_C_Trainer 34635 and 41243, AB_M_BOT `Reset Bot Variables`). One that the game has destroyed counts as if it stood still.
    pub(crate) fn mark(&self) -> [i8; 2] {
        let slot = self.mark.and_then(|index| self.slots.get(index));
        slot.map_or([0; 2], |slot| {
            slot.bot
                .as_ref()
                .map_or(slot.ways, |living| living.actor.ways())
        })
    }

    /// Forgets the last bot that the player has hit if it is one that the game destroys.
    pub(super) fn unmark(&mut self, index: usize) {
        self.mark = self.mark.filter(|mark| *mark != index);
    }

    /// Takes a bot away that died, and decides when the next one appears. The dead one stays in its slot.
    pub(super) fn take_away(&mut self, index: usize, now: f64) {
        let grave = self.grave(index);
        let slot = &mut self.slots[index];
        let Some(living) = &mut slot.bot else {
            return;
        };
        let (is_late, waits) = (self.turn.1, living.actor.waiting(living.vitals.delayed()));
        slot.stuck = is_late.then(|| {
            slot.stuck.map_or(waits, |stuck| {
                from_fn(|number| stuck[number] || waits[number])
            })
        });
        slot.has_passed = false;
        (slot.grave, slot.carried, slot.lying) = (grave, None, living.actor.standing());
        slot.ways = living.actor.ways();
        living.actor.leave_all(&mut self.doors);
        let bot = self.bots.kinds[living.kind].profile.as_ref();
        let range = bot.map(|bot| bot.value.respawn_delay).unwrap_or_default();
        let delay = draw(range, &mut self.delays);
        let past = living.actor.past(now - living.born, delay);
        slot.past = past.map(|past| (living.kind, past));
        slot.was_used = true;
        slot.ghost = slot.bot.take();
        self.vanish(index);
    }

    /// Lets nobody stop at the body or the target of a bot any more, because that has just gone (`Disable Bot` 479 in `AB_M_BOT`).
    pub(super) fn vanish(&mut self, index: usize) {
        (self.blockers[index], self.targets[index]) = (None, None);
    }
}
