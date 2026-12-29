//! Writes the distance of bots that move from one end of it to the other.

use crate::distance::search::{Plan, Target, Times};
use crate::distance::walls::Walled;
use contracts::Effort;
use contracts::scenario::profiles::{Bot, Directions, Movement, Pattern};
use contracts::trainer::Search;
use physics::distances::Keeper;
use physics::distances::crossing::Sweep;
use simulation::judge::Judge;
use std::iter;

/// Reason for a bot that turns around at other places.
const CROSSES: &str = "KovaaKs turns it around by its times and not at the ends of its distance, so it gets the time of the way between them";

/// Reason for a bot with other settings.
const ADAPTED: &str = "KovaaKs turns it around by its times and not at the ends of its distance, so it has other ends and times, with which it moves about like before";

/// Reason for a bot that ends of a distance turn around.
const WALLED: &str = "only walls at its sides turn a bot around in KovaaKs, so ends of its distance from the player do that instead of the walls ahead of it and behind it";

/// Lets a bot move through its distance like in the source with each of its patterns, as well as its times can do that. One
/// that walls turn around ahead of it and behind it gets a distance for that. Each pattern with jumps has a judge. The part is how far the
/// new bot moves ahead and back for each part sideways. Returns whether that part has to stay for some new times.
pub(crate) fn fit(
    bot: &mut Bot,
    walled: Vec<Option<Walled>>,
    jumping: Vec<Option<Judge>>,
    part: f64,
    effort: Effort,
) -> bool {
    let movement = &bot.character.movement;
    let mut is_adapted = false;
    for (pattern, walled) in bot.patterns.iter_mut().zip(walled) {
        if let Some(Times { ends, swing }) = walled.and_then(|walled| walled.find()) {
            pattern.caveats.push(WALLED);
            pattern.value.distance = Some(ends);
            pattern.value.forward = Some(swing);
        }
    }
    let judges = jumping.into_iter().chain(iter::repeat(None));
    for (pattern, judge) in bot.patterns.iter_mut().zip(judges) {
        let Some(target) = target(&pattern.value, movement, judge, part, effort) else {
            continue;
        };
        let found = target.and_then(|target| target.find());
        is_adapted |= found.is_some();
        pattern.caveats.push(found.map_or(CROSSES, |_| ADAPTED));
        if let Some(Times { ends, swing }) = found {
            pattern.value.distance = Some(ends);
            pattern.value.forward = Some(swing);
        }
    }
    is_adapted
}

/// Returns the searches for the patterns of a bot, which moves this far ahead and back for each part sideways when it is written.
pub(crate) fn searches(
    bot: &Bot,
    jumping: Vec<Option<Judge>>,
    part: f64,
    effort: Effort,
) -> impl Iterator<Item = Search> {
    let movement = &bot.character.movement;
    let judges = jumping.into_iter().chain(iter::repeat(None));
    let targets = bot.patterns.iter().zip(judges);
    let targets =
        targets.filter_map(move |(it, judge)| target(&it.value, movement, judge, part, effort)?);
    targets.map(|target| Search {
        key: target.key(),
        run: Box::new(move || _ = target.find()),
    })
}

/// Returns what to search for if a bot moves from one end of its distance to the other with a pattern. There may be nothing
/// better than the formula. A judge plays it if it jumps. The part is how far the new bot moves ahead and back for each part sideways.
fn target(
    pattern: &Pattern,
    movement: &Movement,
    judge: Option<Judge>,
    part: f64,
    effort: Effort,
) -> Option<Option<Target>> {
    let (sweep, own) = Sweep::of(pattern)?;
    let formula = Times {
        ends: sweep.ends,
        swing: pattern.forward?,
    };
    if sweep.ends.min >= sweep.ends.max {
        return None;
    }
    let directions = Directions {
        ahead_part: part,
        back_part: part,
        ..movement.directions
    };
    let written = Movement {
        directions,
        ..movement.clone()
    };
    let [keeper, written] = [movement, &written].map(|it| Keeper::new(pattern, it));
    let keepers = keeper.zip(written).zip(Plan::new(effort));
    Some(keepers.map(|((keeper, written), plan)| Target {
        keeper,
        written: written.body,
        sweep,
        own,
        formula,
        judge,
        plan,
    }))
}
