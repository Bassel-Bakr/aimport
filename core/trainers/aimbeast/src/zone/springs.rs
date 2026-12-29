//! Throws a player up who jumps in place again and again, each time to another height (docs/porting-followup.md, C-094).
//!
//! A player of Aimbeast always jumps equally high, but a launch pad draws the speed of each of its throws.

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::zone::things::{PAD, Pad};
use contracts::report::Report;
use contracts::scenario::Scenario;
use contracts::scenario::profiles::Range;
use geometry::space::{Point, Rotation};

/// Reason for a launch pad in place of a recording that only jumps.
const THROWN: &str = "Aimbeast has one height for all jumps of a player, so a launch pad below the feet throws them up, each time to another height as in the source";

/// A scenario whose player a launch pad throws up, and how fast.
#[derive(Debug)]
pub(crate) struct Spring {
    /// The scenario without the recording and without the jumps of the player.
    pub scenario: Scenario,
    /// The speeds that it gives.
    pub speeds: Range,
}

/// Returns the scenario with a launch pad instead of a recording that lets the player jump in place, as soon as they land and to different heights.
pub(crate) fn lay(scenario: &Scenario, report: &mut Report) -> Option<Spring> {
    let player = &scenario.player.as_ref()?.value;
    scenario.geometry.as_ref()?;
    let possession = player.possession.as_ref()?;
    let movement = &player.character.movement;
    let speeds = movement.jump_speed;
    let is_at_once =
        |stands: f64| stands < AIMBEAST.movement_recordings.jump_try * AIMBEAST.zone_springs.soon;
    let jumps = possession.value.stands.is_some_and(is_at_once) && speeds.min < speeds.max;
    if !jumps || movement.speed > 0.0 || movement.gravity <= 0.0 {
        return None;
    }
    report.add_value(possession, Some("a launch pad".to_owned()), &[THROWN]);
    let mut scenario = scenario.clone();
    if let Some(player) = &mut scenario.player {
        player.value.possession = None;
        player.value.character.movement.jump_speed = Range::default();
    }
    Some(Spring { scenario, speeds })
}

impl Spring {
    /// Returns the launch pad below a player whose middle is at a place.
    pub fn pad(&self, middle: Point) -> Pad {
        let (width, height) = (AIMBEAST.zone_springs.width, AIMBEAST.zone_springs.height);
        let feet = middle - Point::new(0.0, 0.0, AIMBEAST.common_bodies.half_player);
        Pad {
            block: PAD.fill(
                feet + Point::new(0.0, 0.0, height / 2.0),
                Rotation::default(),
                Point::new(width, width, height),
            ),
            speed: Point::new(0.0, 0.0, self.speeds.mean()),
            range: (self.speeds.max - self.speeds.min) / 2.0,
            spreads: [0.0; 2],
            is_straight: true,
        }
    }
}
