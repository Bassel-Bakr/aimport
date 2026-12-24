//! Movement of a bot that somebody saves for a game (docs/app.md).

use crate::Part;
use crate::scene::Press;
use geometry::space::Point;

/// What a bot did for a while.
#[derive(Debug, Clone, PartialEq)]
pub struct Take {
    /// The name for its files.
    pub name: String,
    /// What it did.
    pub moves: Moves,
}

/// What a movement is made of, in the time of the game.
#[derive(Debug, Clone, PartialEq)]
pub enum Moves {
    /// What the bot held after each other, each with the seconds for which it did.
    Keys(Vec<(Press, f64)>),
    /// Where the bot was. If the first time is above 0, the bot takes that long to get there from the last place.
    Places(Vec<Spot>),
}

/// Where a bot was at a moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    /// Seconds since the start.
    pub time: f64,
    /// The middle of its body.
    pub place: Point,
    /// Its speed.
    pub speed: Point,
}

impl Moves {
    /// Puts frames of the same length together in which the bot held the same.
    pub fn keys(frames: &[Press], length: f64) -> Self {
        let same = frames.chunk_by(|one, other| one == other);
        Self::Keys(same.map(|it| (it[0], it.len() as f64 * length)).collect())
    }

    /// Takes the places of a bot at moments that are equally far apart. The bot then goes back to the start: the same
    /// way, or straight there with its mean speed.
    pub fn places(points: &[Point], length: f64, turns_back: bool) -> Self {
        let mut points = points.to_vec();
        let start = if turns_back {
            points.extend_from_within(..points.len().saturating_sub(1));
            let turn = points.len().div_ceil(2);
            points[turn..].reverse();
            0.0
        } else {
            way_back(&points, length)
        };
        let spots = (0..points.len()).map(|index| Spot {
            time: start + index as f64 * length,
            place: points[index],
            speed: speed(&points, index, length),
        });
        Self::Places(spots.collect())
    }
}

/// Returns how long the straight way from the last point to the first one takes with the mean speed.
fn way_back(points: &[Point], length: f64) -> f64 {
    let steps = points.windows(2).map(|pair| (pair[1] - pair[0]).length());
    let way: f64 = steps.sum();
    match points {
        [first, .., last] if way > 0.0 => {
            (*first - *last).length() / way * (points.len() - 1) as f64 * length
        }
        _ => 0.0,
    }
}

/// Returns the speed at a point, by those next to it.
fn speed(points: &[Point], index: usize, length: f64) -> Point {
    let before = index.saturating_sub(1);
    let after = (index + 1).min(points.len() - 1);
    let steps = (after - before).max(1) as f64;
    (points[after] - points[before]) * (1.0 / (steps * length))
}

/// The files of a movement that was saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saved {
    /// The files.
    pub parts: Vec<Part>,
    /// What they cannot hold, or what is different when a bot repeats them.
    pub losses: Vec<&'static str>,
}

#[cfg(test)]
mod tests;
