//! The bots that are there at the same time, which appear, live and die (docs/app.md).

mod play;
#[cfg(test)]
mod tests;

use crate::zones::actor::{Actor, Manners, Past};
use crate::zones::crowd::Blocker;
use crate::zones::role::Role;
use contracts::scenario::{Bots, Order};
use geometry::space::Point;
use physics::PHYSICS;

use physics::heights::dice::Dice;
use physics::walls::Rule;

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
                let total: f64 = kinds.iter().map(|kind| kind.weight_at(slot)).sum();
                let mut left = dice.roll() * total;
                let chosen = kinds.iter().position(|kind| {
                    left -= kind.weight_at(slot);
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
    /// The number of its last kind, and what a bot of that takes from its last life.
    past: Option<(usize, Past)>,
    /// Whether a bot has already been there.
    was_used: bool,
    /// The group of its last bot, and the time that this one waits once all bots of the group are dead.
    group: Option<(i32, f64)>,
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
        let mut all = Dice(seed.wrapping_mul(PHYSICS.distances.spread));
        let mut next = || all.roll().to_bits();
        let count = if bots.kinds.is_empty() {
            0
        } else {
            bots.count.max(1)
        };
        let slots = (0..count).map(|_| Slot {
            bot: None,
            next: 0.0,
            past: None,
            was_used: false,
            group: None,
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
}
