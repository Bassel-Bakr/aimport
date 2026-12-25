//! The bots that are there at the same time, which appear, live and die (docs/app.md).

use crate::zones::actor::{Actor, Manners, Role};
use crate::zones::crowd::Blocker;
use contracts::scenario::profiles::{Bot, Gun};
use contracts::scenario::{Bots, Order};
use geometry::space::Point;
use physics::distances::{SPREAD, draw};
use physics::heights::dice::Dice;
use physics::walls::Rule;

/// Number of places that are tried for a bot until one is free.
const TRIES: u64 = 30;

/// Returns a place as numbers with one digit after the point.
pub fn numbers(point: Point) -> [f32; 3] {
    point
        .axes()
        .map(|part| ((part * 10.0).round() / 10.0) as f32)
}

/// Chooses which bot appears next.
pub(crate) struct Choice<'a> {
    /// The bots.
    bots: &'a Bots,
    /// The numbers of the kinds, as often as each of them is there.
    list: Vec<usize>,
    /// How many have been chosen in turn.
    count: usize,
}

impl<'a> Choice<'a> {
    /// Begins with the first one.
    pub(crate) fn new(bots: &'a Bots) -> Self {
        let kinds = bots.kinds.iter().enumerate();
        let list = kinds.flat_map(|(index, kind)| {
            let copies = kind.weight.round().max(1.0) as usize;
            std::iter::repeat_n(index, copies)
        });
        Self {
            bots,
            list: list.collect(),
            count: 0,
        }
    }

    /// Returns the number of the kind that appears at one of the places of the list.
    pub(crate) fn next(&mut self, slot: usize, dice: &mut Dice) -> usize {
        match self.bots.order {
            Order::Fixed => self.list[slot % self.list.len()],
            Order::InTurn => {
                self.count += 1;
                (self.count - 1) % self.bots.kinds.len()
            }
            Order::Random => {
                let kinds = &self.bots.kinds;
                let total: f64 = kinds.iter().map(|kind| kind.weight).sum();
                let mut left = dice.roll() * total;
                let chosen = kinds.iter().position(|kind| {
                    left -= kind.weight;
                    left < 0.0
                });
                chosen.unwrap_or_default()
            }
        }
    }
}

/// A bot that is there.
pub struct Living<'a, R> {
    /// Its number among all that have appeared.
    pub number: u64,
    /// The number of its kind.
    pub kind: usize,
    /// When it appeared.
    born: f64,
    /// Whether it has got the first hit, or needs none.
    is_awake: bool,
    /// The bot.
    pub actor: Actor<'a, R>,
}

/// A place in the list of the bots that are there at the same time.
pub struct Slot<'a, R> {
    /// The bot, if there is one.
    pub bot: Option<Living<'a, R>>,
    /// When the next one appears.
    next: f64,
}

/// Lets bots appear, live and die. All times are those of the game.
pub struct Stage<'a, R> {
    /// The bots.
    bots: &'a Bots,
    /// Each kind in its room, if there is a place for it.
    roles: &'a [Option<Role<'a>>],
    /// How the game treats them.
    manners: Manners<'a, R>,
    /// Whether bots may wait for the first hit.
    can_wait: bool,
    /// Which one appears next.
    choice: Choice<'a>,
    /// The chance for the choice.
    dice: Dice,
    /// The chance for the delays.
    delays: Dice,
    /// The number from which the chance of each bot comes.
    seed: u64,
    /// How many bots have appeared.
    count: u64,
    /// The bots that are there at the same time.
    pub slots: Vec<Slot<'a, R>>,
    /// The body of each of them that others cannot move through, if it has one.
    blockers: Vec<Option<Blocker>>,
}

impl<R: Rule> Slot<'_, R> {
    /// Returns the body of the bot if others cannot move through it.
    fn blocker(&self) -> Option<Blocker> {
        self.bot.as_ref()?.actor.blocker()
    }
}

impl<'a, R: Rule> Stage<'a, R> {
    /// Returns an empty stage. The seed decides about all chance.
    pub fn new(
        bots: &'a Bots,
        roles: &'a [Option<Role<'a>>],
        manners: Manners<'a, R>,
        seed: u64,
        can_wait: bool,
    ) -> Self {
        let mut all = Dice(seed.wrapping_mul(SPREAD));
        let mut next = || all.roll().to_bits();
        let count = if bots.kinds.is_empty() {
            0
        } else {
            bots.count.max(1)
        };
        let slots = (0..count).map(|_| Slot {
            bot: None,
            next: 0.0,
        });
        Self {
            bots,
            roles,
            manners,
            can_wait,
            choice: Choice::new(bots),
            dice: Dice(next()),
            delays: Dice(next()),
            seed: next(),
            count: 0,
            slots: slots.collect(),
            blockers: (0..count).map(|_| None).collect(),
        }
    }

    /// Lets all bots appear for which it is time.
    pub fn fill(&mut self, now: f64) {
        let is_empty = self.slots.iter().all(|slot| slot.bot.is_none());
        for index in 0..self.slots.len() {
            let slot = &self.slots[index];
            let is_due = slot.bot.is_none() && now >= slot.next;
            if is_due && (!self.bots.together || is_empty) {
                self.slots[index].bot = self.cast(index, now);
            }
        }
    }

    /// Lets a bot appear at one of the places of the list, away from the others if that is possible.
    fn cast(&mut self, index: usize, now: f64) -> Option<Living<'a, R>> {
        let kind = self.choice.next(index, &mut self.dice);
        let role = self.roles[kind].as_ref()?;
        self.count += 1;
        let first = self.seed.wrapping_add(self.count.wrapping_mul(TRIES));
        let mut actors = (0..TRIES).map(|number| {
            let seed = first.wrapping_add(number);
            Actor::new(role, seed, self.manners, self.can_wait)
        });
        let mut last = actors.next()?;
        while !is_free(role.bot, &last, &self.slots) {
            let Some(next) = actors.next() else {
                break;
            };
            last = next;
        }
        Some(Living {
            number: self.count,
            kind,
            born: now,
            is_awake: !self.can_wait,
            actor: last,
        })
    }

    /// Tells all bots where the middle of the player is.
    pub fn face(&mut self, player: Point) {
        let bots = self.slots.iter_mut().filter_map(|slot| slot.bot.as_mut());
        bots.for_each(|bot| bot.actor.face(player));
    }

    /// Lets all bots live for a frame. They may die after a time.
    pub fn step(&mut self, now: f64, life: Option<f64>) {
        for (blocker, slot) in self.blockers.iter_mut().zip(&self.slots) {
            *blocker = slot.blocker();
        }
        for index in 0..self.slots.len() {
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
        let Some(living) = slot.bot.take() else {
            return;
        };
        let bot = self.bots.kinds[living.kind].profile.as_ref();
        let delay = bot.map(|bot| bot.value.respawn_delay).unwrap_or_default();
        slot.next = now + draw(delay, &mut self.delays);
    }
}

/// Tells whether a bot is far enough from all others.
fn is_free<R: Rule>(bot: &Bot, actor: &Actor<R>, slots: &[Slot<R>]) -> bool {
    let place = actor.middle();
    let least = bot.free_radius.max(bot.character.hitbox.radius);
    let is_outside = |way: Point| match bot.free_box {
        Some([x, y, z]) => way.x.abs() >= x || way.y.abs() >= y || way.z.abs() >= z,
        None => way.length() >= least,
    };
    let mut others = slots.iter().filter_map(|slot| slot.bot.as_ref());
    others.all(|other| is_outside(other.actor.middle() - place))
}
