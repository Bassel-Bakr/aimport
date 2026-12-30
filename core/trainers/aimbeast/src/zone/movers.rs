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
use geometry::maths::Maths;
use geometry::space::{Point, Rotation};

/// A block that goes from place to place.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Shuttle {
    /// Where it is at first.
    pub first: Block,
    /// Where it goes from there, and when.
    pub turning: Turning,
}

impl Shuttle {
    /// Builds what moves instead of something deadly on a floor: the block that ends the run where the source does, and a plate below it if everybody sees something wider there.
    pub fn all(mover: &Mover, kind: &Kind) -> Vec<Self> {
        let numbers = &AIMBEAST.zone_movers;
        let half = (mover.reach - width_at(numbers.high)).max(numbers.thinnest);
        let mut all = Self::pair(mover, kind, half, [numbers.plate, numbers.high]);
        if mover.look > half {
            all.extend(Self::pair(mover, kind, mover.look, [0.0, numbers.plate]));
        }
        all
    }

    /// Builds a block with half a width and between two heights above the floor. If it does not turn soon, another one stands in for it until its second turn, because none can begin in the middle of its way.
    fn pair(mover: &Mover, kind: &Kind, half: f64, [low, high]: [f64; 2]) -> Vec<Self> {
        let size = Point::new(2.0 * half, 2.0 * half, high - low);
        let up = Point::new(0.0, 0.0, f64::midpoint(low, high));
        let block = |place: Point| kind.fill(place + up, Rotation::default(), size);
        let [turn, end] = mover.ends;
        if mover.wait <= AIMBEAST.zone_movers.patience {
            return vec![Self::steady(mover, block(turn), mover.ends.map(block))];
        }
        let sunk = block(end - Point::new(0.0, 0.0, AIMBEAST.zone_movers.sunk));
        vec![
            Self::opening(mover, block, sunk),
            Self::steady(mover, sunk, mover.ends.map(block)),
        ]
    }

    /// Builds what is at the second end one way after the first turn, and goes back and forth from then on. Its timer goes on by itself, so no way begins later because the one before took a frame longer. The time that it is faster is half before and half after each way. The timer ends in between so rarely that its end before the right one is still on the way.
    fn steady(mover: &Mover, first: Block, [turn, end]: [Block; 2]) -> Self {
        let spare = AIMBEAST.zone_movers.spare;
        let every = mover.time / (mover.time / (2.0 * spare)).floor().max(1.0);
        let time = (mover.time - spare).max(mover.time / 2.0);
        Self {
            first,
            turning: Turning {
                places: vec![end, turn],
                repeats: true,
                every,
                wait: (mover.wait + (mover.time - time) / 2.0 - every).max(0.0),
                time,
                power: mover.power,
            },
        }
    }

    /// Builds what moves until the second turn: from where the source is at first over both ends, and then away.
    fn opening(mover: &Mover, block: impl Fn(Point) -> Block, sunk: Block) -> Self {
        let (steps, time) = steps(mover);
        let place = |step: usize| {
            let passed = time * step as f64 - mover.wait;
            let is_end = step == steps;
            block(if is_end {
                mover.ends[1]
            } else {
                place_at(mover, passed)
            })
        };
        Self {
            first: place(0),
            turning: Turning {
                places: (1..=steps).map(place).chain([sunk]).collect(),
                repeats: false,
                every: AIMBEAST.zone_movers.often,
                wait: 0.0,
                time,
                power: 1.0,
            },
        }
    }

    /// Returns all places where it is.
    pub fn blocks(&mut self) -> impl Iterator<Item = &mut Block> {
        [&mut self.first]
            .into_iter()
            .chain(&mut self.turning.places)
    }

    /// Returns its fields.
    pub fn fields(&self) -> Vec<Tag> {
        container(&self.first, &self.turning)
    }
}

/// Returns in how many equal steps something gets to its second turn, one of which ends at the first turn, and how many seconds each of them takes. The fewest are best that meet the second turn well enough.
fn steps(mover: &Mover) -> (usize, f64) {
    let numbers = &AIMBEAST.zone_movers;
    let all = mover.wait + mover.time;
    let choices = (1..=numbers.steps).map(|parts| {
        let time = mover.wait / parts as f64;
        let steps = (all / time).round();
        ((steps * time - all).abs(), steps as usize, time)
    });
    let choices: Vec<_> = choices.collect();
    let mut good = choices.iter().filter(|it| it.0 <= numbers.uneven);
    let best = choices
        .iter()
        .min_by(|one, other| one.0.total_cmp(&other.0));
    let chosen = good.next().or(best);
    chosen.map_or((1, mover.wait), |(_, steps, time)| (*steps, *time))
}

/// Returns where something is so many seconds after its first turn, or before it, but not more than one way.
fn place_at(mover: &Mover, passed: f64) -> Point {
    let [turn, end] = mover.ends;
    let part = (passed.abs() / mover.time).min(1.0);
    let half = (2.0 * part.min(1.0 - part)).power(mover.power) / 2.0;
    let part = if part < 0.5 { half } else { 1.0 - half };
    turn + (end - turn) * part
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
