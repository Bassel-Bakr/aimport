//! A recording that moves a player instead of the player's own keys (docs/porting-followup.md, C-094).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::tape::Tape;
use contracts::scenario::profiles::{Half, Possession, Step};
use geometry::space::Point;
use physics::heights::dice::Dice;
use physics::obstacles::Obstacles;

/// How near in centimetres a wall is that the next direction leads away from.
const NEAR: f64 = 300.0;

/// What a recording lets a player do.
pub(super) struct Reins<'a> {
    /// The recording while it plays.
    tape: Tape<'a>,
    /// Whether it leads away from walls that are near.
    turns: bool,
    /// The chance for the places where it goes on.
    dice: Dice,
    /// How much it leads ahead and to the right, from -1 to 1.
    ways: [f64; 2],
}

impl<'a> Reins<'a> {
    /// Begins the recording of a new life.
    pub(super) fn new(possession: &'a Possession, seed: u64) -> Self {
        Self {
            tape: Tape::new(&possession.recording, 0.0),
            turns: possession.turns,
            dice: Dice(seed),
            ways: [0.0; 2],
        }
    }

    /// Returns how much the recording leads ahead and to the right now, for a player at a place who looks along an
    /// angle.
    pub(super) fn ways(
        &mut self,
        now: f64,
        place: Point,
        yaw: f64,
        obstacles: &Obstacles,
    ) -> [f64; 2] {
        if let Some(step) = self.tape.step(now, &mut self.dice) {
            self.ways = if self.turns {
                away(step, |way| is_near(place, yaw, way, obstacles))
            } else {
                ways(step)
            };
        }
        self.ways
    }
}

/// Returns how much a step leads ahead and to the right.
fn ways(step: Step) -> [f64; 2] {
    let part = |half: Option<Half>| match half {
        None => 0.0,
        Some(Half::There) => 1.0,
        Some(Half::Back) => -1.0,
    };
    [part(step.forward), -part(step.sideways)]
}

/// Returns the same, but leads away from a wall at one side: to the left, else to the right, else behind the player.
fn away(step: Step, is_near: impl Fn([f64; 2]) -> bool) -> [f64; 2] {
    let [ahead, right] = ways(step);
    if is_near([0.0, -1.0]) {
        [ahead, 1.0]
    } else if is_near([0.0, 1.0]) {
        [ahead, -1.0]
    } else if is_near([-1.0, 0.0]) {
        [1.0, right]
    } else {
        [ahead, right]
    }
}

/// Tells whether something is near on the way ahead and to the right.
fn is_near(place: Point, yaw: f64, [ahead, right]: [f64; 2], obstacles: &Obstacles) -> bool {
    let (y, x) = yaw.sin_cos();
    let way = Point::new(ahead * x - right * y, ahead * y + right * x, 0.0);
    obstacles.way(place, way).is_some_and(|way| way < NEAR)
}
