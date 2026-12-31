//! Lets bots keep a single distance calmly (docs/porting-followup.md, C-038).
//!
//! A bot of the source whose shortest and longest distance are the same is never exactly there, so it holds the key for ahead or for back all the time. Both take their part of its speed,
//! and it trembles by a few centimetres. A bot of Aimbeast cannot do that, because the game does not look at an end for 0.05 s after it has turned there, so it would swing by half a metre. With some room, it only corrects itself now and then.

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use contracts::scenario::Scenario;
use contracts::scenario::profiles::{Bot, Directions, Pattern, Range};
use geometry::maths::Maths;
use physics::walking::weighed;

/// Reason for a bot with a little room.
const CALM: &str = "it holds the key for ahead or back all the time to keep a single distance. Here it only does that now and then. It is as slow to its sides as before, which changes its highest speed";

/// Returns a scenario whose bots have some room for their single distance, or nothing if there are none.
pub(crate) fn settle(scenario: &Scenario) -> Option<Scenario> {
    let mut new = scenario.clone();
    let mut is_changed = false;
    let bots = new.bots.value.kinds.iter_mut();
    let bots = bots.filter_map(|kind| kind.profile.as_mut());
    for bot in bots.filter(|bot| is_tight(&bot.value)) {
        loosen(&mut bot.value);
        bot.caveats.push(CALM);
        is_changed = true;
    }
    is_changed.then_some(new)
}

/// Tells whether a pattern goes to its sides at a single distance. A bot that never gets there always holds the same key, here as well.
fn is_single(pattern: &Pattern) -> bool {
    let keeps = pattern.arrives && pattern.single_distance().is_some();
    keeps && pattern.sideways.is_some() && pattern.forward.is_none()
}

/// Tells whether a bot moves like that with all of its patterns, or with some of them if it is as fast to its sides as in all directions.
fn is_tight(bot: &Bot) -> bool {
    let mut patterns = bot.patterns.iter().map(|pattern| &pattern.value);
    let is_even = bot.character.movement.directions.sideways == 1.0;
    let all = patterns.clone().all(is_single);
    let any = patterns.any(is_single);
    any && (all || is_even) && bot.character.movement.speed > 0.0
}

/// Returns which part of its speed a bot has to its sides while it holds the key for ahead or for back, in turns. Its factor for the sides alone does not count then, and there is another one for
/// back and a side together (docs/porting-followup.md, C-038).
fn part(directions: &Directions) -> f64 {
    let aside = |key: f64, factor: f64| {
        let [along, aside, _] = weighed(directions, [key, 1.0, 0.0]);
        factor * aside / along.hypotenuse(aside)
    };
    f64::midpoint(aside(1.0, 1.0), aside(-1.0, directions.back_sideways))
}

/// Returns for how many seconds the game does not look at an end of the distance again after a bot has turned there (`AB_M_BOT` 6865 and 6957).
pub(crate) fn blind() -> f64 {
    AIMBEAST.distance_tight.blind
}

/// Gives a bot the speed to its sides that two keys leave it, for the share of its time in which it holds both, and room that is as wide as it gets ahead or back with two keys while the game does not look at an end where it has just turned. With less, it could leave at both ends within that time.
fn loosen(bot: &mut Bot) {
    let shares = bot.patterns.iter().map(|pattern| {
        let share = bot.share(&pattern.value);
        let is_single = is_single(&pattern.value);
        [share, if is_single { share } else { 0.0 }]
    });
    let [all, single] = shares.fold([0.0; 2], |sum, one| [sum[0] + one[0], sum[1] + one[1]]);
    let movement = &mut bot.character.movement;
    let lost = 1.0 - part(&movement.directions);
    let often = if all > 0.0 { single / all } else { 1.0 };
    movement.speed *= 1.0 - lost * often;
    movement.directions.sideways = 1.0;
    let along = movement.speed / 2.0_f64.sqrt();
    let room = along * blind() / 2.0;
    let patterns = bot.patterns.iter_mut().map(|pattern| &mut pattern.value);
    for pattern in patterns.filter(|pattern| is_single(pattern)) {
        pattern.distance = pattern
            .distance
            .map(|it| Range::new(it.min - room, it.min + room));
    }
}
