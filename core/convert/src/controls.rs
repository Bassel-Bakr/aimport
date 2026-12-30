//! Keeps the way in which a scenario is played (docs/porting-followup.md, C-122).
//!
//! Each step that changes a scenario for another game goes through here. If the player needed other keys after it than before, it would not be the same scenario any more.

#[cfg(test)]
mod tests;

use contracts::controls::Controls;
use contracts::report::Report;
use contracts::scenario::Scenario;

/// Reason for a change that was taken back.
const LEFT_OUT: &str =
    "a change for the new game is left out, because the player would need other keys than before";

/// Lets a step change a scenario and its report. If the player needs other keys after it, the step has to say why, which the report shows. Without a reason, all of that is taken back, and the report says so.
pub(crate) fn keep(
    scenario: &mut Scenario,
    report: &mut Report,
    step: impl FnOnce(&mut Scenario, &mut Report) -> Option<&'static str>,
) {
    let old = (scenario.clone(), report.clone());
    let reason = step(scenario, report);
    if Controls::of(&old.0) == Controls::of(scenario) {
        return;
    }
    if reason.is_none() {
        (*scenario, *report) = old;
    }
    if let Some(player) = &mut scenario.player {
        player.caveats.push(reason.unwrap_or(LEFT_OUT));
    }
}
