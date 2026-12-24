//! Ends a run after some misses: a shot that misses explodes at the wall behind and kills the player,
//! who has one life for each miss (docs/porting-followup.md, C-064).

use contracts::scenario::Scenario;

/// Reason for a run that ends after a miss.
const DEADLY: &str = "a shot that misses explodes at the wall behind and kills the player, so shots are very \
                      fast projectiles, and the last miss may also kill the bots around";

/// Reason for a run that had no limit for the deaths of the player.
const MORTAL: &str =
    "the run now ends when the player has no life left, whatever takes the last one";

/// Reason for a player whom nothing hurts in the source.
pub(crate) const HURT: &str = "the player can be hurt, because a miss has to kill it";

/// Reason for a player who may miss more than once.
const AGAIN: &str = "each miss before the last one puts the player back to a spawn point and also kills \
                     the bots around";

/// Returns the lives of the player, or 0 if nothing limits them.
pub(crate) fn lives(scenario: &Scenario) -> f64 {
    let limits = [scenario.player_lives.value, scenario.miss_limit.value];
    let limits = limits.into_iter().flatten();
    limits.min_by(f64::total_cmp).unwrap_or_default()
}

/// Says how a run ends after some misses, if it does.
pub(crate) fn reasons(scenario: &Scenario) -> Vec<&'static str> {
    let limit = scenario.miss_limit.value;
    let reasons = [
        (limit.is_some(), DEADLY),
        (
            limit.is_some() && scenario.player_lives.value.is_none(),
            MORTAL,
        ),
        (limit.is_some_and(|limit| limit > 1.0), AGAIN),
    ];
    let reasons = reasons.into_iter().filter(|(is_true, _)| *is_true);
    reasons.map(|(_, reason)| reason).collect()
}
