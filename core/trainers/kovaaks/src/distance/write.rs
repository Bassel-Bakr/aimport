//! Writes the distance of bots that move from one end of it to the other.

use crate::distance::search::{Plan, Target, Times};
use crate::distance::walls::Walled;
use contracts::Effort;
use contracts::scenario::profiles::{Bot, Movement, Pattern};
use contracts::trainer::Search;
use physics::distances::Keeper;
use physics::distances::crossing::Sweep;

/// Reason for a bot that turns around at other places.
const CROSSES: &str = "KovaaKs turns it around by its times and not at the ends of its distance, so it gets the time of the way between them";

/// Reason for a bot with other settings.
const ADAPTED: &str = "KovaaKs turns it around by its times and not at the ends of its distance, so it has other ends and times, with which it moves about like before";

/// Reason for a bot that ends of a distance turn around.
const WALLED: &str = "only walls at its sides turn a bot around in KovaaKs, so ends of its distance from the player do that instead of the walls ahead of it and behind it";

/// Lets a bot move through its distance like in the source with each of its patterns, as well as its times can do that. One
/// that walls turn around ahead of it and behind it gets a distance for that.
pub(crate) fn fit(bot: &mut Bot, walled: Vec<Option<Walled>>, effort: Effort) {
    let movement = &bot.character.movement;
    for (pattern, walled) in bot.patterns.iter_mut().zip(walled) {
        if let Some(Times { ends, swing }) = walled.and_then(|walled| walled.find()) {
            pattern.caveats.push(WALLED);
            pattern.value.distance = Some(ends);
            pattern.value.forward = Some(swing);
        }
    }
    for pattern in &mut bot.patterns {
        let Some(target) = target(&pattern.value, movement, effort) else {
            continue;
        };
        let found = target.and_then(|target| target.find());
        pattern.caveats.push(found.map_or(CROSSES, |_| ADAPTED));
        if let Some(Times { ends, swing }) = found {
            pattern.value.distance = Some(ends);
            pattern.value.forward = Some(swing);
        }
    }
}

/// Returns the searches for the patterns of a bot.
pub(crate) fn searches(bot: &Bot, effort: Effort) -> impl Iterator<Item = Search> {
    let movement = &bot.character.movement;
    let targets = bot.patterns.iter();
    let targets = targets.filter_map(move |it| target(&it.value, movement, effort)?);
    targets.map(|target| Search {
        key: target.key(),
        run: Box::new(move || _ = target.find()),
    })
}

/// Returns what to search for if a bot moves from one end of its distance to the other with a pattern. There may be nothing
/// better than the formula.
fn target(pattern: &Pattern, movement: &Movement, effort: Effort) -> Option<Option<Target>> {
    let (sweep, own) = Sweep::of(pattern)?;
    let formula = Times {
        ends: sweep.ends,
        swing: pattern.forward?,
    };
    if sweep.ends.min >= sweep.ends.max {
        return None;
    }
    let keeper = Keeper::new(pattern, movement);
    Some(keeper.zip(Plan::new(effort)).map(|(keeper, plan)| Target {
        keeper,
        sweep,
        own,
        formula,
        plan,
    }))
}
