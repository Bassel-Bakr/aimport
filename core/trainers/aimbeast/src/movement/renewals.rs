//! Gives bots whose times begin anew with each movement profile the times that their ways really take
//! (docs/porting-followup.md, C-013). Here, a way goes on with its own time when the profile changes.

#[cfg(test)]
mod tests;

use contracts::scenario::profiles::{Bot, Half, Pattern, Swing};
use contracts::scenario::{Scenario, Sourced};
use simulation::renewals::real_ways;

/// What the report says about them.
pub(crate) const ANEW: &str = "the time of a way began anew at each end of the time of the movement profile, so the \
                               ways get the times that this leads to, which are spread a bit differently";

/// Returns a scenario whose bots have the real times of their ways, or nothing if all have them already.
pub(crate) fn settle(scenario: &Scenario) -> Option<Scenario> {
    let mut bots = scenario.bots.value.kinds.iter();
    if !bots.any(|kind| kind.profile.as_ref().is_some_and(|bot| renews(&bot.value))) {
        return None;
    }
    let mut scenario = scenario.clone();
    let kinds = scenario.bots.value.kinds.iter_mut();
    for bot in kinds.filter_map(|kind| kind.profile.as_mut()) {
        if renews(&bot.value) {
            settle_bot(&mut bot.value);
        }
    }
    Some(scenario)
}

/// Tells whether the times of a bot begin anew with one of its patterns.
fn renews(bot: &Bot) -> bool {
    let mut patterns = bot.patterns.iter();
    patterns.any(|pattern| pattern.value.renewal.is_some())
}

/// Gives a bot the real times of its ways.
fn settle_bot(bot: &mut Bot) {
    let ways = real_ways(bot);
    let is_alone = bot.patterns.len() == 1;
    for (pattern, [sideways, forward]) in bot.patterns.iter_mut().zip(ways) {
        let own = &mut pattern.value;
        if let Some(upright) = own.upright() {
            if sideways != Some(upright) {
                pattern.caveats.push(ANEW);
            }
            own.upward = sideways;
        } else {
            settle_level(pattern, [sideways, forward]);
        }
        let own = &mut pattern.value;
        own.renewal = None;
        own.time = own.time.filter(|_| !is_alone);
    }
}

/// Gives a pattern that moves on the level the real times of its ways to the sides and ahead. A movement along a slope keeps
/// both of its parts together.
fn settle_level(pattern: &mut Sourced<Pattern>, [sideways, forward]: [Option<Swing>; 2]) {
    let own = &mut pattern.value;
    if [own.sideways, own.forward] != [sideways, forward] {
        pattern.caveats.push(ANEW);
    }
    if let Some(half) = own.slope {
        own.upward = sideways.or(forward).map(|swing| along(swing, half));
    }
    (own.sideways, own.forward) = (sideways, forward);
}

/// Returns the movement up and down that comes with a level one, whose first half has one of its own halves.
fn along(swing: Swing, half: Half) -> Swing {
    match half {
        Half::There => swing,
        Half::Back => Swing {
            there: swing.back,
            back: swing.there,
            ..swing
        },
    }
}
