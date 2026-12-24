//! What a pattern of heights looks like, and how far two of them are apart.
//!
//! Two bots never move the same way at the same time, because chance decides when. So the patterns
//! are not compared height by height, but by how often each height, each speed and each move up or
//! down occurs in them.

use super::{LENGTH, STEP};

/// Number of values that each distribution tells apart.
const BINS: usize = 64;

/// Share of the room that a move must cover before it counts as one.
const MOVE: f64 = 0.03;

/// Share of the room that counts as near the floor or near the ceiling.
const NEAR: f64 = 0.07;

/// How much each part of a [`Look`] counts: heights, speeds, ways and times of the moves, and the
/// time near the floor, near the ceiling and in the lower half.
const WEIGHTS: [f64; 7] = [2.0, 1.0, 0.5, 0.5, 1.0, 1.0, 1.0];

/// The highest values that the distributions tell apart. Anything above counts as the highest.
#[derive(Debug, Clone, Copy)]
pub struct Scales {
    /// Height of the room.
    pub room: f64,
    /// Speed up or down.
    pub speed: f64,
    /// Time of a move.
    pub time: f64,
}

/// How often each value occurs, as shares of all.
type Shares = [f64; BINS];

/// What the pattern of many runs looks like.
#[derive(Debug, Clone)]
pub struct Look {
    /// Distributions of the heights, the speeds, and the ways and times of the moves.
    parts: [Shares; 4],
    /// Shares of the time near the floor, near the ceiling, and in the lower half of the room.
    places: [f64; 3],
    /// Mean speed, and mean way and mean time of a move.
    pub means: [f64; 3],
}

impl Look {
    /// Looks at a pattern between a floor and a ceiling.
    pub fn new(pattern: &[f32], bounds: [f64; 2], scales: &Scales) -> Self {
        let mut counts = Counts::new();
        counts.add(pattern, bounds, scales);
        counts.look()
    }

    /// Returns how far this is from another look. Differences in height are shares of the room, the
    /// others are shares of the mean in the other look.
    pub fn gap(&self, other: &Self, scales: &Scales) -> f64 {
        let [speed, way, time] = other.means;
        let widths = [
            1.0,
            2.0 * scales.speed / speed,
            scales.room / way,
            scales.time / time,
        ];
        let parts = self.parts.iter().zip(&other.parts).zip(widths);
        let parts = parts.map(|((one, two), width)| distance(one, two) * width);
        let places = self.places.iter().zip(&other.places);
        let places = places.map(|(one, two)| (one - two).abs());
        let gaps = parts.chain(places).zip(WEIGHTS);
        gaps.map(|(gap, weight)| gap * weight).sum()
    }
}

/// Returns how far the values of one distribution must move on average until it is the other one, as
/// a share of the highest value.
fn distance(one: &Shares, other: &Shares) -> f64 {
    let mut moved = 0.0;
    let moves = one.iter().zip(other).map(|(one, other)| {
        moved += one - other;
        moved.abs()
    });
    moves.sum::<f64>() / BINS as f64
}

/// Counts what occurs in the runs of patterns.
#[derive(Debug, Clone)]
pub struct Counts {
    /// How often each value occurs, in the order of [`Look::parts`].
    parts: [Shares; 4],
    /// Number of heights near the floor, near the ceiling and in the lower half.
    places: [f64; 3],
    /// Sums of all speeds, and of the ways and times of the moves.
    sums: [f64; 3],
    /// Number of moves.
    moves: f64,
    /// Number of heights.
    heights: usize,
}

impl Counts {
    /// Starts with nothing.
    pub fn new() -> Self {
        Self {
            parts: [[0.0; BINS]; 4],
            places: [0.0; 3],
            sums: [0.0; 3],
            moves: 0.0,
            heights: 0,
        }
    }

