//! Lets the bots of a stage appear, live and die, frame by frame.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::{Living, Slot, Stage};
use crate::SIMULATION;
use crate::zones::actor::Actor;
use contracts::scenario::map::Area;
use contracts::scenario::profiles::{Bot, Gun, Range};
use geometry::space::Point;
use physics::PHYSICS;
use physics::distances::draw;
use physics::walls::Rule;

impl<'a, R: Rule> Stage<'a, R> {
    /// Lets all bots appear for which it is time.
    pub fn fill(&mut self, now: f64) {
        let is_empty = self.slots.iter().all(|slot| slot.bot.is_none());
        for index in 0..self.slots.len() {
            let slot = &self.slots[index];
            let is_due = slot.bot.is_none() && now >= slot.next;
            if is_due && (!self.bots.together || slot.group.is_some() || is_empty) {
                self.slots[index].bot = self.cast(index, now);
            }
        }
    }

    /// Lets a bot appear at one of the places of the list, away from the others if that is possible.
    fn cast(&mut self, index: usize, now: f64) -> Option<Living<'a, R>> {
        let kind = self.choice.next(index, &mut self.dice);
        let role = self.roles[kind].as_ref()?;
        let past = self.slots[index].past;
        let past = past.filter(|(last, _)| *last == kind).map(|(_, past)| past);
        self.count += 1;
        let tries = SIMULATION.stage.tries;
        let first = self.seed.wrapping_add(self.count.wrapping_mul(tries));
        let begin = |number: u64, area: Option<&'a Area>| {
            let seed = first.wrapping_add(number);
            Actor::inside(role, seed, self.manners, self.can_wait, past, area)
        };
        let is_free = |actor: &Actor<R>| is_free(role.bot, actor, &self.slots, self.player);
        let mut last = begin(0, None);
        for number in 1..=tries {
            let area = last.area();
            let inside = 1..if is_wide(area) { tries } else { 1 };
            let mut again = inside.map(|step| step.wrapping_mul(PHYSICS.distances.spread));
            while !is_free(&last) {
                let Some(step) = again.next() else {
                    break;
                };
                last = begin(step.wrapping_add(number), Some(area));
            }
            if number == tries || is_free(&last) {
                break;
            }
            last = begin(number, None);
        }
        if self.slots[index].was_used {
            last.come_back();
        }
        Some(Living {
            number: self.count,
            kind,
            born: now,
            is_awake: !self.can_wait,
            mate: None,
            actor: last,
        })
    }

    /// Tells all bots where the middle of the player is.
    pub fn face(&mut self, player: Point) {
        self.player = Some(player);
        let bots = self.slots.iter_mut().filter_map(|slot| slot.bot.as_mut());
        bots.for_each(|bot| bot.actor.face(player));
    }

    /// Lets all bots live for a frame. They may die after a time.
    pub fn step(&mut self, now: f64, life: Option<f64>) {
        for (blocker, slot) in self.blockers.iter_mut().zip(&self.slots) {
            *blocker = slot.blocker();
        }
        for index in 0..self.slots.len() {
            self.follow(index);
            let Some(living) = &mut self.slots[index].bot else {
                continue;
            };
            let others = self.blockers.iter().enumerate();
            let others = others.filter(|(other, _)| *other != index);
            living
                .actor
                .meet(others.filter_map(|(_, blocker)| *blocker));
            let age = now - living.born;
            let is_dead = living.actor.step(age);
            if is_dead || life.is_some_and(|life| age >= life) {
                self.remove(index, now);
            }
            self.blockers[index] = self.slots[index].blocker();
        }
    }

    /// Returns what a bot shoots with, if it does.
    pub fn gun(&self, living: &Living<R>) -> Option<&'a Gun> {
        let bot = self.bots.kinds[living.kind].profile.as_ref()?;
        bot.value.gun.as_ref().map(|gun| &gun.value)
    }

    /// Lets a shot without damage hit each bot that has been there for some time.
    pub fn wake(&mut self, now: f64, time: f64) {
        for slot in &mut self.slots {
            let bots = slot.bot.iter_mut();
            for living in bots.filter(|living| !living.is_awake && now - living.born >= time) {
                living.is_awake = true;
                living.actor.hit(0.0, now - living.born);
            }
        }
    }

    /// Lets a shot hit the bot with a number, if that is still there.
    pub fn hit(&mut self, index: usize, number: u64, damage: f64, now: f64) {
        let slot = self.slots.get_mut(index);
        let living = slot.and_then(|slot| slot.bot.as_mut());
        let living = living.filter(|living| living.number == number);
        if living.is_some_and(|living| living.actor.hit(damage, now - living.born)) {
            self.remove(index, now);
        }
    }

    /// Takes a bot away that died, and decides when the next one appears.
    fn remove(&mut self, index: usize, now: f64) {
        let slot = &mut self.slots[index];
        let Some(mut living) = slot.bot.take() else {
            return;
        };
        let bot = self.bots.kinds[living.kind].profile.as_ref();
        let group = bot.and_then(|bot| bot.value.group);
        let range = bot.map(|bot| bot.value.respawn_delay).unwrap_or_default();
        let delay = draw(range, &mut self.delays);
        let past = living.actor.past(now - living.born, delay);
        slot.past = past.map(|past| (living.kind, past));
        slot.next = now + delay;
        slot.was_used = true;
        slot.group = group;
        if let Some(group) = group {
            self.gather(group, now, range);
        }
    }

    /// Lets the dead bots of a group wait until all of them are dead, and then come back. The time that each of them waits is
    /// drawn anew from the range of the one that died last (docs/porting-followup.md, C-062).
    fn gather(&mut self, group: i32, now: f64, delay: Range) {
        let bots = self.slots.iter().filter_map(|slot| slot.bot.as_ref());
        let mut kinds = bots.filter_map(|bot| self.bots.kinds[bot.kind].profile.as_ref());
        let is_alone = !kinds.any(|bot| bot.value.group == Some(group));
        let slots = self.slots.iter_mut();
        for slot in slots.filter(|slot| slot.bot.is_none() && slot.group == Some(group)) {
            slot.next = if is_alone {
                now + draw(delay, &mut self.delays)
            } else {
                f64::INFINITY
            };
        }
    }
}

/// Tells whether an area has several places beside each other. If it has not, all of it is blocked at once.
fn is_wide(area: &Area) -> bool {
    let size = area.fixed_size();
    size.x != 0.0 || size.y != 0.0
}

/// Tells whether a bot is far enough from all others and from the player.
fn is_free<R: Rule>(bot: &Bot, actor: &Actor<R>, slots: &[Slot<R>], player: Option<Point>) -> bool {
    let place = actor.middle();
    let is_outside = |way: Point| match bot.free_box {
        Some([x, y, z]) => way.x.abs() >= x || way.y.abs() >= y || way.z.abs() >= z,
        None => way.length() >= bot.free_radius,
    };
    let mut others = slots.iter().filter_map(|slot| slot.bot.as_ref());
    player.is_none_or(|player| (player - place).length() >= bot.player_radius)
        && others.all(|other| is_outside(other.actor.middle() - place))
}
