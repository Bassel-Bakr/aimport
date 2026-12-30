//! Lets bots go back that always do so because of others of their team (docs/porting-followup.md, C-071).
//!
//! A bot of the source that does not know the player keeps its distances to another one of its team. A bot of Aimbeast only keeps one to the player. If the shortest distance is longer than the whole map, both mean that the bot always goes back.

#[cfg(test)]
mod tests;

use contracts::scenario::Scenario;
use contracts::scenario::map::Map;
use contracts::scenario::profiles::Pattern;
use geometry::space::bounds;

/// Returns a scenario whose bots keep such a distance to the player instead, if there are some.
pub(crate) fn retreat(scenario: &Scenario) -> Option<Scenario> {
    let across = across(&scenario.geometry.as_ref()?.value)?;
    let is_endless = |pattern: &Pattern| {
        let mates = pattern.mate_distance;
        pattern.distance.is_none() && mates.is_some_and(|distance| distance.min > across)
    };
    let mut new = scenario.clone();
    let mut is_changed = false;
    let kinds = new.bots.value.kinds.iter_mut();
    let bots = kinds.filter_map(|kind| kind.profile.as_mut());
    for pattern in bots.flat_map(|bot| &mut bot.value.patterns) {
        let pattern = &mut pattern.value;
        if is_endless(pattern) {
            pattern.distance = pattern.mate_distance.take();
            is_changed = true;
        }
    }
    is_changed.then_some(new)
}

/// Returns the longest way across a map, if anything is in it.
fn across(map: &Map) -> Option<f64> {
    let corners = map.solids.iter().flat_map(|solid| solid.bodies().concat());
    let corners: Vec<_> = corners.collect();
    let (low, high) = bounds(&corners);
    (!corners.is_empty()).then(|| (high - low).length())
}
