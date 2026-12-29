//! Writes what goes back and forth and ends the run at a touch (docs/porting-followup.md, C-118).
//!
//! A bot cannot do that: its event for a touch does not know what it has touched, so a wall would end the run as well. The player's own body asks each moving block whether it ends the run (`AB_C_Trainer` 65576 to 65696).

#[cfg(test)]
mod tests;

use super::trapdoors::{Turning, container};
use crate::AIMBEAST;
use crate::common::blocks::{Block, Kind};
use crate::file::format::{Tag, Value};
use crate::file::parts::{NamedValue, text};
use contracts::scenario::Scenario;
use contracts::scenario::map::Mover;
use geometry::space::{Point, Rotation};

/// A block that goes back and forth.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Shuttle {
    /// The block at both ends of its way.
    pub blocks: [Block; 2],
    /// Seconds until it leaves the first one.
    pub wait: f64,
    /// Seconds for each way.
    pub time: f64,
}

impl Shuttle {
    /// Builds the block for something that moves. It is so wide that the body of the player touches it where the source says.
    pub fn new(mover: &Mover, kind: &Kind) -> Self {
        let bodies = &AIMBEAST.common_bodies;
        let half = mover.reach - bodies.player_radius;
        let side = 2.0 * half.max(AIMBEAST.zone_movers.thinnest);
        let size = Point::new(side, side, side);
        Self {
            blocks: mover
                .ends
                .map(|place| kind.fill(place, Rotation::default(), size)),
            wait: mover.wait,
            time: mover.time,
        }
    }

    /// Returns its fields. Its timer ends often, because the block only leaves an end when the timer ends after its arrival.
    pub fn fields(&self) -> Vec<Tag> {
        let often = AIMBEAST.zone_movers.often;
        let [first, second] = self.blocks;
        container(
            &first,
            &Turning {
                places: [second, first],
                every: often,
                wait: (self.wait - often).max(0.0),
                time: self.time,
            },
        )
    }
}

/// Returns the records that end the run when as many bots are gone as may die in the source, if the player collects them by a touch. The game takes the next one from its list only if there are no more than these left, and an empty list ends the run (`AI_Spawner_Manager` 102 to 154).
pub(crate) fn records(scenario: &Scenario) -> Vec<NamedValue> {
    let bots = &scenario.bots.value;
    let touches = bots
        .kinds
        .iter()
        .map(|kind| kind.profile.as_ref()?.value.touch);
    let mut touches = touches.peekable();
    let has_bots = touches.peek().is_some();
    if !has_bots || !touches.all(|touch| touch.is_some_and(|touch| !touch.ends)) {
        return Vec::new();
    }
    let count = f64::from(bots.count);
    let left = scenario.kill_limit.value.map_or(0.0, |kills| count - kills);
    vec![
        ("SpawningSystem", text("INSTANT")),
        ("Enable Spawn Bots Threshold?", Value::Bool(true)),
        ("Spawn Bots Threshold", Value::Float(left.max(0.0) as f32)),
        ("CycleBotProfiles?", Value::Bool(true)),
        ("OnBotCycleFinished", text("END SESSION")),
        ("KillLimit?", Value::Bool(false)),
    ]
}
