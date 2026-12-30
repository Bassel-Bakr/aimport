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
    /// The power of the time with which a way begins and ends.
    pub power: f64,
}

impl Shuttle {
    /// Builds what moves instead of something deadly on a floor: the block that ends the run where the source does, and a plate below it if everybody sees something wider there.
    pub fn all(mover: &Mover, kind: &Kind) -> impl Iterator<Item = Self> + use<> {
        let numbers = &AIMBEAST.zone_movers;
        let half = (mover.reach - width_at(numbers.high)).max(numbers.thinnest);
        let core = Self::new(mover, kind, half, [numbers.plate, numbers.high]);
        let plate = Self::new(mover, kind, mover.look, [0.0, numbers.plate]);
        [Some(core), (mover.look > half).then_some(plate)]
            .into_iter()
            .flatten()
    }

    /// Builds a block with half a width and between two heights above the floor.
    fn new(mover: &Mover, kind: &Kind, half: f64, [low, high]: [f64; 2]) -> Self {
        let size = Point::new(2.0 * half, 2.0 * half, high - low);
        let up = Point::new(0.0, 0.0, f64::midpoint(low, high));
        Self {
            blocks: mover
                .ends
                .map(|place| kind.fill(place + up, Rotation::default(), size)),
            wait: mover.wait,
            time: mover.time,
            power: mover.power,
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
                power: self.power,
            },
        )
    }
}

/// Returns how wide the body of a player who walks is at a height above the floor, as a radius. Its lower end is half a ball.
fn width_at(height: f64) -> f64 {
    let radius = AIMBEAST.common_bodies.player_radius;
    let below = (radius + AIMBEAST.zone_movers.floats - height).clamp(0.0, radius);
    (radius * radius - below * below).sqrt()
}

/// Returns how high above the floor the middle of a bot with a radius has to be, so that no block touches it that ends the run.
pub(crate) fn above(radius: f64) -> f64 {
    AIMBEAST.zone_movers.high + AIMBEAST.zone_movers.gap + radius
}

/// Returns the records that end the run when as many bots are gone as may die in the source, if they do not come back and the player collects them by a touch or has to open doors. The game takes the next one from its list only if there are no more than these left, and an empty list ends the run (`AI_Spawner_Manager` 102 to 154).
pub(crate) fn records(scenario: &Scenario) -> Vec<NamedValue> {
    let bots = &scenario.bots.value;
    let touches = bots
        .kinds
        .iter()
        .map(|kind| kind.profile.as_ref()?.value.touch);
    let mut touches = touches.peekable();
    let has_bots = touches.peek().is_some();
    let are_collected = touches.all(|touch| touch.is_some_and(|touch| !touch.ends));
    let map = scenario.geometry.as_ref();
    let has_doors = map.is_some_and(|map| !map.value.doors.is_empty());
    if !has_bots || !are_collected && !has_doors {
        return Vec::new();
    }
    let Some(kills) = scenario.kills_to_end() else {
        return Vec::new();
    };
    let left = f64::from(bots.count) - kills;
    vec![
        ("SpawningSystem", text("INSTANT")),
        ("Enable Spawn Bots Threshold?", Value::Bool(true)),
        ("Spawn Bots Threshold", Value::Float(left.max(0.0) as f32)),
        ("CycleBotProfiles?", Value::Bool(true)),
        ("OnBotCycleFinished", text("END SESSION")),
        ("KillLimit?", Value::Bool(false)),
    ]
}