    /// Counts what occurs in the runs of a pattern between a floor and a ceiling.
    pub fn add(&mut self, pattern: &[f32], bounds: [f64; 2], scales: &Scales) {
        for run in pattern.as_chunks::<LENGTH>().0 {
            self.add_heights(run, bounds, scales.room);
            self.add_speeds(run, scales.speed);
            self.add_moves(run, scales);
        }
        self.heights += pattern.len();
    }

    /// Counts a value of one part, which is a share of the highest one.
    fn add_one(&mut self, part: usize, share: f64) {
        let bin = (share * BINS as f64) as usize;
        self.parts[part][bin.min(BINS - 1)] += 1.0;
    }

    /// Counts the heights of a run.
    fn add_heights(&mut self, run: &[f32], bounds: [f64; 2], room: f64) {
        for height in run.iter().copied().map(f64::from) {
            self.add_one(0, height / room);
            let near = NEAR * room;
            let is_there = [
                height - bounds[0] < near,
                bounds[1] - height < near,
                height < room / 2.0,
            ];
            for (count, is_there) in self.places.iter_mut().zip(is_there) {
                *count += f64::from(u8::from(is_there));
            }
        }
    }

    /// Counts the speeds of a run.
    fn add_speeds(&mut self, run: &[f32], highest: f64) {
        for pair in run.windows(2) {
            let speed = (f64::from(pair[1]) - f64::from(pair[0])) / STEP;
            self.add_one(1, (speed / highest + 1.0).max(0.0) / 2.0);
            self.sums[0] += speed.abs();
        }
    }

    /// Counts the moves of a run. The first and the last one do not count, because they have no
    /// start or no end.
    fn add_moves(&mut self, run: &[f32], scales: &Scales) {
        let mut moves = Moves::new(f64::from(run[0]), MOVE * scales.room);
        for (index, height) in run.iter().enumerate() {
            if let Some([way, time]) = moves.go_on(index, f64::from(*height)) {
                self.add_one(2, way / scales.room);
                self.add_one(3, time / scales.time);
                self.sums[1] += way;
                self.sums[2] += time;
                self.moves += 1.0;
            }
        }
    }

    /// Turns the counts into shares and means.
    pub fn look(&self) -> Look {
        let mut parts = self.parts;
        for part in &mut parts {
            let sum = part.iter().sum::<f64>().max(1.0);
            part.iter_mut().for_each(|count| *count /= sum);
        }
        let count = self.heights as f64;
        let speeds = count - count / LENGTH as f64;
        let moves = self.moves.max(1.0);
        let [speed, way, time] = self.sums;
        Look {
            parts,
            places: self.places.map(|sum| sum / count),
            means: [speed / speeds, way / moves, time / moves],
        }
    }
}

/// Finds the moves up and down in the heights of a run. Small ones belong to the move before them.
struct Moves {
    /// Where and when the bot was highest, or lowest, since its last turn.
    extreme: (usize, f64),
    /// Where and when the move before this one ended, if there is one.
    last: Option<(usize, f64)>,
    /// 1 if it goes up, -1 if it goes down, and 0 as long as it has not moved.
    way: f64,
    /// Shortest way of a move.
    least: f64,
}

impl Moves {
    /// Starts at a height. Moves have at least this length.
    fn new(height: f64, least: f64) -> Self {
        Self {
            extreme: (0, height),
            last: None,
            way: 0.0,
            least,
        }
    }

    /// Takes the next height. If a move turns out to be over, it returns the way and the time of that.
    fn go_on(&mut self, index: usize, height: f64) -> Option<[f64; 2]> {
        let gone = height - self.extreme.1;
        let is_far = gone.abs() > self.least;
        if gone * self.way > 0.0 || self.way == 0.0 && is_far {
            self.way = gone.signum();
            self.extreme = (index, height);
            return None;
        }
        if !is_far {
            return None;
        }
        let (turn, top) = self.extreme;
        let over = self.last.map(|(start, from)| {
            let time = (turn - start) as f64 * STEP;
            [(top - from).abs(), time]
        });
        self.last = Some(self.extreme);
        self.way = -self.way;
        self.extreme = (index, height);
        over
    }
}

