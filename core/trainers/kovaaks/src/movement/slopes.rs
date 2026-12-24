//! Says which slopes characters can walk on.

use contracts::scenario::profiles::Movement;
use contracts::scenario::{Scenario, map};
use physics::obstacles::Obstacles;

/// Steepest slope in degrees that anybody walks up (docs/porting-followup.md, C-083).
pub(crate) const STEEPEST_SLOPE: f64 = 44.765;

/// Reason for a map with a slope that is a floor in only one of the games.
const OTHER_SLOPES: &str = "KovaaKs lets everybody walk up slopes of up to 44.8 degrees, so some of this map can be \
                            walked up by others than before";

/// Returns the reason for a map with a slope that somebody only walks up before or after the conversion.
pub(crate) fn slope_loss(map: &map::Map, scenario: &Scenario) -> Option<&'static str> {
    let bots = scenario.bots.value.kinds.iter();
    let bots = bots.filter_map(|kind| Some(&kind.profile.as_ref()?.value.character));
    let player = scenario.player.iter().map(|player| &player.value.character);
    let mut walkers = bots.chain(player).map(|character| &character.movement);
    let obstacles = Obstacles::of(map);
    let is_changed = |movement: &Movement| {
        let old = movement.steepest_slope;
        let limits = [old.min(STEEPEST_SLOPE), old.max(STEEPEST_SLOPE)];
        movement.speed > 0.0 && !movement.floats() && obstacles.has_slope(limits)
    };
    walkers.any(is_changed).then_some(OTHER_SLOPES)
}
