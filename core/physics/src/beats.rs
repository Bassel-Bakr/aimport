//! How long it takes from one push of a bot to the next one, if the bot tries it at a beat (docs/game-logic.md).

use crate::PHYSICS;
use crate::falls::Fall;
use crate::heights::dice::Dice;
use contracts::scenario::profiles::{Boost, Movement, Range};

#[cfg(test)]
mod tests;

/// Returns the time from a push of a bot to the next one, from the shortest one to one that is as far above the mean. A try in the air
/// is lost if the push only comes on the ground, and so is each one without luck.
pub fn between(boost: &Boost, movement: &Movement) -> Range {
    let Some(chance) = boost.beat else {
        return boost.pause;
    };
    let interval = boost.pause;
    let fall = Fall::new(movement, 0.0, boost.speed).filter(|_| !boost.in_air);
    let flight = fall.map_or(0.0, |fall| fall.time());
    let first = if flight <= interval.min {
        interval
    } else {
        after(interval, flight)
    };
    let late = interval.mean() * (chance.recip() - 1.0);
    Range::new(first.min, first.max + 2.0 * late)
}

/// Returns when a timer that begins anew at each end ends for the first time after a flight that is longer than its shortest time, from
/// the earliest moment to one that is as far after the mean.
fn after(interval: Range, flight: f64) -> Range {
    if interval.min == interval.max {
        let end = interval.max * (flight / interval.max).ceil();
        return Range::new(end, end);
    }
    let mut dice = Dice(0);
    let ends = (0..PHYSICS.beats.events).map(|_| {
        let mut end = 0.0;
        while end < flight {
            end += dice.within(interval);
        }
        end
    });
    let mean = ends.sum::<f64>() / PHYSICS.beats.events as f64;
    Range::new(flight, 2.0 * mean - flight)
}
