//! Compares where bots are between a floor and a ceiling, and how fast they move there. This shares
//! nothing with the search of the converter, which compares more than that.

use std::fmt;

use super::flights::Climber;

/// Seconds between two heights that are looked at.
pub(super) const STEP: f64 = 0.2;

/// Seconds of a run, after which the bot appears again.
pub(super) const RUN: f64 = 60.0;

/// Number of runs of each bot.
const RUNS: u64 = 400;

/// A place is near the floor or the ceiling if it is closer than this part of the free height.
const NEAR: f64 = 0.1;

/// A room with a bot in it, whose heights are those of its lowest point above the floor.
#[derive(Debug, Clone, Copy)]
pub struct Stage {
    /// Highest one that it can reach.
    pub room: f64,
    /// Where it appears.
    pub start: f64,
    /// Where pushes away from the floor end, and how far below the highest place those away from the
    /// ceiling do.
    pub reach: [f64; 2],
    /// Acceleration of both, whatever their direction is.
    pub strength: [f64; 2],
}

impl Stage {
    /// Returns the acceleration up of the pushes on a bot with these gaps to the lowest and to the
    /// highest place.
    pub(super) fn lift(&self, gaps: [f64; 2]) -> f64 {
        let [up, down] = [0, 1].map(|end| {
            if gaps[end] < self.reach[end] {
                self.strength[end]
            } else {
                0.0
            }
        });
        up - down
    }

    /// Returns the same room without any pushes.
    pub(super) fn without_pushes(&self) -> Self {
        Self {
            strength: [0.0; 2],
            ..*self
        }
    }
}

/// Where a bot is over a long time, and how fast it moves.
#[derive(Debug, Clone)]
pub struct Habit {
    /// All heights in their order, as parts of the free height.
    heights: Vec<f64>,
    /// All speeds in their order, up and down alike.
    speeds: Vec<f64>,
    /// Shares of the time near the floor, near the ceiling and in the lower half.
    places: [f64; 3],
}

impl fmt::Display for Habit {
    fn fmt(&self, text: &mut fmt::Formatter) -> fmt::Result {
        let [floor, ceiling, lower] = self.places.map(|share| share * 100.0);
        let speed = mean(&self.speeds);
        write!(text, "{floor:5.1} {ceiling:5.1} {lower:5.1} {speed:4.0}")
    }
}

/// Returns the mean of some numbers.
fn mean(numbers: &[f64]) -> f64 {
    numbers.iter().sum::<f64>() / numbers.len() as f64
}

/// Returns the mean difference of two lists of numbers in their order, which are equally long.
fn gap(one: &[f64], other: &[f64]) -> f64 {
    let gaps = one
        .iter()
        .zip(other)
        .map(|(one, other)| (one - other).abs());
    mean(&gaps.collect::<Vec<_>>())
}

impl Habit {
    /// Plays a bot and looks at it.
    pub fn new(bot: &Climber, stage: &Stage) -> Self {
        let runs: Vec<_> = (0..RUNS).map(|run| bot.heights(stage, run)).collect();
        let speeds = runs.iter().flat_map(|run| run.windows(2));
        let mut speeds: Vec<_> = speeds.map(|it| (it[1] - it[0]).abs() / STEP).collect();
        let heights = runs.iter().flatten().map(|height| height / stage.room);
        let mut heights: Vec<_> = heights.collect();
        heights.sort_by(f64::total_cmp);
        speeds.sort_by(f64::total_cmp);
        let share = |is_there: &dyn Fn(f64) -> bool| {
            let count = heights.iter().filter(|height| is_there(**height)).count();
            count as f64 / heights.len() as f64
        };
        let places = [
            share(&|height| height < NEAR),
            share(&|height| height > 1.0 - NEAR),
            share(&|height| height < 0.5),
        ];
        Self {
            heights,
            speeds,
            places,
        }
    }

    /// Returns how different another bot is in percent: its heights, its speeds and its time at each
    /// place.
    pub fn gap(&self, other: &Self) -> f64 {
        let heights = 2.0 * gap(&self.heights, &other.heights);
        let speeds = gap(&self.speeds, &other.speeds) / (4.0 * mean(&self.speeds));
        let places = self.places.iter().zip(&other.places);
        let places: f64 = places.map(|(one, other)| (one - other).abs()).sum();
        100.0 * (heights + speeds + places)
    }
}
