//! Lets bots that have not found the player keep to others of their team (docs/porting-followup.md, C-071).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::{Living, Stage};
use physics::walls::Rule;

impl<R: Rule> Stage<'_, R> {
    /// Tells a bot that has not found the player where the one of its team is to which it keeps its distance. It takes
    /// one by chance, and another one from the next frame on after that has died.
    pub(super) fn follow(&mut self, index: usize) {
        let lost = self.slots[index].bot.as_ref();
        let lost = lost.filter(|living| living.actor.is_lost());
        let Some(last) = lost.map(|living| living.mate) else {
            return;
        };
        let place = match last {
            Some(number) => self.place_of(number),
            None => self.any_mate(index),
        };
        let mate = place.and_then(|place| self.slots[place].bot.as_ref());
        let mate = mate.map(|mate| (mate.number, mate.actor.middle()));
        if let Some(living) = &mut self.slots[index].bot {
            living.mate = mate.map(|(number, _)| number);
            living.actor.keep_to(mate.map(|(_, middle)| middle));
        }
    }

    /// Returns the place in the list of the bot with a number, if that still lives.
    fn place_of(&self, number: u64) -> Option<usize> {
        let mut bots = self.slots.iter().map(|slot| slot.bot.as_ref());
        bots.position(|bot| bot.is_some_and(|bot| bot.number == number))
    }

    /// Chooses one of the others that live and are in the team of a bot. All of them have the same chance.
    fn any_mate(&mut self, index: usize) -> Option<usize> {
        let count = self.mates(index).count();
        if count == 0 {
            return None;
        }
        let chosen = (self.company.roll() * count as f64) as usize;
        self.mates(index).nth(chosen.min(count - 1))
    }

    /// Returns the places in the list of the others that live and are in the team of a bot.
    fn mates(&self, index: usize) -> impl Iterator<Item = usize> {
        let own = self.slots[index].bot.as_ref();
        let own = own.and_then(|living| self.team(living));
        let slots = self.slots.iter().enumerate();
        let others = slots.filter(move |(place, _)| *place != index);
        let teams = others.map(|(place, slot)| {
            let bot = slot.bot.as_ref();
            (place, bot.and_then(|living| self.team(living)))
        });
        teams.filter_map(move |(place, team)| (team.is_some() && team == own).then_some(place))
    }

    /// Returns the number of a bot's team, if others can be in it too.
    fn team(&self, living: &Living<R>) -> Option<i32> {
        let bot = self.bots.kinds[living.kind].profile.as_ref()?;
        bot.value.team
    }
}
