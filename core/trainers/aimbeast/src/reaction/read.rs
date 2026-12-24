//! Reads how hits turn a bot around.

use crate::common::events::read::Event;
use crate::common::events::read::take;
use crate::reaction::write::ON_HIT;
use crate::reaction::write::TURNS;
use contracts::model::Sourced;
use contracts::model::profiles::Pattern;
use contracts::model::profiles::Range;
use contracts::model::profiles::Reaction;

/// Takes the first event with which hits turn a bot around out of a list, and adds it to every
/// movement profile that moves the bot in these directions.
pub(crate) fn read(events: &mut Vec<Event>, patterns: &mut [Sourced<Pattern>]) {
    let moves = |pattern: &Pattern, it: Reaction| pattern.turned_swing(it.change).is_some();
    let found = take(events, |event| {
        let is_used = |it: &Reaction| patterns.iter().any(|pattern| moves(&pattern.value, *it));
        reaction(event).filter(is_used)
    });
    for pattern in patterns {
        let pattern = &mut pattern.value;
        pattern.reaction = found.filter(|it| moves(pattern, *it));
    }
}

/// Returns the reaction to hits that an event is, if it ever turns the bot around.
fn reaction(event: &Event) -> Option<Reaction> {
    let mut turns = TURNS.into_iter();
    let (change, _) = turns.find(|(_, effect)| event.is([ON_HIT, effect]))?;
    (event.chance > 0.0).then(|| Reaction {
        change,
        chance: event.chance,
        delay: Range::default(),
        cooldown: 0.0,
        damage: 0.0,
        memory: 0.0,
    })
}