/// Asserts that two patterns look alike: their times at each place differ by at most 2 points, and
/// their mean speed by at most 3.5%.
#[cfg(test)]
#[track_caller]
pub fn assert_alike(one: &[f32], other: &[f32], bounds: [f64; 2], room: f64) {
    let scales = Scales {
        room,
        speed: 3000.0,
        time: 60.0,
    };
    let looks = [one, other].map(|pattern| Look::new(pattern, bounds, &scales));
    let [places, means] = [looks.clone().map(|it| it.places), looks.map(|it| it.means)];
    let gaps = places[0]
        .iter()
        .zip(places[1])
        .map(|(one, two)| (one - two).abs());
    let is_there = gaps.fold(0.0, f64::max) < 0.02;
    let is_fast = (means[0][0] / means[1][0] - 1.0).abs() < 0.035;
    assert!(is_there && is_fast, "{places:?} {means:?}");
}

#[cfg(test)]
mod tests {
    use super::{Look, Scales};
    use crate::heights::LENGTH;

    /// A room of 1000 cm.
    const SCALES: Scales = Scales {
        room: 1000.0,
        speed: 1000.0,
        time: 20.0,
    };

    /// Returns a run that goes up and down between two heights, in so many steps each way.
    fn zigzag([low, high]: [f64; 2], steps: usize) -> Vec<f32> {
        let heights = (0..LENGTH).map(|index| {
            let place = index % (2 * steps);
            let share = place.min(2 * steps - place) as f64 / steps as f64;
            (low + (high - low) * share) as f32
        });
        heights.collect()
    }

    /// Looks at a pattern in a room of 1000 cm.
    fn look(pattern: &[f32]) -> Look {
        Look::new(pattern, [0.0, 1000.0], &SCALES)
    }

    /// A bot that goes up and down by 500 cm in 2 s has that speed, way and time, and is never near
    /// an edge.
    #[test]
    fn looks_have_the_moves_of_the_pattern() {
        let found = look(&zigzag([200.0, 700.0], 10));
        for (found, expected) in found.means.iter().zip([250.0, 500.0, 2.0]) {
            assert!((found - expected).abs() < 1e-3, "{found} {expected}");
        }
        assert_eq!(found.places[..2], [0.0; 2]);
    }

    /// The time near the floor, near the ceiling and in the lower half is counted.
    #[test]
    fn looks_have_the_time_at_each_place() {
        let runs = [10.0, 400.0, 400.0, 990.0].map(|height| [height; LENGTH]);
        assert_eq!(look(&runs.concat()).places, [0.25, 0.25, 0.75]);
    }

    /// Small moves do not end a larger one.
    #[test]
    fn small_moves_do_not_count() {
        let mut pattern = zigzag([200.0, 700.0], 10);
        pattern.iter_mut().skip(5).step_by(10).for_each(|height| {
            *height -= 60.0;
        });
        assert_eq!(look(&pattern).means[2], 2.0);
    }

    /// The same pattern has no gap to itself, and one that is farther away has a larger one.
    #[test]
    fn gaps_grow_with_the_difference() {
        let source = look(&zigzag([200.0, 700.0], 10));
        let gap = |heights, steps| look(&zigzag(heights, steps)).gap(&source, &SCALES);
        assert_eq!(gap([200.0, 700.0], 10), 0.0);
        let higher = [gap([250.0, 750.0], 10), gap([400.0, 900.0], 10)];
        assert!(higher[0] > 0.0 && higher[1] > higher[0], "{higher:?}");
        let slower = [gap([200.0, 700.0], 12), gap([200.0, 700.0], 20)];
        assert!(slower[0] > 0.0 && slower[1] > slower[0], "{slower:?}");
    }
}
