//! Lets bots that never die appear in the order of their places, at once and each exactly once (docs/porting-followup.md, C-115).
//!
//! The game takes the next bot from one list, and waits for a free spawn point of that one if it has none. If nobody dies, that is for good. So chance must
//! not choose the bots here.

#[cfg(test)]
mod tests;

use contracts::scenario::profiles::Range;
use contracts::scenario::{BotKind, Bots, Order, Scenario};

/// Tells whether none of the bots ever dies, so that each one only appears once.
pub(crate) fn appear_once<'a>(mut kinds: impl Iterator<Item = &'a BotKind>) -> bool {
    let characters = |kind: &'a BotKind| kind.profile.as_ref().map(|bot| &bot.value.character);
    kinds.all(|kind| characters(kind).is_some_and(|it| it.invincible && it.life().is_none()))
}

/// Returns the scenario in which several bots that never die appear without a wait, and in the order of their places if each of these has a single bot.
pub(crate) fn line_up(scenario: &Scenario) -> Option<Scenario> {
    let bots = &scenario.bots.value;
    if bots.count < 2 || !appear_once(bots.kinds.iter()) {
        return None;
    }
    let mut new = scenario.clone();
    if let Some(kinds) = in_places(bots) {
        (new.bots.value.kinds, new.bots.value.order) = (kinds, Order::InTurn);
    }
    for bot in new
        .bots
        .value
        .kinds
        .iter_mut()
        .filter_map(|kind| kind.profile.as_mut())
    {
        (bot.value.respawn_delay, bot.value.hidden) = (Range::default(), 0.0);
    }
    Some(new)
}

/// Returns the bot of each place, one after the other. There is nothing if a list already says which bots come, or if chance does at one of the places.
fn in_places(bots: &Bots) -> Option<Vec<BotKind>> {
    if !matches!(bots.order, Order::Fixed | Order::Random) {
        return None;
    }
    let only = |place: usize| {
        let mut kinds = bots
            .kinds
            .iter()
            .filter(move |kind| kind.weight_at(place) > 0.0);
        let first = kinds.next()?;
        let alone = BotKind {
            weight: 1.0,
            places: Vec::new(),
            ..first.clone()
        };
        kinds.next().is_none().then_some(alone)
    };
    (0..usize::try_from(bots.count).ok()?).map(only).collect()
}
